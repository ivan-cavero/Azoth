//! Identity check with the gateway: compare (observe) or redeem (enforce).
//!
//! One worker thread drains a small bounded queue; the tick only enqueues and
//! never waits on a socket. A job presents the V3 session UUID to the gateway
//! over the authenticated loopback route and receives the character and world
//! bound to the ticket. The client's declared values are only compared with
//! that bound identity. Logs contain no ticket, session UUID, secret or hash.

use std::fmt::Write as _;
use std::io::{self, Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::config::IdentityMode;
use crate::log::log_peer;

pub(crate) const COMPARE_PATH: &str = "/prod/game/local/entry/compare";
pub(crate) const REDEEM_PATH: &str = "/prod/game/local/entry/redeem";
pub(crate) const COMPARE_HEADER: &str = "X-Everfall-Identity-Compare";
pub(crate) const COMPARE_HEADER_VALUE: &str = "1";
pub(crate) const SECRET_HEADER: &str = "X-Everfall-Identity-Secret";

/// One overall deadline for connect, write and read together.
pub(crate) const PROBE_TIMEOUT: Duration = Duration::from_millis(250);
/// Maximum inbound queue depth; when full, checks are dropped and counted.
const PROBE_QUEUE_CAPACITY: usize = 4;
/// Small maximum HTTP response read (headers + body).
const MAX_RESPONSE_BYTES: usize = 512;
/// Small maximum declared body; the response body is four short lines.
const MAX_BODY_BYTES: usize = 256;

/// Identity bound to a ticket by a successful gateway check. Only this module
/// constructs it, from the bound character and world returned by the gateway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VerifiedCharacter {
    character_id: [u8; 16],
    world_id: [u8; 16],
}

