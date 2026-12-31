//! Probe recording, identity calibration and automatic identity fallback for scenarios.
use crate::{
    client::{self, Result, Slot},
    identity, input, scene,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

/// The release probe the kit and scenarios use.
pub(super) fn probe_path() -> PathBuf {
    client::repo().join("reverse/everfall-probe/target/release/everfall-probe.exe")
}

pub(super) fn spawn_probe(
    exe: &Path,
    probe: &Path,
    slot: Slot,
    seconds: u64,
    folder: &Path,
    name: &str,
    stop: &Path,
) -> Result<Child> {
    let json_path = folder.join(format!("{name}.json"));
    let out_path = folder.join(format!("{name}.out"));
    let err_path = folder.join(format!("{name}.err"));
    let _ = fs::remove_file(stop);
    Ok(Command::new(exe)
        .args([
            "probe".to_owned(),
            slot.to_string(),
            "--".to_owned(),
            probe.display().to_string(),
            "input-timeline".to_owned(),
            "--seconds".to_owned(),
            seconds.to_string(),
            "--out".to_owned(),
            json_path.display().to_string(),
            "--stop-file".to_owned(),
            stop.display().to_string(),
        ])
        .stdout(Stdio::from(fs::File::create(&out_path)?))
        .stderr(Stdio::from(fs::File::create(&err_path)?))
        .spawn()?)
}

/// Write every probe's stop file so it finishes with the frames taken so far.
pub(super) fn stop_probes(stops: &[PathBuf]) {
    for stop in stops {
        let _ = fs::write(stop, "stop\n");
    }
}

/// Record a short jump on the actor and verify identity on both clients.
pub(super) fn calibrate_identity(
    exe: &Path,
    probe: &Path,
    actor: Slot,
    watcher: Slot,
    folder: &Path,
    actor_label: &str,
    seconds: u64,
) -> Result<Option<Value>> {
    let mut last = None;
    for attempt in 1..=2 {
        let actor_stop = folder.join(format!("cal_actor_{attempt}.stop"));
        let watcher_stop = folder.join(format!("cal_watcher_{attempt}.stop"));
        let mut children = vec![
            (
                "cal_actor",
                spawn_probe(exe, probe, actor, seconds, folder, "cal_actor", &actor_stop)?,
            ),
            (
                "cal_watcher",
                spawn_probe(
                    exe,
                    probe,
                    watcher,
                    seconds,
                    folder,
                    "cal_watcher",
                    &watcher_stop,
                )?,
            ),
        ];
        thread::sleep(Duration::from_millis(3_500));
        input::post("key", actor, &["space".to_owned(), "60".to_owned()])?;
        thread::sleep(Duration::from_millis(1_600));
        stop_probes(&[actor_stop, watcher_stop]);
        for (name, child) in &mut children {
            let status = child.wait()?;
            if !status.success() {
                return Err(format!("identity probe {name} attempt {attempt}: {status}").into());
            }
        }
        let actor_rec = scene::load_recording(&folder.join("cal_actor.json"))?;
        let watcher_rec = scene::load_recording(&folder.join("cal_watcher.json"))?;
        if let Some(entry) = identity::verify_jump(&actor_rec, &watcher_rec) {
            last = Some(entry.clone());
            if entry["ok"].as_bool() == Some(true) {
                identity::write_jump_identity(folder, actor_label, entry.clone())?;
                return Ok(Some(entry));
            }
        }
    }
    Ok(last)
}

/// Fallback identity when a jump was not available: busiest body and nearest remote place.
pub(super) fn auto_identity(folder: &Path, actor_label: &str) -> Result<Option<Value>> {
    let actor = scene::load_recording(&folder.join("actor.json"))?;
    let watcher = scene::load_recording(&folder.join("watcher.json"))?;
    let busiest = |recording: &scene::Recording| -> Option<String> {
        recording.body_keys().into_iter().max_by_key(|body| {
            scene::runs(recording, body, 0).len() + scene::runs(recording, body, 1).len()
        })
    };
    let (Some(own), Some(seen)) = (busiest(&actor), busiest(&watcher)) else {
        return Ok(None);
    };
    let mut best: Option<(f64, String)> = None;
    for key in watcher.other_keys() {
        let mut distances: Vec<f64> = actor
            .frames
            .iter()
            .filter_map(|frame| {
                let point = watcher.at(frame.ms).others.get(&key)?;
                Some((point[0] - frame.feet[0]).hypot(point[1] - frame.feet[1]))
            })
            .collect();
        if distances.len() < 4 {
            continue;
        }
        distances.sort_by(f64::total_cmp);
        let median = distances[distances.len() >> 1];
        if best.as_ref().is_none_or(|(current, _)| median < *current) {
            best = Some((median, key));
        }
    }
    let Some((off, place)) = best else {
        return Ok(None);
    };
    let ok = off < 3.0;
    let identity = json!({
        actor_label: { "place": place, "own": own, "seen": seen, "ok": ok, "source": "scenario auto identity", "median_off_m": off }
    });
    fs::write(
        folder.join("identity.json"),
        serde_json::to_string_pretty(&identity)?,
    )?;
    Ok(Some(identity))
}
