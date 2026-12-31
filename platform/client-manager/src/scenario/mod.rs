//! Declarative live scenarios: setup, reusable actions, recording and verdict.
mod action;
mod record;

use crate::{
    client::{self, Result, Slot},
    control, guide, pair, progress,
};
pub(crate) use action::Action;
use action::{action_log, run_action, step_millis, swap_label};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Child,
    thread,
    time::{Duration, Instant},
};

fn default_clients() -> [String; 2] {
    ["A".to_owned(), "B".to_owned()]
}
fn default_actor() -> String {
    "A".to_owned()
}
fn default_true() -> bool {
    true
}
fn default_record_seconds() -> u32 {
    20
}
fn default_identity_seconds() -> u32 {
    6
}
fn default_distance() -> f32 {
    3.0
}
fn default_tol() -> f32 {
    0.45
}
fn default_timeout() -> f32 {
    20.0
}

#[derive(Clone, Debug, Deserialize)]
struct MeetSetup {
    at: String,
    #[serde(default = "default_distance")]
    distance: f32,
    #[serde(default = "default_tol")]
    tol: f32,
    #[serde(default = "default_timeout")]
    timeout: f32,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Setup {
    #[serde(default)]
    meet: Option<MeetSetup>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Scenario {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) description: String,
    #[serde(default = "default_clients")]
    pub(crate) clients: [String; 2],
    #[serde(default = "default_actor")]
    pub(crate) actor: String,
    #[serde(default = "default_true")]
    pub(crate) ensure: bool,
    #[serde(default)]
    pub(crate) setup: Setup,
    #[serde(default)]
    pub(crate) steps: Vec<Action>,
    #[serde(default)]
    pub(crate) record: bool,
    #[serde(default = "default_record_seconds")]
    pub(crate) record_seconds: u32,
    #[serde(default = "default_true")]
    pub(crate) verify_identity: bool,
    #[serde(default = "default_identity_seconds")]
    pub(crate) identity_seconds: u32,
}

/// Read a scenario by name from `platform/client-manager/scenarios`, or from a path.
pub(crate) fn load(name: &str) -> Result<Scenario> {
    let direct = Path::new(name);
    let path = if direct.is_file() {
        direct.to_path_buf()
    } else {
        client::repo()
            .join("platform/client-manager/scenarios")
            .join(format!("{name}.json"))
    };
    let scenario: Scenario =
        serde_json::from_slice(&fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(scenario)
}

/// Scenario names in the tracked folder.
pub(crate) fn names() -> Result<Vec<String>> {
    let folder = client::repo().join("platform/client-manager/scenarios");
    let mut names = Vec::new();
    for entry in fs::read_dir(&folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "json")
            && let Some(name) = path.file_stem().and_then(|s| s.to_str())
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn out_folder(name: &str, out: Option<&str>) -> Result<PathBuf> {
    let path = if let Some(out) = out {
        let path = Path::new(out);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            client::repo().join(path)
        }
    } else {
        let stamp = progress::format_utc(control::now_ms());
        let day = stamp.get(..10).unwrap_or("0000-00-00").replace('-', "");
        let base = client::repo()
            .join(".azoth/logs/runs")
            .join(format!("run-{day}-{name}"));
        if base.exists() {
            let ms = control::now_ms();
            base.with_file_name(format!("run-{day}-{name}-{ms}"))
        } else {
            base
        }
    };
    fs::create_dir_all(&path)?;
    Ok(path)
}

impl Scenario {
    fn swapped(&self) -> Self {
        Self {
            name: self.name.clone(),
            description: self.description.clone(),
            clients: [self.clients[1].clone(), self.clients[0].clone()],
            actor: swap_label(&self.actor),
            ensure: self.ensure,
            setup: self.setup.clone(),
            steps: self.steps.iter().map(Action::swapped).collect(),
            record: self.record,
            record_seconds: self.record_seconds,
            verify_identity: self.verify_identity,
            identity_seconds: self.identity_seconds,
        }
    }
}

/// Whether to run only the scenario's actor or swap both clients and run it twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ways {
    One,
    Both,
}

/// Run one scenario, or both directions (client labels and actor swapped).
pub(crate) fn run(scenario: &Scenario, out: Option<&str>, ways: Ways) -> Result<Value> {
    if ways == Ways::One {
        return run_one(scenario, out);
    }
    let root = out_folder(&scenario.name, out)?;
    let first = run_one(scenario, Some(&root.join("a").to_string_lossy()))?;
    let second = run_one(&scenario.swapped(), Some(&root.join("b").to_string_lossy()))?;
    let ok = first["ok"].as_bool() == Some(true) && second["ok"].as_bool() == Some(true);
    let combined = json!({
        "scenario": scenario.name,
        "description": scenario.description,
        "both_ways": true,
        "folder": root.display().to_string(),
        "ok": ok,
        "runs": {"a": first, "b": second},
    });
    fs::write(
        root.join("result.json"),
        serde_json::to_string_pretty(&combined)? + "\n",
    )?;
    Ok(combined)
}

fn prepare_setup(
    scenario: &Scenario,
    a: Slot,
    b: Slot,
    result: &mut Value,
) -> std::result::Result<(), String> {
    if scenario.ensure {
        match guide::ensure_many(&[a, b]) {
            Ok(values) => result["ensure"] = json!(values),
            Err(e) => return Err(format!("ensure: {e}")),
        }
    }
    if let Some(meet) = &scenario.setup.meet {
        match guide::resolve_place(&meet.at) {
            Ok((_, mark)) => match guide::meet(
                a,
                b,
                &mark,
                meet.distance,
                meet.tol,
                Duration::from_secs_f32(meet.timeout),
            ) {
                Ok(value) => {
                    let ok = value["ok"].as_bool() == Some(true);
                    result["setup"] = value.clone();
                    if !ok {
                        return Err(format!(
                            "meet: {}",
                            value["reason"].as_str().unwrap_or("failed")
                        ));
                    }
                }
                Err(e) => return Err(format!("meet: {e}")),
            },
            Err(e) => return Err(format!("meet: {e}")),
        }
    }
    Ok(())
}

struct Recording {
    children: Vec<(&'static str, Child)>,
    stops: Vec<PathBuf>,
    started: bool,
}

fn start_recording(
    scenario: &Scenario,
    actor: Slot,
    watcher: Slot,
    folder: &Path,
    result: &mut Value,
) -> std::result::Result<Recording, String> {
    if !scenario.record {
        return Ok(Recording {
            children: Vec::new(),
            stops: Vec::new(),
            started: false,
        });
    }
    let probe = record::probe_path();
    if !probe.is_file() {
        return Err(format!(
            "record: probe program missing at {}",
            probe.display()
        ));
    }
    let estimate_ms: u64 = scenario.steps.iter().map(step_millis).sum::<u64>() + 8_000;
    let seconds = u64::from(scenario.record_seconds.max(1)).max(estimate_ms.div_ceil(1_000));
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if scenario.verify_identity && !folder.join("identity.json").exists() {
        let identity_seconds = u64::from(scenario.identity_seconds.max(4));
        match record::calibrate_identity(
            &exe,
            &probe,
            actor,
            watcher,
            folder,
            &scenario.actor,
            identity_seconds,
        ) {
            Ok(Some(entry)) => result["identity"] = json!({"source": "jump", "entry": entry}),
            Ok(None) => result["identity"] = json!({"source": "jump", "entry": null}),
            Err(e) => result["identity_calibration_error"] = json!(e.to_string()),
        }
    }
    let mut children = Vec::with_capacity(2);
    let mut stops = Vec::with_capacity(2);
    for (slot, name) in [(actor, "actor"), (watcher, "watcher")] {
        let stop = folder.join(format!("{name}.stop"));
        children.push((
            name,
            record::spawn_probe(&exe, &probe, slot, seconds, folder, name, &stop)
                .map_err(|e| e.to_string())?,
        ));
        stops.push(stop);
    }
    let csv = folder.join("steps.csv");
    fs::write(&csv, "planned_ms,sent_unix_ms,action\n").map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(2_500));
    Ok(Recording {
        children,
        stops,
        started: true,
    })
}

/// Run a scenario, writing result.json and optional recording files; the caller holds the clients.
#[expect(
    clippy::too_many_lines,
    reason = "one run keeps setup, recording, steps and verdict in order"
)]
fn run_one(scenario: &Scenario, out: Option<&str>) -> Result<Value> {
    let started = Instant::now();
    let a: Slot = scenario.clients[0].parse()?;
    let b: Slot = scenario.clients[1].parse()?;
    let actor: Slot = scenario.actor.parse()?;
    if !scenario
        .clients
        .iter()
        .any(|c| c.eq_ignore_ascii_case(&scenario.actor))
    {
        return Err(format!("Scenario actor {} is not in its pair", scenario.actor).into());
    }
    let watcher = if actor == a { b } else { a };
    let folder = out_folder(&scenario.name, out)?;
    let mut result = json!({
        "scenario": scenario.name,
        "description": scenario.description,
        "folder": folder.display().to_string(),
        "actor": scenario.actor,
    });
    let mut error: Option<String> = None;
    if let Err(e) = prepare_setup(scenario, a, b, &mut result) {
        error = Some(e);
    }
    let mut recording = Recording {
        children: Vec::new(),
        stops: Vec::new(),
        started: false,
    };
    if error.is_none() {
        match start_recording(scenario, actor, watcher, &folder, &mut result) {
            Ok(started) => recording = started,
            Err(e) => error = Some(e),
        }
    }

    let clock = Instant::now();
    let csv = folder.join("steps.csv");
    let mut actions = Vec::new();
    if error.is_none() {
        for action in &scenario.steps {
            let text = action_log(action);
            if recording.started {
                let line = format!(
                    "{},{},{}\n",
                    clock.elapsed().as_millis(),
                    control::now_ms(),
                    text
                );
                let mut file = fs::OpenOptions::new().append(true).open(&csv)?;
                use std::io::Write as _;
                file.write_all(line.as_bytes())?;
            }
            let started = Instant::now();
            match run_action(action, &[a, b], &folder, actor) {
                Ok(value) => actions.push(json!({
                    "action": text,
                    "ms": started.elapsed().as_millis() as u64,
                    "result": value,
                })),
                Err(e) => {
                    actions.push(json!({
                        "action": text,
                        "ms": started.elapsed().as_millis() as u64,
                        "error": e.to_string(),
                    }));
                    error = Some(format!("{text}: {e}"));
                    break;
                }
            }
        }
    }
    result["actions"] = json!(actions);
    record::stop_probes(&recording.stops);
    for (name, child) in &mut recording.children {
        match child.wait() {
            Ok(status) => {
                if !status.success() && error.is_none() {
                    error = Some(format!("record: probe {name} exited with {status}"));
                }
            }
            Err(e) => {
                if error.is_none() {
                    error = Some(format!("record: waiting for probe {name}: {e}"));
                }
            }
        }
    }
    if let Some(e) = &error {
        result["error"] = json!(e);
    }
    if recording.started && error.is_none() {
        if !folder.join("identity.json").exists() {
            result["identity"] = match record::auto_identity(&folder, &scenario.actor) {
                Ok(Some(identity)) => json!({"source": "auto", "entry": identity}),
                Ok(None) => json!({"source": "auto", "entry": null}),
                Err(e) => json!({"source": "auto", "error": e.to_string()}),
            };
        }
        match pair::verdict(&folder, Some(&scenario.actor)) {
            Ok(outcome) => {
                let (status, text, fail) = match outcome {
                    pair::Outcome::Pass(text) => ("pass", text, false),
                    pair::Outcome::Fail(text) => ("fail", text, true),
                    pair::Outcome::Unclear => ("unclear", pair::unclear_text().to_owned(), true),
                };
                fs::write(folder.join("verdict.txt"), &text)?;
                result["verdict"] = json!({"status": status, "text": text});
                if fail && error.is_none() {
                    result["ok"] = json!(false);
                }
            }
            Err(e) => result["verdict"] = json!({"status": "error", "text": e.to_string()}),
        }
    }
    if !result.get("ok").is_some_and(|v| v == false) {
        result["ok"] = json!(error.is_none());
    }
    result["ms"] = json!(started.elapsed().as_millis() as u64);
    result["steps"] = json!(scenario.steps.len());
    let text = serde_json::to_string_pretty(&result)?;
    fs::write(folder.join("result.json"), text + "\n")?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracked_scenarios_parse_and_have_known_actions() {
        let names = names().expect("scenario folder");
        assert!(names.iter().any(|n| n == "wall"));
        for name in names {
            let scenario = load(&name).expect("scenario parses");
            assert_eq!(scenario.name, name);
            let _ = scenario.steps.iter().map(action_log).collect::<Vec<_>>();
        }
    }

    #[test]
    fn swapping_exchanges_clients_actor_and_step_targets() {
        let scenario = load("wall").expect("wall scenario");
        let swapped = scenario.swapped();
        assert_eq!(swapped.clients, ["B".to_owned(), "A".to_owned()]);
        assert_eq!(swapped.actor, "B");
        let text = swapped
            .steps
            .iter()
            .map(action_log)
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(text.contains("go B "), "{text}");
    }
}
