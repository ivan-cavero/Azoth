//! Authenticated local session control from `efm` to `everfall-worldd`.
//!
//! The launcher creates a mailslot restricted to the current user and inherits
//! its read handle into worldd as stdin (`EVERFALL_WORLD_CONTROL=1`). A fresh
//! `efm` invocation sends a line to that mailslot and waits on its own private
//! reply mailslot. Only session lookup by loopback port and a
//! generation-conditional close exist; there is no generic admin operation.

use crate::client::Result;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::io::{FromRawHandle, OwnedHandle},
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::{
            Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW,
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        },
        System::Mailslots::CreateMailslotW,
    },
    core::{HSTRING, w},
};

/// Environment switch read by worldd to enable the inherited control reader.
pub(crate) const ENABLE_ENV: &str = "EVERFALL_WORLD_CONTROL";
/// Fixed private inbound mailslot; the server handle is inherited by worldd.
const INBOUND_NAME: &str = r"\\.\mailslot\everfall-worldd-control";
/// Per-request reply mailslot prefix: `everfall-efm-<token>`.
const REPLY_PREFIX: &str = r"\\.\mailslot\everfall-efm-";
const MAX_MESSAGE: u32 = 512;
const REPLY_TIMEOUT_MS: u32 = 500;
const MESSAGE_SIZE: usize = MAX_MESSAGE as usize;
/// Owner (current user) and SYSTEM only; other local users cannot open the slot.
const SECURITY_SDDL: windows::core::PCWSTR = w!("D:P(A;;GA;;;OW)(A;;GA;;;SY)");

/// One worldd session generation as named by worldd itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Session {
    pub(crate) instance: u64,
    pub(crate) generation: u64,
}

/// The answer to a generation-conditional close request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CloseOutcome {
    /// Worldd removed the exact session generation.
    Closed,
    /// Worldd refused the order; the session remains until another close path.
    Rejected(String),
}

/// The answer to a generation-conditional place request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PlaceOutcome {
    /// Worldd placed the exact session generation at the point.
    Placed,
    /// Worldd refused the order; the session is unchanged.
    Rejected(String),
}

/// The answer to a reset of the server-owned test creature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CreatureOutcome {
    /// Worldd put the test creature back at its origin.
    Reset,
    /// Worldd put the full-body pose at this state and sequence.
    Posed {
        /// Full-body state.
        state: u16,
        /// Full-body sequence.
        sequence: u16,
    },
    /// Worldd lowered the test creature's health.
    Damaged {
        /// Remaining health.
        health: u32,
        /// Maximum health.
        max_health: u32,
        /// Whether health reached zero.
        dead: bool,
    },
    /// Worldd refused or had no test creature.
    Rejected(String),
}

/// The inherited stdin mailslot for a worldd started by efm.
#[derive(Debug)]
pub(crate) struct Inbound {
    handle: OwnedHandle,
}

impl Inbound {
    /// Create the owner-only inbound mailslot with an inheritable server handle.
    pub(crate) fn create() -> Result<Self> {
        create_slot(INBOUND_NAME, u32::MAX).map(|handle| Self { handle })
    }

    /// Hand the server handle to worldd as its stdin.
    pub(crate) fn stdio(self) -> Stdio {
        Stdio::from(self.handle)
    }
}

#[derive(Debug)]
struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        // SAFETY: ConvertStringSecurityDescriptor allocated this descriptor and it is freed once.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}

fn create_slot(name: &str, read_timeout_ms: u32) -> Result<OwnedHandle> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the SDDL literal is static and the output descriptor is live until the guard drops.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            SECURITY_SDDL,
            1,
            &raw mut descriptor,
            None,
        )?;
    }
    let _window = SecurityDescriptor(descriptor);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: windows::core::BOOL(1),
    };
    let name = HSTRING::from(name);
    // SAFETY: attributes name a live descriptor and the handle is inherited by worldd's stdin.
    let handle = unsafe {
        CreateMailslotW(
            &name,
            MAX_MESSAGE,
            read_timeout_ms,
            Some(&raw const attributes),
        )?
    };
    // SAFETY: the freshly created handle is owned here and wrapped exactly once.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

struct ReplySlot {
    file: File,
}

impl ReplySlot {
    fn create(token: &str) -> Result<Self> {
        let name = format!("{REPLY_PREFIX}{token}");
        let handle = create_slot(&name, REPLY_TIMEOUT_MS)?;
        Ok(Self {
            file: File::from(handle),
        })
    }

