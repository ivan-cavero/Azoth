use crate::{
    client::{SLOTS, Slot, pid},
    control::{Holder, Probe, holder, probe},
    progress::{self, Progress},
    services::{self, Report},
};
use serde::Serialize;
use std::{collections::HashMap, time::Instant};
use windows::{
    Win32::System::{
        Performance::{
            PDH_FMT, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
            PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
            PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue,
            PdhOpenQueryW,
        },
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
    },
    core::{HSTRING, PCWSTR},
};

type Values = HashMap<String, f64>;
const MIB: f64 = 1_048_576.0;
const PATHS: [&str; 10] = [
    r"\Processor(_Total)\% Processor Time",
    r"\PhysicalDisk(_Total)\Disk Read Bytes/sec",
    r"\PhysicalDisk(_Total)\Disk Write Bytes/sec",
    r"\GPU Engine(*)\Utilization Percentage",
    r"\GPU Adapter Memory(*)\Dedicated Usage",
    r"\GPU Process Memory(*)\Dedicated Usage",
    r"\Process V2(*)\% Processor Time",
    r"\Process V2(*)\Working Set - Private",
    r"\Process V2(*)\IO Read Bytes/sec",
    r"\Process V2(*)\IO Write Bytes/sec",
];

#[derive(Default, Debug, Serialize, Clone)]
pub(crate) struct Usage {
    pub cpu_percent: Option<f64>,
    pub ram_mib: Option<f64>,
    pub gpu_percent: Option<f64>,
    pub vram_mib: Option<f64>,
    pub read_mib_s: Option<f64>,
    pub write_mib_s: Option<f64>,
}

#[derive(Debug, Serialize, Clone)]
pub(crate) struct Client {
    pub slot: Slot,
    pub pid: u32,
    pub holder: Holder,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probe: Option<Probe>,
    pub fps: Option<f64>,
    #[serde(flatten)]
    pub progress: Option<Progress>,
    pub usage: Usage,
}

#[derive(Default, Debug, Serialize, Clone)]
pub(crate) struct Sample {
    pub system: Usage,
    pub manager: Usage,
    pub manager_and_clients: Usage,
    pub clients: Vec<Client>,
    #[serde(flatten)]
    pub services: Report,
}

pub(crate) struct Query {
    /// Frame counter and when it was read, by PID.
    frames: HashMap<u32, (u32, Instant)>,
    /// Null until `open`.
    handle: PDH_HQUERY,
    counters: [Option<PDH_HCOUNTER>; 10],
}

impl Drop for Query {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            // SAFETY: this query owns all its counters until this single close.
            unsafe { PdhCloseQuery(self.handle) };
        }
    }
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn array(counter: Option<PDH_HCOUNTER>) -> Values {
    let Some(counter) = counter else {
        return Values::new();
    };
    let (mut bytes, mut count) = (0, 0);
    let format=PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000) /* PDH_FMT_NOCAP100 */;
    // SAFETY: PDH reports bytes including strings. Aligned storage lives through name copies.
    unsafe {
        if PdhGetFormattedCounterArrayW(counter, format, &raw mut bytes, &raw mut count, None)
            != PDH_MORE_DATA
            || bytes > 32 * 1024 * 1024
        {
            return Values::new();
        }
        let mut buf = vec![
            PDH_FMT_COUNTERVALUE_ITEM_W::default();
            (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
        ];
        if PdhGetFormattedCounterArrayW(
            counter,
            format,
            &raw mut bytes,
            &raw mut count,
            Some(buf.as_mut_ptr()),
        ) != 0
        {
            return Values::new();
        }
        buf.iter()
            .take(count as usize)
            .filter(|v| v.FmtValue.CStatus <= 1 && !v.szName.is_null())
            .filter_map(|v| Some((v.szName.to_string().ok()?, v.FmtValue.Anonymous.doubleValue)))
            .collect()
    }
}

/// The memory in use on this computer, in MiB.
#[expect(
    clippy::cast_precision_loss,
    reason = "bytes shown to a person in megabytes"
)]
fn used_memory() -> Option<f64> {
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: a local record that says its own size.
    unsafe { GlobalMemoryStatusEx(&raw mut memory) }.ok()?;
    Some((memory.ullTotalPhys - memory.ullAvailPhys) as f64 / MIB)
}

fn peak(engines: &Values, pids: Option<&[u32]>) -> Option<f64> {
    let mut totals = Values::new();
    for (name, value) in engines {
        let Some((pid, engine)) = name.strip_prefix("pid_").and_then(|s| s.split_once('_')) else {
            continue;
        };
        if pids.is_some_and(|ids| !pid.parse().is_ok_and(|id| ids.contains(&id))) {
            continue;
        }
        *totals.entry(engine.to_owned()).or_default() += value;
    }
    totals.into_values().reduce(f64::max)
}