impl VerifiedCharacter {
    fn from_check(character_id: [u8; 16], world_id: [u8; 16]) -> Self {
        Self {
            character_id,
            world_id,
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(character_id: [u8; 16], world_id: [u8; 16]) -> Self {
        Self::from_check(character_id, world_id)
    }

    pub(crate) const fn character_id(self) -> [u8; 16] {
        self.character_id
    }

    pub(crate) const fn world_id(self) -> [u8; 16] {
        self.world_id
    }
}

/// A successful enforce result delivered to the session it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IdentityResult {
    pub(crate) peer: SocketAddr,
    pub(crate) generation: u64,
    pub(crate) session_uuid: [u8; 16],
    pub(crate) declared_character: [u8; 16],
    pub(crate) declared_world: Option<[u8; 16]>,
    pub(crate) verified: VerifiedCharacter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TicketMatch {
    Initial,
    Refreshed,
    None,
}

impl TicketMatch {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Refreshed => "refreshed",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckStatus {
    Ok,
    Unknown,
    Expired,
    Reused,
    BadRequest,
    Failed,
}

impl CheckStatus {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unknown => "unknown",
            Self::Expired => "expired",
            Self::Reused => "reused",
            Self::BadRequest => "bad-request",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CheckOutcome {
    status: CheckStatus,
    ticket: TicketMatch,
    character: bool,
    world: bool,
    verified: Option<VerifiedCharacter>,
    elapsed_ms: u128,
}

impl CheckOutcome {
    fn failed(elapsed_ms: u128) -> Self {
        Self {
            status: CheckStatus::Failed,
            ticket: TicketMatch::None,
            character: false,
            world: false,
            verified: None,
            elapsed_ms,
        }
    }

    /// The exact log line body; no identifiers or secret.
    fn line(self, mode: IdentityMode) -> String {
        let mode_name = match mode {
            IdentityMode::Off => "off",
            IdentityMode::Observe => "observe",
            IdentityMode::Enforce => "enforce",
        };
        format!(
            "mode={mode_name} status={} ticket-match={} character-match={} world-match={} verified={} elapsed_ms={}",
            self.status.as_str(),
            self.ticket.as_str(),
            if self.character { "yes" } else { "no" },
            if self.world { "yes" } else { "no" },
            if self.verified.is_some() { "yes" } else { "no" },
            self.elapsed_ms
        )
    }
}

#[derive(Clone, Copy)]
struct Job {
    peer: SocketAddr,
    generation: u64,
    session_uuid: [u8; 16],
    character_id: [u8; 16],
    world_id: Option<[u8; 16]>,
    worldd: u64,
}

/// One worker thread and a bounded queue; submitting from the tick never blocks.
pub(crate) struct IdentityService {
    sender: Option<SyncSender<Job>>,
    results: Mutex<Receiver<IdentityResult>>,
    dropped: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    mode: IdentityMode,
}

impl IdentityService {
    /// Start the single worker for an observe or enforce mode.
    pub(crate) fn start(
        gateway: SocketAddr,
        secret: String,
        mode: IdentityMode,
    ) -> io::Result<Self> {
        Self::start_with_capacity(gateway, secret, mode, PROBE_QUEUE_CAPACITY)
    }

    fn start_with_capacity(
        gateway: SocketAddr,
        secret: String,
        mode: IdentityMode,
        capacity: usize,
    ) -> io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel::<Job>(capacity.max(1));
        let (result_sender, result_receiver) = mpsc::channel::<IdentityResult>();
        let dropped = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("identity-check".to_owned())
            .spawn(move || {
                while let Ok(job) = receiver.recv() {
                    if thread_stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let outcome = check(
                        gateway,
                        &secret,
                        mode,
                        job.session_uuid,
                        job.character_id,
                        job.world_id,
                        job.worldd,
                    );
                    log_peer(job.peer, format_args!("identity: {}", outcome.line(mode)));
                    if let Some(verified) = outcome.verified {
                        let _ = result_sender.send(IdentityResult {
                            peer: job.peer,
                            generation: job.generation,
                            session_uuid: job.session_uuid,
                            declared_character: job.character_id,
                            declared_world: job.world_id,
                            verified,
                        });
                    }
                }
            })?;
        Ok(Self {
            sender: Some(sender),
            results: Mutex::new(result_receiver),
            dropped,
            stop,
            thread: Some(thread),
            mode,
        })
    }

    pub(crate) const fn mode(&self) -> IdentityMode {
        self.mode
    }

    /// Queue one check without blocking. Returns false and counts it when full.
    pub(crate) fn submit(
        &self,
        peer: SocketAddr,
        generation: u64,
        session_uuid: [u8; 16],
        character_id: [u8; 16],
        world_id: Option<[u8; 16]>,
        worldd: u64,
    ) -> bool {
        let Some(sender) = &self.sender else {
            return false;
        };
        let job = Job {
            peer,
            generation,
            session_uuid,
            character_id,
            world_id,
            worldd,
        };
        match sender.try_send(job) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    /// Drain completed enforce checks without blocking.
    pub(crate) fn drain_results(&self) -> Vec<IdentityResult> {
        let receiver = self
            .results
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut results = Vec::new();
        while let Ok(result) = receiver.try_recv() {
            results.push(result);
        }
        results
    }

    /// Checks dropped because the bounded queue was full (tests and status).
    #[cfg(test)]
    pub(crate) fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl Drop for IdentityService {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn remaining(deadline: Instant) -> Option<Duration> {
    let left = deadline.checked_duration_since(Instant::now())?;
    (!left.is_zero()).then_some(left)
}

fn hex32(bytes: [u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn parse_hex32(value: &str) -> Option<[u8; 16]> {
    let bytes = value.trim().as_bytes();
    if bytes.len() != 32 {
        return None;
    }
    let nibble = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    };
    let mut out = [0_u8; 16];
    for (index, slot) in out.iter_mut().enumerate() {
        let high = nibble(bytes[index * 2])?;
        let low = nibble(bytes[index * 2 + 1])?;
        *slot = (high << 4) | low;
    }
    Some(out)
}

/// Run one identity check synchronously (worker and tests).
fn check(
    gateway: SocketAddr,
    secret: &str,
    mode: IdentityMode,
    session_uuid: [u8; 16],
    declared_character: [u8; 16],
    declared_world: Option<[u8; 16]>,
    worldd: u64,
) -> CheckOutcome {
    let started = Instant::now();
    let path = match mode {
        IdentityMode::Enforce => REDEEM_PATH,
        IdentityMode::Observe | IdentityMode::Off => COMPARE_PATH,
    };
    let mut body = format!("ticket={}\n", hex32(session_uuid));
    if mode == IdentityMode::Enforce {
        let _ = writeln!(body, "worldd={worldd:016x}");
    }
    let reply = match request(gateway, secret, path, &body) {
        Some(response) => parse_gateway_response(&response),
        None => None,
    };
    let elapsed_ms = started.elapsed().as_millis();
    let Some(reply) = reply else {
        return CheckOutcome::failed(elapsed_ms);
    };
    if reply.status != CheckStatus::Ok {
        return CheckOutcome {
            status: reply.status,
            ticket: TicketMatch::None,
            character: false,
            world: false,
            verified: None,
            elapsed_ms,
        };
    }
    let Some(bound_character) = reply.character else {
        return CheckOutcome::failed(elapsed_ms);
    };
    let Some(bound_world) = reply.world else {
        return CheckOutcome::failed(elapsed_ms);
    };
    let character = bound_character == declared_character;
    let world = declared_world == Some(bound_world);
    let verified = (mode == IdentityMode::Enforce && character && world)
        .then(|| VerifiedCharacter::from_check(bound_character, bound_world));
    CheckOutcome {
        status: reply.status,
        ticket: reply.ticket,
        character,
        world,
        verified,
        elapsed_ms,
    }
}

fn request(gateway: SocketAddr, secret: &str, path: &str, body: &str) -> Option<Vec<u8>> {
    let deadline = Instant::now() + PROBE_TIMEOUT;
    let mut stream = TcpStream::connect_timeout(&gateway, remaining(deadline)?).ok()?;
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {gateway}\r\nConnection: close\r\nContent-Type: text/plain\r\n{COMPARE_HEADER}: {COMPARE_HEADER_VALUE}\r\n{SECRET_HEADER}: {secret}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let request = request.as_bytes();
    let mut written = 0;
    while written < request.len() {
        stream.set_write_timeout(Some(remaining(deadline)?)).ok()?;
        match stream.write(&request[written..]) {
            Ok(0) => return None,
            Ok(count) => written += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    let mut response = Vec::with_capacity(MAX_RESPONSE_BYTES);
    let mut buffer = [0_u8; 128];
    let mut complete_at: Option<usize> = None;
    loop {
        if complete_at.is_some_and(|total| response.len() >= total) {
            break;
        }
        if response.len() >= MAX_RESPONSE_BYTES {
            return None;
        }
        stream.set_read_timeout(Some(remaining(deadline)?)).ok()?;
        let room = MAX_RESPONSE_BYTES - response.len();
        let step = room.min(buffer.len());
        match stream.read(&mut buffer[..step]) {
            Ok(0) => break,
            Ok(count) => {
                response.extend_from_slice(&buffer[..count]);
                if complete_at.is_none()
                    && let Some(split) =
                        response.windows(4).position(|window| window == b"\r\n\r\n")
                {
                    let head = core::str::from_utf8(&response[..split]).ok()?;
                    let length = content_length(head)?;
                    if length > MAX_BODY_BYTES {
                        return None;
                    }
                    let total = split + 4 + length;
                    if total > MAX_RESPONSE_BYTES {
                        return None;
                    }
                    complete_at = Some(total);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    Some(response)
}

fn content_length(head: &str) -> Option<usize> {
    head.lines().skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("Content-Length")
            .then(|| value.trim().parse::<usize>().ok())
            .flatten()
    })
}

struct GatewayReply {
    status: CheckStatus,
    ticket: TicketMatch,
    character: Option<[u8; 16]>,
    world: Option<[u8; 16]>,
}

fn parse_ticket_match(value: &str) -> Option<TicketMatch> {
    match value {
        "initial" => Some(TicketMatch::Initial),
        "refreshed" => Some(TicketMatch::Refreshed),
        "none" => Some(TicketMatch::None),
        _ => None,
    }
}

fn parse_status(value: &str) -> Option<CheckStatus> {
    match value {
        "ok" => Some(CheckStatus::Ok),
        "unknown" => Some(CheckStatus::Unknown),
        "expired" => Some(CheckStatus::Expired),
        "reused" => Some(CheckStatus::Reused),
        "bad-request" => Some(CheckStatus::BadRequest),
        _ => None,
    }
}

fn parse_gateway_response(response: &[u8]) -> Option<GatewayReply> {
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")?;
    let head = core::str::from_utf8(&response[..split]).ok()?;
    let status_ok = head.lines().next()?.starts_with("HTTP/1.1 200");
    if !status_ok {
        return None;
    }
    let length = content_length(head)?;
    let body = response.get(split + 4..split + 4 + length)?;
    if length > MAX_BODY_BYTES {
        return None;
    }
    let body = core::str::from_utf8(body).ok()?;
    let mut status = None;
    let mut ticket = TicketMatch::None;
    let mut character = None;
    let mut world = None;
    for line in body.lines() {
        let (key, value) = line.trim().split_once('=')?;
        match key {
            "status" => status = Some(parse_status(value)?),
            "ticket-match" => ticket = parse_ticket_match(value)?,
            "character" => character = Some(parse_hex32(value)?),
            "world" => world = Some(parse_hex32(value)?),
            _ => return None,
        }
    }
    let status = status?;
    if status == CheckStatus::Ok && (character.is_none() || world.is_none()) {
        return None;
    }
    Some(GatewayReply {
        status,
        ticket,
        character,
        world,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;

    fn header(body_len: usize) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Length: {body_len}\r\n\r\n")
    }

    fn ok_body(character: [u8; 16], world: [u8; 16]) -> String {
        format!(
            "status=ok\nticket-match=refreshed\ncharacter={}\nworld={}\n",
            hex32(character),
            hex32(world)
        )
    }

    fn reply_once(body: String) -> (SocketAddr, JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0_u8; 4096];
            let _ = stream.read(&mut buf);
            let response = format!("{}{body}", header(body.len()));
            let _ = stream.write_all(response.as_bytes());
        });
        (addr, handle)
    }

    #[test]
    fn line_has_only_mode_status_matches_and_elapsed() {
        let line = CheckOutcome {
            status: CheckStatus::Ok,
            ticket: TicketMatch::Refreshed,
            character: true,
            world: true,
            verified: Some(VerifiedCharacter::from_check([1; 16], [2; 16])),
            elapsed_ms: 7,
        }
        .line(IdentityMode::Enforce);
        assert_eq!(
            line,
            "mode=enforce status=ok ticket-match=refreshed character-match=yes world-match=yes verified=yes elapsed_ms=7"
        );
    }

    #[test]
    fn enforce_builds_verified_character_from_bound_values_not_declared_values() {
        let bound_character = [0x44; 16];
        let bound_world = [0x22; 16];
        let (addr, handle) = reply_once(ok_body(bound_character, bound_world));
        let outcome = check(
            addr,
            "secret",
            IdentityMode::Enforce,
            [0x14; 16],
            bound_character,
            Some(bound_world),
            9,
        );
        handle.join().expect("server");
        assert_eq!(outcome.status, CheckStatus::Ok);
        assert!(outcome.character && outcome.world);
        let verified = outcome.verified.expect("verified character");
        assert_eq!(verified.character_id(), bound_character);
        assert_eq!(verified.world_id(), bound_world);
    }

    #[test]
    fn victim_character_with_my_ticket_is_only_a_mismatch() {
        let bound_character = [0x44; 16];
        let bound_world = [0x22; 16];
        let (addr, handle) = reply_once(ok_body(bound_character, bound_world));
        let outcome = check(
            addr,
            "secret",
            IdentityMode::Enforce,
            [0x14; 16],
            [0x55; 16],
            Some(bound_world),
            9,
        );
        handle.join().expect("server");
        assert!(!outcome.character && outcome.world);
        assert!(outcome.verified.is_none());
    }

    #[test]
    fn observe_never_builds_verified_character_and_sends_compare_path_with_auth_headers() {
        let bound_character = [0x44; 16];
        let bound_world = [0x22; 16];
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0_u8; 4096];
            let count = stream.read(&mut buf).expect("read");
            let text = String::from_utf8_lossy(&buf[..count]).to_string();
            assert!(
                text.starts_with("POST /prod/game/local/entry/compare "),
                "{text}"
            );
            assert!(text.contains(&format!("Host: {addr}\r\n")), "{text}");
            assert!(
                text.contains("X-Everfall-Identity-Compare: 1\r\n"),
                "{text}"
            );
            assert!(
                text.contains("X-Everfall-Identity-Secret: secret\r\n"),
                "{text}"
            );
            let body = ok_body(bound_character, bound_world);
            let response = format!("{}{body}", header(body.len()));
            let _ = stream.write_all(response.as_bytes());
            text
        });
        let outcome = check(
            addr,
            "secret",
            IdentityMode::Observe,
            [0x14; 16],
            bound_character,
            Some(bound_world),
            9,
        );
        let request_text = handle.join().expect("server");
        assert!(outcome.character && outcome.world);
        assert!(outcome.verified.is_none(), "observe logs only");
        assert!(request_text.starts_with("POST /prod/game/local/entry/compare "));
    }

    #[test]
    fn failed_statuses_and_guessed_ticket_produce_no_identity() {
        for status in ["unknown", "expired", "reused", "bad-request"] {
            let (addr, handle) = reply_once(format!("status={status}\n"));
            let outcome = check(
                addr,
                "secret",
                IdentityMode::Enforce,
                [1; 16],
                [2; 16],
                Some([3; 16]),
                7,
            );
            handle.join().expect("server");
            assert_eq!(outcome.status.as_str(), status);
            assert!(outcome.verified.is_none());
        }
    }

    #[test]
    fn gateway_down_fails_within_the_overall_deadline() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        drop(listener);
        let started = Instant::now();
        let outcome = check(
            addr,
            "secret",
            IdentityMode::Enforce,
            [1; 16],
            [2; 16],
            None,
            7,
        );
        assert_eq!(outcome.status, CheckStatus::Failed);
        assert!(outcome.verified.is_none());
        assert!(started.elapsed() <= PROBE_TIMEOUT + Duration::from_millis(100));
    }

    #[test]
    fn trickling_gateway_obeys_one_overall_deadline_and_oversized_response_is_capped() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0_u8; 512];
            let _ = stream.read(&mut buf);
            let head = header(60);
            let _ = stream.write_all(head.as_bytes());
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(20));
                if stream.write_all(b"t").is_err() {
                    break;
                }
            }
        });
        let started = Instant::now();
        let outcome = check(addr, "s", IdentityMode::Observe, [1; 16], [2; 16], None, 0);
        assert_eq!(outcome.status, CheckStatus::Failed);
        assert!(started.elapsed() >= Duration::from_millis(190));
        assert!(started.elapsed() < Duration::from_millis(500));
        server.join().expect("server");

        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0_u8; 512];
            let _ = stream.read(&mut buf);
            let big = vec![b'x'; 64 * 1024];
            let _ = stream.write_all(header(big.len()).as_bytes());
            let _ = stream.write_all(&big);
        });
        let started = Instant::now();
        let outcome = check(addr, "s", IdentityMode::Observe, [1; 16], [2; 16], None, 0);
        assert_eq!(outcome.status, CheckStatus::Failed);
        assert!(started.elapsed() < Duration::from_millis(200));
        server.join().expect("server");
    }

    #[test]
    fn worker_drains_successful_result_and_drops_when_full_then_shuts_down_bounded() {
        let bound_character = [0x44; 16];
        let bound_world = [0x22; 16];
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        let holder = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0_u8; 512];
            let _ = stream.read(&mut buf);
            let body = ok_body(bound_character, bound_world);
            let response = format!("{}{body}", header(body.len()));
            let _ = stream.write_all(response.as_bytes());
        });
        let service = IdentityService::start_with_capacity(
            addr,
            "secret".to_owned(),
            IdentityMode::Enforce,
            1,
        )
        .expect("worker");
        let peer: SocketAddr = "127.0.0.1:27000".parse().expect("peer");
        assert!(service.submit(peer, 3, [0x14; 16], bound_character, Some(bound_world), 9));
        holder.join().expect("holder");
        let deadline = Instant::now() + Duration::from_millis(500);
        let mut results = Vec::new();
        while results.is_empty() && Instant::now() < deadline {
            results = service.drain_results();
            if results.is_empty() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].peer, peer);
        assert_eq!(results[0].generation, 3);
        drop(service);
    }

    #[test]
    fn full_queue_drops_and_counts_probes() {
        let (accepted_tx, accepted_rx) = mpsc::channel();
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        let holder = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = accepted_tx.send(());
            let mut buf = [0_u8; 512];
            let _ = stream.read(&mut buf);
            std::thread::sleep(Duration::from_millis(600));
            let _ = stream.write_all(header(0).as_bytes());
        });
        let service =
            IdentityService::start_with_capacity(addr, "s".to_owned(), IdentityMode::Observe, 1)
                .expect("worker");
        let peer: SocketAddr = "127.0.0.1:27000".parse().expect("peer");
        assert!(service.submit(peer, 1, [1; 16], [2; 16], None, 0));
        accepted_rx
            .recv_timeout(Duration::from_millis(500))
            .expect("worker reached gateway");
        assert!(service.submit(peer, 1, [1; 16], [2; 16], None, 0));
        assert!(!service.submit(peer, 1, [1; 16], [2; 16], None, 0));
        assert_eq!(service.dropped(), 1);
        drop(service);
        holder.join().expect("holder");
    }

    #[test]
    fn shutdown_does_not_hang_on_a_trickling_gateway() {
        let (accepted_tx, accepted_rx) = mpsc::channel();
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        let holder = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = accepted_tx.send(());
            let mut buf = [0_u8; 512];
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(header(60).as_bytes());
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(20));
                if stream.write_all(b"t").is_err() {
                    break;
                }
            }
        });
        let service =
            IdentityService::start_with_capacity(addr, "s".to_owned(), IdentityMode::Observe, 2)
                .expect("worker");
        let peer: SocketAddr = "127.0.0.1:27001".parse().expect("peer");
        assert!(service.submit(peer, 1, [1; 16], [2; 16], None, 0));
        accepted_rx
            .recv_timeout(Duration::from_millis(500))
            .expect("worker reached gateway");
        let started = Instant::now();
        drop(service);
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "worker shutdown hung: {:?}",
            started.elapsed()
        );
        holder.join().expect("holder");
    }
    use crate::corpus::post_v3_ladder;
    use crate::sessions::test_support::{
        CLOCK_MS, CONNECT_REQUEST, V3_REGISTRATION, hex_bytes, peer, sessions_with_single_ladder,
    };
    use crate::sessions::{
        Outgoing, PeerRegistration, Sessions, TrialConfig, VERIFIED_CACHE_TTL_MS,
    };

    fn registered() -> (Sessions, SocketAddr) {
        let ladder = post_v3_ladder(None).expect("ladder");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let address = peer(27_020);
        sessions.connect(address).expect("connect");
        let _ = sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS);
        let outgoing = sessions.on_app_data(address, &hex_bytes(V3_REGISTRATION), CLOCK_MS + 100);
        assert!(matches!(
            outgoing,
            Outgoing::Answered {
                v3_answered_now: true,
                ..
            }
        ));
        (sessions, address)
    }

    fn register_with_uuid(
        sessions: &mut Sessions,
        port: u16,
        uuid: &str,
    ) -> (SocketAddr, PeerRegistration) {
        register_with_uuid_at(sessions, port, uuid, CLOCK_MS + 100)
    }

    fn register_with_uuid_at(
        sessions: &mut Sessions,
        port: u16,
        uuid: &str,
        now: u32,
    ) -> (SocketAddr, PeerRegistration) {
        let address = peer(port);
        sessions.connect(address).expect("connect");
        let _ = sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), now);
        let mut v3 = hex_bytes(V3_REGISTRATION);
        let fixture = b"17148200-ab8f-4020-9942-6fcc87cbf9f4";
        let at = v3
            .windows(fixture.len())
            .position(|window| window == fixture)
            .expect("fixture UUID in V3");
        v3[at..at + fixture.len()].copy_from_slice(uuid.as_bytes());
        let outgoing = sessions.on_app_data(address, &v3, now);
        assert!(matches!(
            outgoing,
            Outgoing::Answered {
                v3_answered_now: true,
                ..
            }
        ));
        let registration = sessions.peer_registration(address).expect("registration");
        assert_eq!(registration.session_uuid, uuid_bytes(uuid));
        (address, registration)
    }

    fn uuid_bytes(text: &str) -> [u8; 16] {
        let hex: Vec<u8> = text.bytes().filter(|byte| *byte != b'-').collect();
        let mut bytes = [0_u8; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            let pair = std::str::from_utf8(&hex[index * 2..index * 2 + 2]).expect("hex pair");
            *byte = u8::from_str_radix(pair, 16).expect("hex byte");
        }
        bytes
    }

    fn apply_result(
        sessions: &mut Sessions,
        peer: SocketAddr,
        registration: PeerRegistration,
        verified: VerifiedCharacter,
        now_ms: u64,
    ) -> bool {
        let generation = sessions.peer_generation(peer).expect("generation");
        sessions.apply_identity_result(
            IdentityResult {
                peer,
                generation,
                session_uuid: registration.session_uuid,
                declared_character: registration.character_id,
                declared_world: registration.world_id,
                verified,
            },
            now_ms,
        )
    }

    #[test]
    fn enforce_result_stores_verified_character_and_cache_supports_reconnect_inside_limit() {
        let (mut sessions, first) = registered();
        let registration = sessions.peer_registration(first).expect("registration");
        let bound = VerifiedCharacter::from_check(
            registration.character_id,
            registration.world_id.expect("V3 world"),
        );
        assert!(apply_result(
            &mut sessions,
            first,
            registration,
            bound,
            1_000
        ));
        assert_eq!(sessions.verified_character(first), Some(bound));

        assert!(sessions.remove(first));
        sessions.expire_verified_cache(2_000);
        let inside = 2_000 + VERIFIED_CACHE_TTL_MS - 1;
        let second = peer(27_021);
        sessions.connect(second).expect("connect second");
        let _ = sessions.on_app_data(second, &hex_bytes(CONNECT_REQUEST), CLOCK_MS);
        let _ = sessions.on_app_data(second, &hex_bytes(V3_REGISTRATION), CLOCK_MS + 100);
        let reg2 = sessions.peer_registration(second).expect("registration 2");
        assert_eq!(reg2.session_uuid, registration.session_uuid);
        assert!(!sessions.has_other_live_session_uuid(second, reg2.session_uuid));
        assert!(sessions.apply_cached_identity(
            second,
            reg2.session_uuid,
            reg2.character_id,
            reg2.world_id,
            inside,
        ));
        assert_eq!(sessions.verified_character(second), Some(bound));
    }

    #[test]
    fn cache_reconnect_after_limit_drops_the_uuid() {
        let ladder = post_v3_ladder(None).expect("ladder");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let uuid = "33333333-3333-4333-8333-333333333333";
        let (first, registration) = register_with_uuid(&mut sessions, 27_030, uuid);
        let bound = VerifiedCharacter::from_check(
            registration.character_id,
            registration.world_id.expect("V3 world"),
        );
        assert!(apply_result(
            &mut sessions,
            first,
            registration,
            bound,
            1_000
        ));
        assert!(sessions.remove(first));
        sessions.expire_verified_cache(2_000);
        let inside = 2_000 + VERIFIED_CACHE_TTL_MS - 1;

        let (second, reg2) = register_with_uuid(&mut sessions, 27_031, uuid);
        assert!(sessions.apply_cached_identity(
            second,
            reg2.session_uuid,
            reg2.character_id,
            reg2.world_id,
            inside,
        ));
        assert!(sessions.remove(second));
        sessions.expire_verified_cache(inside);
        let after = inside + VERIFIED_CACHE_TTL_MS;
        let (third, reg3) = register_with_uuid(&mut sessions, 27_032, uuid);
        assert!(!sessions.apply_cached_identity(
            third,
            reg3.session_uuid,
            reg3.character_id,
            reg3.world_id,
            after,
        ));
        assert!(sessions.verified_character(third).is_none());
    }

    #[test]
    fn old_uuid_fails_while_newer_owner_is_connected_and_after_disconnect() {
        let ladder = post_v3_ladder(None).expect("ladder");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let old_uuid = "11111111-1111-4111-8111-111111111111";
        let new_uuid = "22222222-2222-4222-8222-222222222222";
        let (old_peer, old_reg) = register_with_uuid(&mut sessions, 27_033, old_uuid);
        let bound = VerifiedCharacter::from_check(
            old_reg.character_id,
            old_reg.world_id.expect("V3 world"),
        );
        assert!(apply_result(&mut sessions, old_peer, old_reg, bound, 1_000));
        assert!(sessions.remove(old_peer));
        sessions.expire_verified_cache(2_000);

        let (new_peer, new_reg) = register_with_uuid(&mut sessions, 27_034, new_uuid);
        assert_eq!(new_reg.character_id, old_reg.character_id);
        assert_eq!(new_reg.world_id, old_reg.world_id);
        assert!(apply_result(&mut sessions, new_peer, new_reg, bound, 2_500));

        // The newer owner has been silent since +100 ms; at +2000 ms the old UUID
        // connection replaces it and its cache lookup still misses the newer entry.
        let (old_live, old_live_reg) =
            register_with_uuid_at(&mut sessions, 27_035, old_uuid, CLOCK_MS + 2_000);
        assert!(sessions.peer_registration(old_live).is_some());
        assert!(!sessions.contains_peer(new_peer));
        assert!(!sessions.apply_cached_identity(
            old_live,
            old_live_reg.session_uuid,
            old_live_reg.character_id,
            old_live_reg.world_id,
            3_000,
        ));
        assert!(sessions.verified_character(old_live).is_none());

        assert!(sessions.remove(old_live));
        sessions.expire_verified_cache(4_000);
        let (old_after, old_after_reg) = register_with_uuid(&mut sessions, 27_036, old_uuid);
        assert!(!sessions.apply_cached_identity(
            old_after,
            old_after_reg.session_uuid,
            old_after_reg.character_id,
            old_after_reg.world_id,
            4_500,
        ));
        assert!(sessions.verified_character(old_after).is_none());
    }

    #[test]
    fn retransmitted_v3_keeps_identity_and_living_session_refuses_second_connection() {
        let (mut sessions, first) = registered();
        let registration = sessions.peer_registration(first).expect("registration");
        let generation = sessions.peer_generation(first).expect("generation");
        let bound = VerifiedCharacter::from_check([0x44; 16], [0x22; 16]);
        assert!(sessions.apply_identity_result(
            IdentityResult {
                peer: first,
                generation,
                session_uuid: registration.session_uuid,
                declared_character: registration.character_id,
                declared_world: registration.world_id,
                verified: bound,
            },
            1_000,
        ));
        let duplicate = sessions.on_app_data(first, &hex_bytes(V3_REGISTRATION), CLOCK_MS + 200);
        assert!(matches!(
            duplicate,
            Outgoing::Answered {
                v3_answered_now: false,
                ..
            }
        ));
        assert_eq!(sessions.verified_character(first), Some(bound));

        // The living first session keeps the character; the second same-ticket
        // connection is refused and a replay redeem is not verified.
        let second = peer(27_022);
        sessions.connect(second).expect("connect second");
        let _ = sessions.on_app_data(second, &hex_bytes(CONNECT_REQUEST), CLOCK_MS);
        let _ = sessions.on_app_data(second, &hex_bytes(V3_REGISTRATION), CLOCK_MS + 300);
        assert!(!sessions.contains_peer(second));
        assert_eq!(sessions.verified_character(first), Some(bound));

        // A different worldd process may rebind an unexpired chain; this worldd's reused result has no identity.
        let (addr, handle) = reply_once("status=reused\n".to_owned());
        let outcome = check(
            addr,
            "secret",
            IdentityMode::Enforce,
            registration.session_uuid,
            registration.character_id,
            registration.world_id,
            9,
        );
        handle.join().expect("server");
        assert_eq!(outcome.status, CheckStatus::Reused);
        assert!(outcome.verified.is_none());
    }

    #[test]
    fn identity_result_only_applies_to_the_same_generation_and_registration() {
        let (mut sessions, peer_addr) = registered();
        let registration = sessions.peer_registration(peer_addr).expect("registration");
        let generation = sessions.peer_generation(peer_addr).expect("generation");
        let bound = VerifiedCharacter::from_check([0x44; 16], [0x22; 16]);
        let wrong_generation = IdentityResult {
            peer: peer_addr,
            generation: generation + 1,
            session_uuid: registration.session_uuid,
            declared_character: registration.character_id,
            declared_world: registration.world_id,
            verified: bound,
        };
        assert!(!sessions.apply_identity_result(wrong_generation, 1_000));
        assert!(sessions.verified_character(peer_addr).is_none());
    }

    fn entry_replies() -> Vec<Vec<u8>> {
        let ladder = post_v3_ladder(None).expect("ladder");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let address = peer(27_023);
        sessions.connect(address).expect("connect");
        let mut replies = answered_replies_local(sessions.on_app_data(
            address,
            &hex_bytes(CONNECT_REQUEST),
            CLOCK_MS,
        ));
        replies.extend(answered_replies_local(sessions.on_app_data(
            address,
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 100,
        )));
        replies
    }

    fn answered_replies_local(outgoing: Outgoing) -> Vec<Vec<u8>> {
        let Outgoing::Answered { answer, .. } = outgoing else {
            return Vec::new();
        };
        answer.replies
    }

    #[test]
    fn off_and_observe_entry_bytes_are_identical() {
        let off = entry_replies();
        let service = IdentityService::start_with_capacity(
            "127.0.0.1:1".parse().expect("addr"),
            "secret".to_owned(),
            IdentityMode::Observe,
            2,
        )
        .expect("observe worker");
        let observe = entry_replies();
        assert_eq!(off, observe);
        drop(service);
    }
}
