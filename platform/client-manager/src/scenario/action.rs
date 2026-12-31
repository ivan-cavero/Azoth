//! Scenario actions: keys, looks, movement, equipment and pictures.
use super::{default_timeout, default_tol};
use crate::{
    client::{Result, Slot},
    compare, guide, input,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, thread, time::Duration};

fn default_client() -> String {
    "A".to_owned()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Action {
    Wait {
        ms: u64,
    },
    Key {
        #[serde(default = "default_client")]
        client: String,
        key: String,
        ms: u64,
    },
    Look {
        #[serde(default = "default_client")]
        client: String,
        dx: i32,
        dy: i32,
    },
    Face {
        #[serde(default = "default_client")]
        client: String,
        #[serde(default)]
        target: Option<String>,
        #[serde(default)]
        at: Option<String>,
    },
    Go {
        #[serde(default = "default_client")]
        client: String,
        at: String,
        #[serde(default)]
        route: Option<String>,
        #[serde(default)]
        tol: Option<f32>,
        #[serde(default)]
        timeout: Option<f32>,
    },
    Button {
        #[serde(default = "default_client")]
        client: String,
        button: String,
        ms: u64,
    },
    Aim {
        #[serde(default = "default_client")]
        client: String,
        ms: u64,
    },
    Click {
        #[serde(default = "default_client")]
        client: String,
        x: i32,
        y: i32,
        #[serde(default)]
        right: bool,
    },
    Move {
        #[serde(default = "default_client")]
        client: String,
        x: i32,
        y: i32,
    },
    Wheel {
        #[serde(default = "default_client")]
        client: String,
        steps: i32,
    },
    Dodge {
        #[serde(default = "default_client")]
        client: String,
        dir: String,
    },
    Wear {
        #[serde(default = "default_client")]
        client: String,
        item: String,
        cell: u32,
    },
    Picture {
        label: String,
    },
}

pub(super) fn action_log(action: &Action) -> String {
    match action {
        Action::Wait { ms } => format!("wait {ms}"),
        Action::Key { client, key, ms } => format!("key {client} {key} {ms}"),
        Action::Look { client, dx, dy } => format!("look {client} {dx} {dy}"),
        Action::Face { client, .. } => format!("face {client}"),
        Action::Go {
            client, at, route, ..
        } => match route {
            Some(route) => format!("go {client} {at} route={route}"),
            None => format!("go {client} {at}"),
        },
        Action::Button { client, button, ms } => format!("button {client} {button} {ms}"),
        Action::Aim { client, ms } => format!("aim {client} {ms}"),
        Action::Click {
            client,
            x,
            y,
            right,
        } => {
            format!(
                "{} {client} {x} {y}",
                if *right { "rclick" } else { "click" }
            )
        }
        Action::Move { client, x, y } => format!("move {client} {x} {y}"),
        Action::Wheel { client, steps } => format!("wheel {client} {steps}"),
        Action::Dodge { client, dir } => format!("key {client} shift 60 ; dodge {dir}"),
        Action::Wear { client, item, cell } => format!("wear {client} {item} {cell}"),
        Action::Picture { label } => format!("picture {label}"),
    }
}

pub(super) fn step_millis(action: &Action) -> u64 {
    match action {
        Action::Wait { ms }
        | Action::Key { ms, .. }
        | Action::Button { ms, .. }
        | Action::Aim { ms, .. } => *ms,
        Action::Look { .. } | Action::Click { .. } | Action::Move { .. } | Action::Wheel { .. } => {
            150
        }
        Action::Face { .. } => 2_000,
        Action::Go { timeout, .. } => u64::from(timeout.unwrap_or(20.0).max(1.0) as u32) * 1_000,
        Action::Dodge { .. } => 550,
        Action::Wear { .. } => 4_000,
        Action::Picture { .. } => 700,
    }
}

fn dodge(slot: Slot, dir: &str) -> Result<()> {
    let key = match dir {
        "forward" => Some("w"),
        "left" => Some("a"),
        "right" => Some("d"),
        "back" => None,
        other => return Err(format!("Unknown dodge direction {other}").into()),
    };
    thread::scope(|scope| {
        let held = key.map(|key| {
            scope.spawn(move || {
                input::post("key", slot, &[key.to_owned(), "350".to_owned()])
                    .map_err(|e| e.to_string())
            })
        });
        thread::sleep(Duration::from_millis(150));
        let result = input::post("key", slot, &["shift".to_owned(), "60".to_owned()]);
        let joined = held.map(|handle| {
            handle
                .join()
                .map_err(|_| "dodge key thread failed".to_owned())
        });
        result?;
        if let Some(joined) = joined {
            joined??;
        }
        Ok(())
    })
}

fn wear(slot: Slot, item: &str, cell: u32) -> Result<()> {
    if !(1..=4).contains(&cell) {
        return Err(format!("Wear cell must be 1 to 4, got {cell}").into());
    }
    input::post("key", slot, &["tab".to_owned(), "700".to_owned()])?;
    thread::sleep(Duration::from_millis(700));
    let x = 677 + 45 * (cell.cast_signed() - 1);
    let y = 262;
    for _ in 0..2 {
        input::post("click", slot, &[x.to_string(), y.to_string()])?;
    }
    thread::sleep(Duration::from_millis(900));
    input::post("move", slot, &["440".to_owned(), "690".to_owned()])?;
    thread::sleep(Duration::from_millis(300));
    input::post("key", slot, &["tab".to_owned(), "700".to_owned()])?;
    let _ = item;
    Ok(())
}

fn slot_of(client: &str, clients: &[Slot]) -> Result<Slot> {
    let slot: Slot = client.parse()?;
    if !clients.contains(&slot) {
        return Err(format!("Scenario client {slot} is not in its pair").into());
    }
    Ok(slot)
}

#[expect(clippy::too_many_lines, reason = "one arm per scenario action")]
pub(super) fn run_action(
    action: &Action,
    clients: &[Slot],
    out: &Path,
    actor: Slot,
) -> Result<Value> {
    match action {
        Action::Wait { ms } => {
            thread::sleep(Duration::from_millis(*ms));
            Ok(json!({"wait": ms}))
        }
        Action::Key { client, key, ms } => {
            let slot = slot_of(client, clients)?;
            input::post("key", slot, &[key.clone(), ms.to_string()])?;
            Ok(json!({"key": key, "client": client, "ms": ms}))
        }
        Action::Look { client, dx, dy } => {
            let slot = slot_of(client, clients)?;
            input::post("look", slot, &[dx.to_string(), dy.to_string()])?;
            Ok(json!({"look": [dx, dy], "client": client}))
        }
        Action::Face { client, target, at } => {
            let slot = slot_of(client, clients)?;
            match (target, at) {
                (Some(target), None) => {
                    let target: Slot = target.parse()?;
                    guide::face_slot(slot, target)
                }
                (None, Some(at)) => {
                    let (_, mark) = guide::resolve_place(at)?;
                    guide::face(slot, [mark.x, mark.y])
                }
                _ => Err("face needs exactly one of target or at".into()),
            }
        }
        Action::Go {
            client,
            at,
            route,
            tol,
            timeout,
        } => {
            let slot = slot_of(client, clients)?;
            let (_, mark) = guide::resolve_place(at)?;
            let value = guide::go_via(
                slot,
                [mark.x, mark.y],
                route.as_deref(),
                tol.unwrap_or_else(default_tol),
                Duration::from_secs_f32(timeout.unwrap_or_else(default_timeout)),
            )?;
            if value["ok"].as_bool() == Some(false) {
                return Err(format!(
                    "go failed: {}",
                    value["reason"].as_str().unwrap_or("no reason")
                )
                .into());
            }
            Ok(value)
        }
        Action::Button { client, button, ms } => {
            let slot = slot_of(client, clients)?;
            input::post("button", slot, &[button.clone(), ms.to_string()])?;
            Ok(json!({"button": button, "client": client, "ms": ms}))
        }
        Action::Aim { client, ms } => {
            let slot = slot_of(client, clients)?;
            input::post("button", slot, &["right".to_owned(), ms.to_string()])?;
            Ok(json!({"aim": ms, "client": client}))
        }
        Action::Click {
            client,
            x,
            y,
            right,
        } => {
            let slot = slot_of(client, clients)?;
            let command = if *right { "rclick" } else { "click" };
            input::post(command, slot, &[x.to_string(), y.to_string()])?;
            Ok(json!({"click": [x, y], "right": right, "client": client}))
        }
        Action::Move { client, x, y } => {
            let slot = slot_of(client, clients)?;
            input::post("move", slot, &[x.to_string(), y.to_string()])?;
            Ok(json!({"move": [x, y], "client": client}))
        }
        Action::Wheel { client, steps } => {
            let slot = slot_of(client, clients)?;
            input::post("wheel", slot, &[steps.to_string()])?;
            Ok(json!({"wheel": steps, "client": client}))
        }
        Action::Dodge { client, dir } => {
            let slot = slot_of(client, clients)?;
            dodge(slot, dir)?;
            Ok(json!({"dodge": dir, "client": client}))
        }
        Action::Wear { client, item, cell } => {
            let slot = slot_of(client, clients)?;
            wear(slot, item, *cell)?;
            Ok(json!({"wear": item, "cell": cell, "client": client}))
        }
        Action::Picture { label } => {
            let path = out.join(format!("{label}.png"));
            let paths = compare::compare_now(&path, label)?;
            let _ = actor;
            Ok(
                json!({"picture": paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>() }),
            )
        }
    }
}

pub(super) fn swap_label(label: &str) -> String {
    match label {
        "A" => "B".to_owned(),
        "B" => "A".to_owned(),
        other => other.to_owned(),
    }
}

fn swap_opt(label: Option<&String>) -> Option<String> {
    label.map(|label| swap_label(label))
}

impl Action {
    pub(super) fn swapped(&self) -> Self {
        match self {
            Action::Wait { ms } => Action::Wait { ms: *ms },
            Action::Key { client, key, ms } => Action::Key {
                client: swap_label(client),
                key: key.clone(),
                ms: *ms,
            },
            Action::Look { client, dx, dy } => Action::Look {
                client: swap_label(client),
                dx: *dx,
                dy: *dy,
            },
            Action::Face { client, target, at } => Action::Face {
                client: swap_label(client),
                target: swap_opt(target.as_ref()),
                at: at.clone(),
            },
            Action::Go {
                client,
                at,
                route,
                tol,
                timeout,
            } => Action::Go {
                client: swap_label(client),
                at: at.clone(),
                route: route.clone(),
                tol: *tol,
                timeout: *timeout,
            },
            Action::Button { client, button, ms } => Action::Button {
                client: swap_label(client),
                button: button.clone(),
                ms: *ms,
            },
            Action::Aim { client, ms } => Action::Aim {
                client: swap_label(client),
                ms: *ms,
            },
            Action::Click {
                client,
                x,
                y,
                right,
            } => Action::Click {
                client: swap_label(client),
                x: *x,
                y: *y,
                right: *right,
            },
            Action::Move { client, x, y } => Action::Move {
                client: swap_label(client),
                x: *x,
                y: *y,
            },
            Action::Wheel { client, steps } => Action::Wheel {
                client: swap_label(client),
                steps: *steps,
            },
            Action::Dodge { client, dir } => Action::Dodge {
                client: swap_label(client),
                dir: dir.clone(),
            },
            Action::Wear { client, item, cell } => Action::Wear {
                client: swap_label(client),
                item: item.clone(),
                cell: *cell,
            },
            Action::Picture { label } => Action::Picture {
                label: label.clone(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_json_is_tagged_by_do() {
        let action: Action =
            serde_json::from_value(json!({"do":"key","client":"A","key":"w","ms":800}))
                .expect("key action");
        assert!(matches!(action, Action::Key { ms: 800, .. }));
        let wait: Action = serde_json::from_value(json!({"do":"wait","ms":50})).expect("wait");
        assert!(matches!(wait, Action::Wait { ms: 50 }));
    }
}