impl Query {
    /// Knows the clients at once, but no usage: opening the Windows counters takes a while.
    pub(crate) fn clients_only() -> Self {
        Self {
            frames: HashMap::new(),
            handle: PDH_HQUERY::default(),
            counters: [None; 10],
        }
    }
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    pub(crate) fn open() -> Result<Self, String> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: local output handles and nul-terminated paths are valid for each PDH call.
        unsafe {
            let status = PdhOpenQueryW(PCWSTR::null(), 0, &raw mut handle);
            if status != 0 {
                return Err(format!("PDH {status:x}"));
            }
            let counters = PATHS.map(|path| {
                let mut c = PDH_HCOUNTER::default();
                (PdhAddEnglishCounterW(handle, &HSTRING::from(path), 0, &raw mut c) == 0)
                    .then_some(c)
            });
            PdhCollectQueryData(handle);
            let frames = HashMap::new();
            Ok(Self {
                frames,
                handle,
                counters,
            })
        }
    }
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    #[expect(
        clippy::cast_precision_loss,
        reason = "counts and times shown to a person; far below 2^23"
    )]
    pub(crate) fn sample(&mut self) -> Result<Sample, String> {
        // SAFETY: the query stays open until it is dropped.
        if !self.handle.is_invalid() && unsafe { PdhCollectQueryData(self.handle) } != 0 {
            return Err("Performance counters unavailable".into());
        }
        let scalar = |i: usize| {
            let mut v = PDH_FMT_COUNTERVALUE::default();
            // SAFETY: requesting a double selects the matching union member on success.
            unsafe {
                (PdhGetFormattedCounterValue(self.counters[i]?, PDH_FMT_DOUBLE, None, &raw mut v)
                    == 0
                    && v.CStatus <= 1)
                    .then_some(v.Anonymous.doubleValue)
            }
        };
        let engines = array(self.counters[3]);
        let system = Usage {
            cpu_percent: scalar(0),
            ram_mib: used_memory(),
            gpu_percent: peak(&engines, None),
            vram_mib: array(self.counters[4])
                .values()
                .copied()
                .reduce(|a, b| a + b)
                .map(|v| v / MIB),
            read_mib_s: scalar(1).map(|v| v / MIB),
            write_mib_s: scalar(2).map(|v| v / MIB),
        };
        let [gpu, cpu, working, read, write] = [5, 6, 7, 8, 9].map(|i| array(self.counters[i]));
        let cores = std::thread::available_parallelism().map_or(1, usize::from) as f64;
        let usage = |pids: &[u32]| {
            let sum = |data: &Values| {
                // Instances are named `NewWorld:1234`.
                pids.iter()
                    .map(|pid| {
                        let suffix = format!(":{pid}");
                        data.iter()
                            .find(|(name, _)| name.ends_with(&suffix))
                            .map(|(_, v)| *v)
                    })
                    .sum::<Option<f64>>()
            };
            let vram = pids
                .iter()
                .filter_map(|pid| {
                    let prefix = format!("pid_{pid}_");
                    gpu.iter()
                        .filter(|(k, _)| k.starts_with(&prefix))
                        .map(|(_, v)| *v)
                        .reduce(|a, b| a + b)
                })
                .reduce(|a, b| a + b);
            Usage {
                cpu_percent: sum(&cpu).map(|v| v / cores),
                ram_mib: sum(&working).map(|v| v / MIB),
                gpu_percent: peak(&engines, Some(pids)),
                vram_mib: vram.map(|v| v / MIB),
                read_mib_s: sum(&read).map(|v| v / MIB),
                write_mib_s: sum(&write).map(|v| v / MIB),
            }
        };
        let mut pids = vec![std::process::id()];
        let mut clients = Vec::new();
        let mut frames = HashMap::new();
        for slot in SLOTS {
            let Ok(pid) = pid(slot) else { continue };
            pids.push(pid);
            let now = crate::raw::frames(pid)
                .ok()
                .map(|count| (count, Instant::now()));
            let fps = now
                .zip(self.frames.get(&pid))
                .map(|((count, at), (old, then))| {
                    f64::from(count.wrapping_sub(*old)) / (at - *then).as_secs_f64()
                });
            frames.extend(now.map(|now| (pid, now)));
            clients.push(Client {
                slot,
                pid,
                holder: holder(slot),
                probe: probe(slot),
                fps,
                progress: progress::read(slot).ok(),
                usage: usage(&[pid]),
            });
        }
        self.frames = frames;
        let mut services = services::report().unwrap_or_default();
        for service in services.services.iter_mut().filter(|s| s.running) {
            service.usage = Some(usage(&service.pids));
        }
        Ok(Sample {
            system,
            manager: usage(&pids[..1]),
            manager_and_clients: usage(&pids),
            clients,
            services,
        })
    }
}

#[test]
fn gpu_groups_by_engine_before_selecting_peak() {
    let engines = Values::from([
        ("pid_1_a".into(), 20.),
        ("pid_2_a".into(), 30.),
        ("pid_1_b".into(), 45.),
    ]);
    assert_eq!(peak(&engines, None), Some(50.));
    assert_eq!(peak(&engines, Some(&[1])), Some(45.));
    assert_eq!(peak(&engines, Some(&[3])), None);
}