    fn read_line(&mut self) -> Result<String> {
        let mut buffer = [0u8; MESSAGE_SIZE];
        let bytes = self.file.read(&mut buffer)?;
        Ok(String::from_utf8(buffer[..bytes].to_vec())?)
    }
}

fn new_token() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("{:x}-{:x}-{sequence:x}", std::process::id(), nanos as u64)
}

/// Look up the single live session bound to loopback game `port`.
///
/// `None` covers unavailable control, timeout, malformed/foreign reply and
/// worldd answering that no single session owns the port; all mean fallback.
pub(crate) fn session_for_port(port: u16) -> Option<Session> {
    session_at(INBOUND_NAME, port)
}

fn session_at(inbound: &str, port: u16) -> Option<Session> {
    let token = new_token();
    let response = exchange_at(inbound, &token, &format!("session {token} {port}"))?;
    parse_session(&response, &token)
}

fn parse_session(line: &str, token: &str) -> Option<Session> {
    let fields: Vec<&str> = line.split(' ').collect();
    match fields.as_slice() {
        ["session", got, "none"] if *got == token => None,
        ["session", got, instance, generation] if *got == token => Some(Session {
            instance: canonical_u64(instance)?,
            generation: canonical_u64(generation)?,
        }),
        _ => None,
    }
}

/// Ask worldd to close exactly `session`, never a reused port or a different generation.
pub(crate) fn close_session(session: Session) -> Option<CloseOutcome> {
    close_at(INBOUND_NAME, session)
}

/// Ask worldd to put the exact `session` at server coordinates `x,y`.
pub(crate) fn place_session(session: Session, x: f32, y: f32) -> Option<PlaceOutcome> {
    place_at(INBOUND_NAME, session, x, y)
}

/// Ask worldd to reset its server-owned test creature to the zone origin.
pub(crate) fn creature_reset() -> Option<CreatureOutcome> {
    let token = new_token();
    let request = format!("creature {token} reset");
    let response = exchange_at(INBOUND_NAME, &token, &request)?;
    parse_creature(&response, &token)
}

/// Ask worldd to lower its server-owned test creature's health by `amount`.
pub(crate) fn creature_damage(amount: u32) -> Option<CreatureOutcome> {
    let token = new_token();
    let request = format!("creature {token} damage {amount}");
    let response = exchange_at(INBOUND_NAME, &token, &request)?;
    parse_creature(&response, &token)
}

/// Put worldd's server-owned test creature at a full-body pose.
pub(crate) fn creature_pose(state: u16, sequence: u16) -> Option<CreatureOutcome> {
    let token = new_token();
    let request = format!("creature {token} pose {state} {sequence}");
    let response = exchange_at(INBOUND_NAME, &token, &request)?;
    parse_creature(&response, &token)
}

