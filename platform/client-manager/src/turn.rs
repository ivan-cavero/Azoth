//! Login turns: one unclaimed turn at a time, owned by the client about to launch.
//!
//! `efm` writes the empty turn file the gateway reads at the title-screen token
//! exchange. When clients start together, the one whose token request arrives
//! first takes the oldest turn. Waiting for the turn to be claimed before the
//! next client launches makes the turn and the client unambiguous while the
//! client still needs no header or profile of its own.

use crate::client::{Result, SLOTS, Slot};
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

/// Longest wait for a launched client to reach the title-screen login exchange.
/// Recorded launch-to-exchange is 12-17 s; 45 s leaves room for a slow start.
pub(crate) const CLAIM_LIMIT: Duration = Duration::from_secs(45);
const POLL: Duration = Duration::from_millis(50);

/// The `next-logins` folder and how long a launched client may take to claim its turn.
#[derive(Debug)]
pub(crate) struct Turns {
    dir: PathBuf,
    limit: Duration,
    poll: Duration,
}

impl Turns {
    /// Turns in `dir`, waiting up to [`CLAIM_LIMIT`].
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            limit: CLAIM_LIMIT,
            poll: POLL,
        }
    }

    #[cfg(test)]
    fn timed(dir: PathBuf, limit: Duration, poll: Duration) -> Self {
        Self { dir, limit, poll }
    }

    /// The turn number of `slot`: A is instance 1, B instance 2...
    pub(crate) fn instance(slot: Slot) -> i64 {
        let index = SLOTS
            .iter()
            .position(|candidate| *candidate == slot)
            .unwrap_or(0);
        [1, 2, 3, 4][index]
    }

    /// Clear turns left by a launch that did not finish, write `slot`'s turn and
    /// return its path. Only one client starts at a time (the manager lock), so
    /// no other turn can be waiting now.
    pub(crate) fn announce(&self, slot: Slot) -> Result<PathBuf> {
        fs::create_dir_all(&self.dir)?;
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let is_turn = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<i64>().ok())
                .is_some();
            if is_turn {
                let _ = fs::remove_file(entry.path());
            }
        }
        let path = self.dir.join(Self::instance(slot).to_string());
        fs::write(&path, b"")?;
        Ok(path)
    }

    /// Wait until the gateway removes `path` at token exchange.
    pub(crate) fn wait_claimed(&self, slot: Slot, path: &Path) -> Result<()> {
        let started = Instant::now();
        while path.exists() {
            let elapsed = started.elapsed();
            if elapsed >= self.limit {
                let _ = fs::remove_file(path);
                return Err(format!(
                    "login_timeout: client {slot} did not claim login turn {} within {} s; its turn was cleared so the next client cannot take it",
                    Self::instance(slot),
                    self.limit.as_secs()
                )
                .into());
            }
            thread::sleep(self.poll.min(self.limit.saturating_sub(elapsed)));
        }
        Ok(())
    }

    /// Remove a turn when the launch failed after announcing it.
    pub(crate) fn withdraw(path: &Path) {
        let _ = fs::remove_file(path);
    }
}

