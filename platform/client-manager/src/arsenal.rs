//! Read-only view data for the Arsenal page: places, routes, scenarios and recent run results.
use crate::{client, guide, scenario};
use serde_json::Value;
use std::{fs, path::PathBuf, time::UNIX_EPOCH};

#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub(crate) name: String,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) yaw: Option<f32>,
    pub(crate) source: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Route {
    pub(crate) name: String,
    pub(crate) points: usize,
    pub(crate) source: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ScenarioInfo {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) steps: usize,
    pub(crate) actor: String,
    pub(crate) record: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct RunInfo {
    pub(crate) folder: PathBuf,
    pub(crate) name: String,
    pub(crate) at_ms: u64,
    pub(crate) ok: Option<bool>,
    pub(crate) scenario: Option<String>,
    pub(crate) verdict: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) actions: usize,
    pub(crate) ms: u64,
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Arsenal {
    pub(crate) places: Vec<Place>,
    pub(crate) routes: Vec<Route>,
    pub(crate) scenarios: Vec<ScenarioInfo>,
    pub(crate) runs: Vec<RunInfo>,
}

fn ms(time: std::time::SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn read_result(folder: &PathBuf, value: &Value) -> Option<RunInfo> {
    let meta = fs::metadata(folder).ok()?;
    let name = folder.file_name()?.to_str()?.to_owned();
    let scenario = value["scenario"].as_str().map(str::to_owned);
    let verdict = value["verdict"]["status"].as_str().map(str::to_owned);
    let text = value["verdict"]["text"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| value["verdict"].as_str().map(str::to_owned));
    Some(RunInfo {
        folder: folder.clone(),
        name,
        at_ms: ms(meta.modified().ok()?),
        ok: value["ok"].as_bool(),
        scenario,
        verdict,
        text,
        actions: value["actions"].as_array().map_or(0, Vec::len),
        ms: value["ms"].as_u64().unwrap_or(0),
        error: value["error"].as_str().map(str::to_owned),
    })
}

/// Read places, routes, scenarios and the newest result.json files.
pub(crate) fn read() -> Result<Arsenal, String> {
    let places = guide::load_places()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(name, mark)| Place {
            name,
            x: mark.x,
            y: mark.y,
            yaw: mark.yaw,
            source: mark.source,
        })
        .collect();
    let routes = guide::load_routes()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(name, route)| Route {
            name,
            points: route.points.len(),
            source: route.source,
        })
        .collect();
    let mut scenarios = Vec::new();
    for name in scenario::names().map_err(|e| e.to_string())? {
        if let Ok(item) = scenario::load(&name) {
            scenarios.push(ScenarioInfo {
                name: item.name,
                description: item.description,
                steps: item.steps.len(),
                actor: item.actor,
                record: item.record,
            });
        }
    }
    scenarios.sort_by(|a, b| a.name.cmp(&b.name));
    let folder = client::repo().join(".azoth/logs/runs");
    let mut runs = Vec::new();
    for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let file = path.join("result.json");
        let Ok(bytes) = fs::read(&file) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        if let Some(run) = read_result(&path, &value) {
            runs.push(run);
        }
    }
    runs.sort_by_key(|run| std::cmp::Reverse(run.at_ms));
    runs.truncate(14);
    Ok(Arsenal {
        places,
        routes,
        scenarios,
        runs,
    })
}

/// Fixed sample for the demo scenes.
pub(crate) fn sample() -> Arsenal {
    let now = 1_797_973_600_000u64;
    Arsenal {
        places: vec![
            Place {
                name: "spawn".into(),
                x: 9343.98,
                y: 2786.0,
                yaw: Some(0.0),
                source: "run-20261228-slow-network-entry-live".into(),
            },
            Place {
                name: "ramp".into(),
                x: 9332.25,
                y: 2775.99,
                yaw: Some(0.62),
                source: "run-20261228-final-live".into(),
            },
            Place {
                name: "wall".into(),
                x: 9349.76,
                y: 2784.24,
                yaw: Some(-2.69),
                source: "run-20261224-movement-set".into(),
            },
        ],
        routes: vec![
            Route {
                name: "wall-return".into(),
                points: 3,
                source: "waypoints back from the wall to spawn".into(),
            },
            Route {
                name: "ramp-walk".into(),
                points: 4,
                source: "recorded ramp walk in run-20261228-final-live".into(),
            },
        ],
        scenarios: vec![
            ScenarioInfo {
                name: "ramp".into(),
                description: "Walk to the ramp, dodge forward with A, change B to a blunderbuss and aim it."
                    .into(),
                steps: 12,
                actor: "A".into(),
                record: false,
            },
            ScenarioInfo {
                name: "wall".into(),
                description: "Walk to the recorded wall with go, return through the wall-return route, and record the verdict."
                    .into(),
                steps: 6,
                actor: "A".into(),
                record: true,
            },
        ],
        runs: vec![
            RunInfo {
                folder: PathBuf::from(".azoth/logs/runs/run-20261230-wall-both"),
                name: "run-20261230-wall-both".into(),
                at_ms: now - 3 * 60_000,
                ok: Some(false),
                scenario: Some("wall".into()),
                verdict: Some("both_ways".into()),
                text: Some("PASS delay 113 ms; worst moving 0.38 m, height 0.09 m".into()),
                actions: 6,
                ms: 174_800,
                error: None,
            },
            RunInfo {
                folder: PathBuf::from(".azoth/logs/runs/run-20261231-scenario-ramp5"),
                name: "run-20261231-scenario-ramp5".into(),
                at_ms: now - 9 * 60_000,
                ok: Some(true),
                scenario: Some("ramp".into()),
                verdict: Some("actions".into()),
                text: Some("12 actions in 22.4 s".into()),
                actions: 12,
                ms: 22_400,
                error: None,
            },
            RunInfo {
                folder: PathBuf::from(".azoth/logs/runs/run-20261230-scenario-wall6"),
                name: "run-20261230-scenario-wall6".into(),
                at_ms: now - 18 * 60_000,
                ok: Some(false),
                scenario: Some("wall".into()),
                verdict: Some("fail".into()),
                text: Some("FAIL delay 104 ms; height 0.98 m".into()),
                actions: 3,
                ms: 25_400,
                error: None,
            },
        ],
    }
}
