//! Per-peer REP sessions and their pacing deadlines.

use std::collections::HashMap;
use std::net::SocketAddr;

use everfall_world::{Decision, PostV3Ladder, RepAnswer, RepError, RepSession};

fn collect_objectives(ids: impl Iterator<Item = u64>) -> Vec<u64> {
    ids.collect()
}

/// Process-wide trial configuration copied into each peer's new session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TrialConfig {
    /// Trial actor GUID from `argv[2]`, if the process was given one.
    pub(crate) actor_guid: Option<[u8; 16]>,
    /// Trial objective catalog from the remaining arguments.
    pub(crate) catalog: Vec<u64>,
}

impl TrialConfig {
    /// Build one fresh session for a peer, seeding the trial objectives.
    fn new_session(&self) -> Result<(RepSession, Option<Decision>), String> {
        let mut session = match self.actor_guid {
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
        self.new_session().map(|(_, decision)| decision)
    }
}

/// One REP session per connected peer, plus the shared captured ladder.
#[derive(Debug)]
pub(crate) struct Sessions {
    by_peer: HashMap<SocketAddr, RepSession>,
    ladder: Option<PostV3Ladder>,
    trial: TrialConfig,
}

/// The outcome of one application datagram for a peer.
#[derive(Debug)]
pub(crate) enum Outgoing {
    /// The datagram came from an address with no session and was dropped.
    Dropped,
    /// The world could not frame one of its own replies.
    Error(RepError),
    /// The world answered and reported what the datagram contained.
    Answered {
        answer: RepAnswer,
        retained_objectives: Option<Vec<u64>>,
        time_taught: bool,
        time_facet: Option<u64>,
        connect_answered: Option<u32>,
        v3_answered_now: bool,
    },
}

/// One datagram the session pump produced, with the log line it belongs to.
#[derive(Debug)]
pub(crate) enum Pumped {
    Ladder {
        peer: SocketAddr,
        datagram: Vec<u8>,
    },
    Resend {
        peer: SocketAddr,
        datagram: Vec<u8>,
        in_flight: usize,
    },
    LadderError {
        peer: SocketAddr,
        error: RepError,
    },
    ResendError {
        peer: SocketAddr,
        error: RepError,
    },
}

impl Sessions {
    /// Create an empty session map with the shared ladder and trial config.
    pub(crate) fn new(trial: TrialConfig, ladder: Option<PostV3Ladder>) -> Self {
        Self {
            by_peer: HashMap::new(),
            ladder,
            trial,
        }
    }

    /// Create the peer's fresh REP session and arm it with a clone of the ladder.
    pub(crate) fn connect(&mut self, peer: SocketAddr) -> Result<(), String> {
        let (mut session, _seeded) = self.trial.new_session()?;
        if let Some(ladder) = self.ladder.clone() {
            session.set_ladder(ladder);
        }
        self.by_peer.insert(peer, session);
        Ok(())
    }

    /// Retire the peer's session, returning whether one existed.
    pub(crate) fn remove(&mut self, peer: SocketAddr) -> bool {
        self.by_peer.remove(&peer).is_some()
    }

    /// Smallest session deadline in milliseconds, or `None` when none is armed.
    pub(crate) fn wait_ms(&self, now: u32) -> Option<u32> {
        self.by_peer
            .values()
            .filter_map(|session| session.ladder_wait_ms(now))
            .min()
    }

    /// Hand one application datagram to its peer's session.
    pub(crate) fn on_app_data(&mut self, peer: SocketAddr, data: &[u8], now: u32) -> Outgoing {
        let Some(session) = self.by_peer.get_mut(&peer) else {
            return Outgoing::Dropped;
        };
        let was_answered = session.v3_responded();
        let connect_replies_before = session.connect_replies();
        let time_facet_before = session.time_facet();
        match session.on_app_data_reported(data, now) {
            Ok(answer) => {
                let retained_objectives = if answer.journal.is_empty() {
                    None
                } else {
                    session.tracked_objectives().map(collect_objectives)
                };
                let time_taught =
                    answer.time_facet.is_some() && answer.time_facet != time_facet_before;
                let time_facet = session.time_facet();
                let connect_replies = session.connect_replies();
                let connect_answered =
                    (connect_replies != connect_replies_before).then_some(connect_replies);
                let v3_answered_now = !was_answered && session.v3_responded();
                Outgoing::Answered {
                    answer,
                    retained_objectives,
                    time_taught,
                    time_facet,
                    connect_answered,
                    v3_answered_now,
                }
            }
            Err(error) => Outgoing::Error(error),
        }
    }