fn parse_creature(line: &str, token: &str) -> Option<CreatureOutcome> {
    let fields: Vec<&str> = line.split(' ').collect();
    match fields.as_slice() {
        ["creature", got, "reset"] if *got == token => Some(CreatureOutcome::Reset),
        ["creature", got, "damage", health, max_health, dead] if *got == token => {
            let dead = match *dead {
                "0" => false,
                "1" => true,
                _ => return None,
            };
            Some(CreatureOutcome::Damaged {
                health: canonical_u32(health)?,
                max_health: canonical_u32(max_health)?,
                dead,
            })
        }
        ["creature", got, "pose", state, sequence] if *got == token => {
            Some(CreatureOutcome::Posed {
                state: canonical_u16(state)?,
                sequence: canonical_u16(sequence)?,
            })
        }
        ["creature", got, "rejected", reason] if *got == token && valid_reason(reason) => {
            Some(CreatureOutcome::Rejected((*reason).to_owned()))
        }
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn place_session_at(
    inbound: &str,
    session: Session,
    x: f32,
    y: f32,
) -> Option<PlaceOutcome> {
    place_at(inbound, session, x, y)
}

fn place_at(inbound: &str, session: Session, x: f32, y: f32) -> Option<PlaceOutcome> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let token = new_token();
    let request = format!(
        "place {token} {} {} {x} {y}",
        session.instance, session.generation
    );
    let response = exchange_at(inbound, &token, &request)?;
    parse_place(&response, &token, session.generation)
}

fn parse_place(line: &str, token: &str, expected_generation: u64) -> Option<PlaceOutcome> {
    let fields: Vec<&str> = line.split(' ').collect();
    match fields.as_slice() {
        ["place", got, "placed", generation]
            if *got == token && canonical_u64(generation) == Some(expected_generation) =>
        {
            Some(PlaceOutcome::Placed)
        }
        ["place", got, "rejected", reason] if *got == token && valid_reason(reason) => {
            Some(PlaceOutcome::Rejected((*reason).to_owned()))
        }
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn close_session_at(inbound: &str, session: Session) -> Option<CloseOutcome> {
    close_at(inbound, session)
}

fn close_at(inbound: &str, session: Session) -> Option<CloseOutcome> {
    let token = new_token();
    let request = format!("close {token} {} {}", session.instance, session.generation);
    let response = exchange_at(inbound, &token, &request)?;
    parse_close(&response, &token, session.generation)
}

fn parse_close(line: &str, token: &str, expected_generation: u64) -> Option<CloseOutcome> {
    let fields: Vec<&str> = line.split(' ').collect();
    match fields.as_slice() {
        ["close", got, "closed", generation]
            if *got == token && canonical_u64(generation) == Some(expected_generation) =>
        {
            Some(CloseOutcome::Closed)
        }
        ["close", got, "rejected", reason] if *got == token && valid_reason(reason) => {
            Some(CloseOutcome::Rejected((*reason).to_owned()))
        }
        _ => None,
    }
}

fn exchange_at(inbound: &str, token: &str, request: &str) -> Option<String> {
    let mut reply = ReplySlot::create(token).ok()?;
    send(inbound, request).ok()?;
    let response = reply.read_line().ok()?;
    let line = response.trim_end_matches(['\r', '\n']);
    if line.contains(['\r', '\n']) {
        return None;
    }
    let mut fields = line.split(' ');
    let _command = fields.next()?;
    if fields.next() != Some(token) {
        return None;
    }
    Some(line.to_owned())
}

fn send(inbound: &str, request: &str) -> Result<()> {
    let mut slot = OpenOptions::new().write(true).open(inbound)?;
    let mut bytes = Vec::with_capacity(request.len() + 1);
    bytes.extend_from_slice(request.as_bytes());
    bytes.push(b'\n');
    slot.write_all(&bytes)?;
    Ok(())
}

fn canonical_u16(text: &str) -> Option<u16> {
    canonical_u64(text).and_then(|value| u16::try_from(value).ok())
}

fn canonical_u32(text: &str) -> Option<u32> {
    canonical_u64(text).and_then(|value| u32::try_from(value).ok())
}

fn canonical_u64(text: &str) -> Option<u64> {
    if text.is_empty() || text.len() > 20 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    text.parse::<u64>().ok()
}

fn valid_reason(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[cfg(test)]
pub(crate) fn test_name(label: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    format!(
        r"\\.\mailslot\everfall-test-{}-{sequence}-{label}",
        std::process::id()
    )
}

/// Start a tiny fake worldd that reads one request and writes the reply to the request token's slot.
#[cfg(test)]
pub(crate) fn spawn_reply_server(
    name: &str,
    reply: impl FnOnce(&str) -> String + Send + 'static,
) -> std::thread::JoinHandle<()> {
    let handle = create_slot(name, 5000).expect("test inbound mailslot");
    std::thread::spawn(move || {
        let mut server = File::from(handle);
        let mut buffer = [0u8; MESSAGE_SIZE];
        let bytes = server.read(&mut buffer).expect("read test request");
        let request = String::from_utf8(buffer[..bytes].to_vec()).expect("utf8 request");
        let request = request.trim_end_matches(['\r', '\n']).to_owned();
        let token = request.split(' ').nth(1).expect("request token").to_owned();
        let response = reply(&request);
        let path = format!(r"\\.\mailslot\everfall-efm-{token}");
        let mut slot = OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open reply mailslot");
        slot.write_all(format!("{response}\n").as_bytes())
            .expect("write reply");
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_round_trip_reads_the_generation_answered_by_worldd() {
        let name = test_name("query");
        let server = spawn_reply_server(&name, |request| {
            assert_eq!(request.split(' ').next(), Some("session"));
            assert_eq!(request.split(' ').nth(2), Some("27001"));
            let token = request.split(' ').nth(1).expect("token");
            format!("session {token} 55 7")
        });
        let found = session_at(&name, 27001).expect("session answer");
        server.join().expect("fake worldd");
        assert_eq!(
            found,
            Session {
                instance: 55,
                generation: 7
            }
        );
    }

    #[test]
    fn close_round_trip_requires_matching_token_and_generation() {
        let name = test_name("close");
        let server = spawn_reply_server(&name, |request| {
            assert_eq!(request.split(' ').next(), Some("close"));
            assert_eq!(request.split(' ').nth(2), Some("55"));
            assert_eq!(request.split(' ').nth(3), Some("7"));
            let token = request.split(' ').nth(1).expect("token");
            format!("close {token} closed 7")
        });
        let outcome = close_session_at(
            &name,
            Session {
                instance: 55,
                generation: 7,
            },
        )
        .expect("close answer");
        server.join().expect("fake worldd");
        assert_eq!(outcome, CloseOutcome::Closed);

        let rejected_name = test_name("rejected");
        let rejected = spawn_reply_server(&rejected_name, |request| {
            let token = request.split(' ').nth(1).expect("token");
            format!("close {token} rejected unknown-generation")
        });
        let outcome = close_session_at(
            &rejected_name,
            Session {
                instance: 55,
                generation: 8,
            },
        )
        .expect("rejected answer");
        rejected.join().expect("fake worldd");
        assert_eq!(
            outcome,
            CloseOutcome::Rejected(String::from("unknown-generation"))
        );
    }

    #[test]
    fn wrong_tokens_malformed_answers_and_missing_channels_fall_back() {
        let wrong = test_name("wrong-token");
        let server = spawn_reply_server(&wrong, |_| String::from("session other 55 7"));
        assert_eq!(session_at(&wrong, 27001), None);
        server.join().expect("fake worldd");

        let malformed = test_name("malformed");
        let server = spawn_reply_server(&malformed, |_| String::from("session ok bad 7"));
        assert_eq!(session_at(&malformed, 27001), None);
        server.join().expect("fake worldd");

        let missing = test_name("missing");
        assert_eq!(session_at(&missing, 27001), None);
        assert_eq!(
            close_session_at(
                &missing,
                Session {
                    instance: 1,
                    generation: 1
                }
            ),
            None
        );
    }

    #[test]
    fn close_reply_for_another_generation_is_not_trusted() {
        let name = test_name("wrong-generation");
        let server = spawn_reply_server(&name, |request| {
            let token = request.split(' ').nth(1).expect("token");
            format!("close {token} closed 9")
        });
        assert_eq!(
            close_session_at(
                &name,
                Session {
                    instance: 55,
                    generation: 7
                }
            ),
            None
        );
        server.join().expect("fake worldd");
    }

    #[test]
    fn place_round_trip_requires_matching_token_and_generation() {
        let name = test_name("place");
        let server = spawn_reply_server(&name, |request| {
            assert_eq!(request.split(' ').next(), Some("place"));
            assert_eq!(request.split(' ').nth(2), Some("55"));
            assert_eq!(request.split(' ').nth(3), Some("7"));
            assert_eq!(request.split(' ').nth(4), Some("9335.5"));
            assert_eq!(request.split(' ').nth(5), Some("2779.25"));
            let token = request.split(' ').nth(1).expect("token");
            format!("place {token} placed 7")
        });
        let outcome = place_session_at(
            &name,
            Session {
                instance: 55,
                generation: 7,
            },
            9335.5,
            2779.25,
        )
        .expect("place answer");
        server.join().expect("fake worldd");
        assert_eq!(outcome, PlaceOutcome::Placed);

        let rejected_name = test_name("place-rejected");
        let rejected = spawn_reply_server(&rejected_name, |request| {
            let token = request.split(' ').nth(1).expect("token");
            format!("place {token} rejected unknown-generation")
        });
        let outcome = place_session_at(
            &rejected_name,
            Session {
                instance: 55,
                generation: 8,
            },
            10.0,
            20.0,
        )
        .expect("rejected answer");
        rejected.join().expect("fake worldd");
        assert_eq!(
            outcome,
            PlaceOutcome::Rejected("unknown-generation".to_owned())
        );
    }

    #[test]
    fn damage_answer_reads_health_and_dead_flag() {
        assert_eq!(
            parse_creature("creature abc damage 80 100 0", "abc"),
            Some(CreatureOutcome::Damaged {
                health: 80,
                max_health: 100,
                dead: false,
            })
        );
        assert_eq!(
            parse_creature("creature abc damage 0 100 1", "abc"),
            Some(CreatureOutcome::Damaged {
                health: 0,
                max_health: 100,
                dead: true,
            })
        );
        assert_eq!(parse_creature("creature abc damage 80 100 2", "abc"), None);
        assert_eq!(
            parse_creature("creature other damage 80 100 0", "abc"),
            None
        );
        assert_eq!(
            parse_creature("creature abc pose 30 3", "abc"),
            Some(CreatureOutcome::Posed {
                state: 30,
                sequence: 3,
            })
        );
        assert_eq!(parse_creature("creature abc pose 70000 3", "abc"), None);
    }
}