/// Copy of the gateway's `take_announced_login` in
/// `server/crates/everfall-gateway/src/identity.rs`: oldest numeric turn, fresh
/// within 300 s, instance >= 1, removed under one claim lock. Keep in step.
#[cfg(test)]
fn claim_oldest(dir: &Path) -> Option<i64> {
    static CLAIM: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _claim = CLAIM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut waiting: Vec<(std::time::SystemTime, i64, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let instance = entry.file_name().to_str()?.parse::<i64>().ok()?;
            Some((
                entry.metadata().ok()?.modified().ok()?,
                instance,
                entry.path(),
            ))
        })
        .collect();
    waiting.sort();
    waiting.into_iter().find_map(|(at, instance, path)| {
        fs::remove_file(path).ok()?;
        let fresh = at
            .elapsed()
            .is_ok_and(|age| age <= Duration::from_secs(300));
        (fresh && instance >= 1).then_some(instance)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("efm-turn-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("turn folder");
        dir
    }

    /// A fake client: announce, launch, then the gateway claims the oldest turn.
    fn start_fake(turns: &Turns, slot: Slot, gate: &Mutex<()>) -> std::result::Result<i64, String> {
        let _one_at_a_time = gate.lock().expect("start gate");
        let turn = turns.announce(slot).map_err(|error| error.to_string())?;
        let dir = turns.dir.clone();
        let client = thread::spawn(move || claim_oldest(&dir));
        let waited = turns
            .wait_claimed(slot, &turn)
            .map_err(|error| error.to_string());
        let claimed = client
            .join()
            .expect("claim thread")
            .expect("a turn was waiting");
        waited?;
        Ok(claimed)
    }

    #[test]
    fn reversed_order_still_gives_each_slot_its_own_turn() {
        let dir = folder("reversed");
        let turns = Turns::timed(
            dir.clone(),
            Duration::from_secs(2),
            Duration::from_millis(1),
        );
        let gate = Mutex::new(());
        assert_eq!(start_fake(&turns, SLOTS[1], &gate), Ok(2));
        assert_eq!(start_fake(&turns, SLOTS[0], &gate), Ok(1));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_turn_left_by_a_client_that_never_started_is_not_taken_by_the_next() {
        let dir = folder("leftover");
        let turns = Turns::timed(
            dir.clone(),
            Duration::from_secs(2),
            Duration::from_millis(1),
        );
        fs::write(dir.join("1"), b"").expect("stale turn");
        let gate = Mutex::new(());
        assert_eq!(start_fake(&turns, SLOTS[1], &gate), Ok(2));
        assert!(!dir.join("1").exists(), "stale turn was cleared");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_client_that_never_claims_times_out_clears_its_turn_and_the_next_still_owns_itself() {
        let dir = folder("timeout");
        let turns = Turns::timed(
            dir.clone(),
            Duration::from_secs(1),
            Duration::from_millis(2),
        );
        let turn = turns.announce(SLOTS[0]).expect("announce A");
        let error = turns
            .wait_claimed(SLOTS[0], &turn)
            .expect_err("A never reached login");
        assert!(
            error.to_string().contains("login_timeout: client A"),
            "{error}"
        );
        assert!(
            error.to_string().contains("45") || error.to_string().contains("1 s"),
            "{error}"
        );
        assert!(!turn.exists(), "the turn was cleared");
        let gate = Mutex::new(());
        let turns = Turns::timed(
            dir.clone(),
            Duration::from_secs(2),
            Duration::from_millis(1),
        );
        assert_eq!(start_fake(&turns, SLOTS[1], &gate), Ok(2));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restarting_one_client_while_the_other_plays_keeps_its_turn() {
        let dir = folder("restart");
        let turns = Turns::timed(
            dir.clone(),
            Duration::from_secs(2),
            Duration::from_millis(1),
        );
        let gate = Mutex::new(());
        assert_eq!(start_fake(&turns, SLOTS[0], &gate), Ok(1));
        assert_eq!(start_fake(&turns, SLOTS[1], &gate), Ok(2));
        // A stays in the world; B is closed and started again.
        assert_eq!(start_fake(&turns, SLOTS[1], &gate), Ok(2));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_clients_started_at_once_get_their_own_turn_100_times() {
        let dir = folder("together");
        let turns = Arc::new(Turns::timed(
            dir.clone(),
            Duration::from_secs(2),
            Duration::from_millis(1),
        ));
        let gate = Arc::new(Mutex::new(()));
        for round in 0..100 {
            let a = {
                let turns = Arc::clone(&turns);
                let gate = Arc::clone(&gate);
                thread::spawn(move || start_fake(&turns, SLOTS[0], &gate))
            };
            let b = {
                let turns = Arc::clone(&turns);
                let gate = Arc::clone(&gate);
                thread::spawn(move || start_fake(&turns, SLOTS[1], &gate))
            };
            let a = a.join().expect("A thread");
            let b = b.join().expect("B thread");
            assert_eq!(
                (a, b),
                (Ok(1), Ok(2)),
                "round {round}: A and B must keep their own turns"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
