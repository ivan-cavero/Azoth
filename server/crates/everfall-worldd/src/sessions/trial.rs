//! The trial configuration from the command line, copied into each new session.

use everfall_world::{Decision, RepSession};

use crate::config::peer_actors_from_env;
use crate::corpus::hex_bytes;

/// Process-wide trial configuration copied into each peer's new session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TrialConfig {
    /// Actor GUIDs rotate, preferring free actors. An empty list means no
    /// journal actor (the legacy no-CLI-actor behavior).
    pub(crate) actors: Vec<[u8; 16]>,
    /// Trial objective catalog from the remaining arguments.
    pub(crate) catalog: Vec<u64>,
}

impl TrialConfig {
    /// Build one fresh session for a peer with `actor`, seeding the trial
    /// objectives from the global catalog.
    pub(super) fn new_session(
        &self,
        actor: Option<[u8; 16]>,
    ) -> Result<(RepSession, Option<Decision>), String> {
        let mut session = match actor {
            Some(guid) => RepSession::with_journal(guid, self.catalog.clone()),
            None => RepSession::new(),
        };
        let mut seeded = None;
        if !self.catalog.is_empty() {
            match session.seed_tracked_objectives(self.catalog.clone()) {
                Some(Decision::Rejected(rejection)) => {
                    return Err(format!("initial tracked selection rejected: {rejection:?}"));
                }
                Some(decision) => seeded = Some(decision),
                None => return Err("trial session has no player journal".into()),
            }
        }
        Ok((session, seeded))
    }

    /// Validate the trial arguments once at startup and report the seed decision.
    pub(crate) fn validate(&self) -> Result<Option<Decision>, String> {
        self.new_session(self.actors.first().copied())
            .map(|(_, decision)| decision)
    }
}

pub(crate) fn trial_config(mut args: impl Iterator<Item = String>) -> Result<TrialConfig, String> {
    let invalid = "expected a 16-byte actor GUID in hex after the port";
    let cli_actor = match args.next() {
        Some(actor) => {
            if actor.len() != 32 || !actor.is_ascii() {
                return Err(invalid.into());
            }
            let guid: [u8; 16] = hex_bytes(&actor)?.try_into().map_err(|_| invalid)?;
            Some(guid)
        }
        None => None,
    };
    let actors = peer_actors_from_env(cli_actor)?;
    let catalog = args
        .map(|id| {
            u64::from_str_radix(id.trim_start_matches("0x"), 16)
                .map_err(|_| "expected hexadecimal objective IDs".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TrialConfig { actors, catalog })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::collect_objectives;
    use crate::sessions::test_support::{peer, sessions_with_single_ladder};

    #[test]
    fn trial_peers_keep_independent_journal_state() {
        let trial = TrialConfig {
            actors: vec![[0x22; 16]],
            catalog: vec![0xaa, 0xbb],
        };
        let mut sessions = sessions_with_single_ladder(trial, None);
        let peer_a = peer(27_005);
        let peer_b = peer(27_006);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let cleared = sessions
            .by_peer
            .get_mut(&peer_a)
            .expect("session A")
            .session
            .seed_tracked_objectives(Vec::<u64>::new());
        assert_eq!(cleared, Some(Decision::Accepted));
        let a: Vec<u64> = sessions
            .by_peer
            .get(&peer_a)
            .and_then(|state| state.session.tracked_objectives().map(collect_objectives))
            .expect("A tracked");
        let b: Vec<u64> = sessions
            .by_peer
            .get(&peer_b)
            .and_then(|state| state.session.tracked_objectives().map(collect_objectives))
            .expect("B tracked");
        assert!(a.is_empty());
        assert_eq!(b, vec![0xaa, 0xbb]);
    }

    #[test]
    fn trial_config_requires_a_guid_before_objective_ids() {
        assert_eq!(
            trial_config(std::iter::empty()).expect("no trial"),
            TrialConfig::default()
        );
        let parsed = trial_config(
            ["00112233445566778899aabbccddeeff", "0xaa", "bb"]
                .into_iter()
                .map(String::from),
        )
        .expect("trial config");
        assert_eq!(
            parsed.actors,
            vec![[
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff,
            ]]
        );
        assert_eq!(parsed.catalog, vec![0xaa, 0xbb]);
        assert!(trial_config(["abc"].into_iter().map(String::from)).is_err());
    }
}