    /// Answer the peer's time sync with the supplied world clock.
    pub(crate) fn answer_time(
        &mut self,
        peer: SocketAddr,
        fallback_actor_word: u64,
        time_of_day: u64,
        clock_ms: u32,
    ) -> Result<Vec<Vec<u8>>, RepError> {
        let Some(session) = self.by_peer.get_mut(&peer) else {
            return Ok(Vec::new());
        };
        let actor_word = session.actor_word().unwrap_or(fallback_actor_word);
        session.answer_time(actor_word, time_of_day, clock_ms)
    }

    /// Pump every peer's due ladder datagrams and overdue resends.
    pub(crate) fn pump(&mut self, now: u32) -> Vec<Pumped> {
        let mut addresses: Vec<SocketAddr> = self.by_peer.keys().copied().collect();
        addresses.sort_unstable();
        let mut actions = Vec::new();
        for peer in addresses {
            let Some(session) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            match session.tick(now) {
                Ok(replies) => {
                    for datagram in replies {
                        actions.push(Pumped::Ladder { peer, datagram });
                    }
                }
                Err(error) => actions.push(Pumped::LadderError { peer, error }),
            }
            match session.resend_due(now) {
                Ok(resends) => {
                    let in_flight = session.in_flight();
                    for datagram in resends {
                        actions.push(Pumped::Resend {
                            peer,
                            datagram,
                            in_flight,
                        });
                    }
                }
                Err(error) => actions.push(Pumped::ResendError { peer, error }),
            }
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::post_v3_ladder;

    fn hex_bytes(value: &str) -> Vec<u8> {
        crate::corpus::hex_bytes(value).expect("valid hex fixture")
    }

    /// Real `SM_CONNECT_REQUEST` datagram, envelope sequence 2.
    const CONNECT_REQUEST: &str =
        "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";

    /// Real V3 registration request datagram, envelope sequence 5.
    const V3_REGISTRATION: &str = "81010005f00205045b000300000000890bd9290000099d0c00090200f00e0113970c0a5d06000000040436303331000000030334303000000002010e00f00501074a6176656c696e00000005073630303431351800f23700085b52455441494c5d00287369673a31373134383230302d616238662d343032302d393934322d3666636338376362663966340e3132372e302e302e313a393030302430300200102d0700702d343030302d380500000f00030200333124310100102d08000b0500040200ff473d616d7a6e312e646576656c6f706572506572736f6e6149642e66633930366330372d343261322d326464312d663539662d39633536636634663231326300103b321137363536313139373936303238373933300024d300116000006ace96fe0400045701520a000001010d002f01015b0003af8620737465616d7c61350200ffffad506135613561";

    const CLOCK_MS: u32 = 0x9947_9CB9;

    fn peer(port: u16) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], port))
    }

    fn answered_replies(outgoing: Outgoing) -> Vec<Vec<u8>> {
        assert!(matches!(outgoing, Outgoing::Answered { .. }));
        let Outgoing::Answered { answer, .. } = outgoing else {
            return Vec::new();
        };
        answer.replies
    }

    #[test]
    fn two_peers_get_independent_envelope_sequences() {
        let ladder = post_v3_ladder(None).expect("all ladder rungs load");
        let mut sessions = Sessions::new(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_000);
        let peer_b = peer(27_001);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");

        for address in [peer_a, peer_b] {
            let flight = answered_replies(sessions.on_app_data(
                address,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1, "connect flight for {address}");
            let registration = answered_replies(sessions.on_app_data(
                address,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
            assert_eq!(
                registration.len(),
                2,
                "registration answer and ACK for {address}"
            );
        }

        let pumped = sessions.pump(CLOCK_MS + 100);
        assert_eq!(pumped.len(), 2, "one due datagram per peer");
        let mut by_peer = Vec::new();
        for action in pumped {
            if let Pumped::Ladder { peer, datagram } = action {
                by_peer.push((peer, datagram));
            }
        }
        assert_eq!(by_peer.len(), 2, "one ladder datagram per peer");
        assert_eq!(by_peer[0].0, peer_a);
        assert_eq!(by_peer[1].0, peer_b);
        assert_eq!(
            by_peer[0].1, by_peer[1].1,
            "each peer starts its own envelope sequence"
        );
    }

    #[test]
    fn unknown_peer_data_is_dropped() {
        let mut sessions = Sessions::new(TrialConfig::default(), None);
        let outgoing = sessions.on_app_data(peer(27_002), &hex_bytes(CONNECT_REQUEST), CLOCK_MS);
        assert!(matches!(outgoing, Outgoing::Dropped));
        assert!(sessions.by_peer.is_empty());
        assert!(sessions.pump(CLOCK_MS).is_empty());
    }

    #[test]
    fn connect_and_remove_manage_peer_sessions_and_deadlines() {
        let trial = TrialConfig {
            actor_guid: Some([0x11; 16]),
            catalog: vec![0xaa, 0xbb],
        };
        assert_eq!(
            trial.validate().expect("trial catalog validates"),
            Some(Decision::Accepted)
        );
        let ladder = post_v3_ladder(Some([0x11; 16])).expect("ladder loads");
        let mut sessions = Sessions::new(trial, Some(ladder));
        let peer_a = peer(27_003);
        let peer_b = peer(27_004);

        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        assert_eq!(sessions.by_peer.len(), 2);
        assert_eq!(sessions.wait_ms(CLOCK_MS), None, "nothing armed yet");

        let _ =
            answered_replies(sessions.on_app_data(peer_a, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
        let _ = answered_replies(sessions.on_app_data(
            peer_a,
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 100,
        ));
        assert!(sessions.wait_ms(CLOCK_MS + 100).is_some());
        let pumped = sessions.pump(CLOCK_MS + 100);
        assert_eq!(pumped.len(), 1, "only the armed peer has a due datagram");
        assert!(matches!(
            &pumped[0],
            Pumped::Ladder { peer, .. } if *peer == peer_a
        ));
        assert!(sessions.remove(peer_a));
        assert!(!sessions.remove(peer_a));
        assert_eq!(sessions.by_peer.len(), 1);
        assert_eq!(
            sessions.wait_ms(CLOCK_MS + 100),
            None,
            "removing one peer retires its deadline"
        );
        assert!(matches!(
            sessions.on_app_data(peer_a, &hex_bytes(CONNECT_REQUEST), CLOCK_MS),
            Outgoing::Dropped
        ));
        assert!(sessions.by_peer.contains_key(&peer_b));
    }

    #[test]
    fn trial_peers_keep_independent_journal_state() {
        let trial = TrialConfig {
            actor_guid: Some([0x22; 16]),
            catalog: vec![0xaa, 0xbb],
        };
        let mut sessions = Sessions::new(trial, None);
        let peer_a = peer(27_005);
        let peer_b = peer(27_006);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let cleared = sessions
            .by_peer
            .get_mut(&peer_a)
            .expect("session A")
            .seed_tracked_objectives(Vec::<u64>::new());
        assert_eq!(cleared, Some(Decision::Accepted));
        let a: Vec<u64> = sessions
            .by_peer
            .get(&peer_a)
            .and_then(|session| session.tracked_objectives().map(collect_objectives))
            .expect("A tracked");
        let b: Vec<u64> = sessions
            .by_peer
            .get(&peer_b)
            .and_then(|session| session.tracked_objectives().map(collect_objectives))
            .expect("B tracked");
        assert!(a.is_empty());
        assert_eq!(b, vec![0xaa, 0xbb]);
    }
}
