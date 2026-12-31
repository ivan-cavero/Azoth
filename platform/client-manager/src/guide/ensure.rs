//! Start or reuse clients and bring them into the world.
use crate::{
    client::{self, Result, Slot},
    control::{self, Owner},
    input, progress,
};
use serde_json::{Value, json};
use std::{
    thread,
    time::{Duration, Instant},
};

/// Start and enter a client if needed, reusing a client already in the world.
pub(crate) fn ensure(slot: Slot) -> Result<Value> {
    let started = Instant::now();
    let mut launched = false;
    let mut retried = 0u32;
    if client::pid(slot).is_err() {
        loop {
            match client::start(slot, Owner::Ai) {
                Ok(_) => {
                    launched = true;
                    break;
                }
                Err(error) => {
                    let message = error.to_string();
                    if message.starts_with("login_timeout:") && retried < 2 {
                        retried += 1;
                        thread::sleep(Duration::from_secs(3));
                        continue;
                    }
                    return Err(error);
                }
            }
        }
    }
    let before = progress::read(slot)?;
    if before.stage == progress::Stage::InWorld {
        control::acquire(slot, None, 0)?;
        return Ok(json!({
            "client": slot,
            "in_world": true,
            "stage": "in_world",
            "launched": launched,
            "retried": retried,
            "ms": started.elapsed().as_millis() as u64,
        }));
    }
    control::acquire(slot, Some("Ensure in world"), 180)?;
    control::log(slot, &format!("{}: Ensure in world", control::agent()))?;
    let entered = input::enter_world(slot);
    let _ = control::acquire(slot, None, 0);
    let entered = entered?;
    let after = progress::read(slot)?;
    Ok(json!({
        "client": slot,
        "in_world": after.stage == progress::Stage::InWorld,
        "stage": after.stage,
        "character": entered.character.label(),
        "launched": launched,
        "retried": retried,
        "ms": started.elapsed().as_millis() as u64,
    }))
}

/// Ensure several clients at once; launches still serialize on the manager lock.
pub(crate) fn ensure_many(slots: &[Slot]) -> Result<Vec<Value>> {
    let results = thread::scope(|scope| {
        let handles: Vec<_> = slots
            .iter()
            .copied()
            .map(|slot| scope.spawn(move || ensure(slot).map_err(|e| e.to_string())))
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .map_err(|_| "ensure thread failed".to_owned())
                    .and_then(|result| result)
            })
            .collect::<Vec<_>>()
    });
    let mut values = Vec::with_capacity(results.len());
    for result in results {
        values.push(result?);
    }
    Ok(values)
}
