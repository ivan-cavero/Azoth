//! End-to-end tests of the simulated player against a fresh local worldd.

use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use everfall_sim_client::{
    ActionStep, Ending, FreezeOptions, PathMode, PresenceKind, RunConfig, SessionReport,
    run_session, run_with_reconnect,
};
use everfall_wire::SPAWN_BASELINE_EXTENTS;

const ACTOR_A: &str = "00112233445566778899aabbccddeeff";
const ACTOR_B: &str = "0a1b2c3d4e5f60718293a4b5c6d7e8f9";

fn actor_guid(hex: &str) -> [u8; 16] {
    assert_eq!(hex.len(), 32, "actor hex length");
    let mut actor = [0_u8; 16];
    let bytes = hex.as_bytes();
    for (index, slot) in actor.iter_mut().enumerate() {
        let text = std::str::from_utf8(&bytes[index * 2..index * 2 + 2]).expect("ascii actor hex");
        *slot = u8::from_str_radix(text, 16).expect("actor hex pair");
    }
    actor
}

fn actor_hex(actor: [u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in actor {
        write!(out, "{byte:02x}").expect("write actor hex");
    }
    out
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).expect("hex pair"))
        .collect()
}

fn fixture_spawn_body() -> Vec<u8> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = fs::read_to_string(root.join("research/fixtures/wire/wire-bodies.json"))
        .expect("wire body fixture");
    let at = text.find("\"wire_id\": 8,").expect("wire id 8");
    let key = "\"body\": \"";
    let start = text[at..].find(key).expect("body key") + key.len() + at;
    let end = text[start..].find('"').expect("body end") + start;
    hex_bytes(&text[start..end])
}

fn fixture_spawn_shape() -> (usize, usize, usize) {
    let body = fixture_spawn_body();
    let paperdoll = SPAWN_BASELINE_EXTENTS
        .iter()
        .find(|extent| extent.type_index == 3183)
        .expect("paperdoll extent")
        .payload_len;
    let backpack = SPAWN_BASELINE_EXTENTS
        .iter()
        .find(|extent| extent.key == 61 && extent.type_index == 1755)
        .expect("backpack extent")
        .payload_len;
    (body.len(), paperdoll, backpack)
}

struct WorldServer {
    child: Child,
    port: u16,
    lines: Arc<Mutex<Vec<String>>>,
    reader: Option<JoinHandle<()>>,
    certificate_path: PathBuf,
    certificate_pem: Vec<u8>,
}

impl WorldServer {
    fn start(actors: &[&str]) -> Self {
        Self::start_with_env(actors, &[])
    }

    fn start_with_env(actors: &[&str], extra_env: &[(&str, &str)]) -> Self {
        let probe = UdpSocket::bind("127.0.0.1:0").expect("free UDP port probe");
        let port = probe.local_addr().expect("probe addr").port();
        drop(probe);
        let binary = worldd_binary();
        assert!(
            binary.is_file(),
            "worldd binary not built next to test executable at {}",
            binary.display()
        );
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let certificate_path = std::env::temp_dir().join(format!(
            "everfall-sim-client-{}-{port}.pem",
            std::process::id()
        ));
        let _ = fs::remove_file(&certificate_path);
        let mut command = Command::new(binary);
        command
            .arg(port.to_string())
            .current_dir(root)
            .env("EVERFALL_PEER_ACTORS", actors.join(","))
            .env("EVERFALL_PUBLIC_CERT_FILE", &certificate_path)
            .env_remove("EVERFALL_NET_PORT")
            .env_remove("EVERFALL_WORLD_CONTROL")
            .env_remove("EVERFALL_MOVEMENT_FORCE_FILE")
            .env_remove("EVERFALL_TERRAIN_DIR")
            .env_remove("EVERFALL_WARDROBE_DIR")
            .env_remove("EVERFALL_ITEMS_FILE")
            .env_remove("EVERFALL_PERKS_FILE")
            .env_remove("EVERFALL_SEQUENCES_FILE")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (key, value) in extra_env {
            command.env(key, value);
        }
        let mut child = command.spawn().expect("spawn worldd");
        let stdout = child.stdout.take().expect("worldd stdout");
        let lines = Arc::new(Mutex::new(Vec::new()));
        let collected = Arc::clone(&lines);
        let (ready_tx, ready_rx) = mpsc::channel();
        let reader = thread::spawn(move || {
            let mut ready_sent = false;
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else {
                    break;
                };
                if !ready_sent && line.contains("listening on") {
                    ready_sent = true;
                    let _ = ready_tx.send(());
                }
                collected.lock().expect("log lines lock").push(line);
            }
        });
        let ready = ready_rx.recv_timeout(Duration::from_secs(10)).is_ok();
        if !ready {
            let _ = child.kill();
            let _ = child.wait();
        }
        assert!(ready, "worldd did not reach listening line");
        let certificate_pem = fs::read(&certificate_path).expect("worldd public certificate");
        assert!(!certificate_pem.is_empty(), "public certificate is empty");
        Self {
            child,
            port,
            lines,
            reader: Some(reader),
            certificate_path,
            certificate_pem,
        }
    }

    fn address(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }

    fn config(&self, path: PathMode, run_for: Duration, ending: Ending) -> RunConfig {
        RunConfig {
            character_id: RunConfig::default().character_id,
            world_id: RunConfig::default().world_id,
            path,
            run_for,
            actions: Vec::new(),
            ending,
            trusted_certificate_pem: self.certificate_pem.clone(),
            freeze: None,
            handshake_delay: None,
        }
    }

    fn config_with_freeze(
        &self,
        path: PathMode,
        run_for: Duration,
        ending: Ending,
        freeze: FreezeOptions,
    ) -> RunConfig {
        let mut config = self.config(path, run_for, ending);
        config.freeze = Some(freeze);
        config
    }

    fn lines(&self) -> Vec<String> {
        self.lines.lock().expect("log lines lock").clone()
    }

    fn wait_for(&self, needle: &str, minimum: usize) -> Vec<String> {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let lines = self.lines();
            if count_line(&lines, needle) >= minimum || std::time::Instant::now() >= deadline {
                return lines;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for WorldServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        let _ = fs::remove_file(&self.certificate_path);
    }
}

/// The worldd binary cargo built in the same profile as this running test.
fn worldd_binary() -> PathBuf {
    let executable = std::env::current_exe().expect("current test executable");
    let mut dir = executable.parent().expect("test executable directory");
    loop {
        if dir
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == "debug" || name == "release")
        {
            return dir.join(format!("everfall-worldd{}", std::env::consts::EXE_SUFFIX));
        }
        dir = dir.parent().expect("profile directory in test path");
    }
}

fn count_line(lines: &[String], needle: &str) -> usize {
    lines.iter().filter(|line| line.contains(needle)).count()
}

fn assert_initial_angles_zero(report: &SessionReport) {
    assert_eq!(
        report.initial_yaw.map(f32::to_bits),
        Some(0.0_f32.to_bits()),
        "initial yaw must be zero: {report:?}"
    );
    assert_eq!(
        report.initial_pitch.map(f32::to_bits),
        Some(0.0_f32.to_bits()),
        "initial pitch must be zero: {report:?}"
    );
}

fn hex_actor_events(report: &SessionReport) -> Vec<(PresenceKind, String)> {
    report.freeze.as_ref().map_or_default(|freeze| {
        freeze
            .presence_order
            .iter()
            .map(|event| (event.kind, actor_hex(event.actor)))
            .collect::<Vec<_>>()
    })
}

#[test]
fn delayed_first_handshake_flushes_batch_and_enters() {
    let server = WorldServer::start(&[ACTOR_A]);
    let mut config = server.config(
        PathMode::Stand,
        Duration::from_millis(200),
        Ending::CleanLeave,
    );
    config.handshake_delay = Some(Duration::from_millis(1000));
    let report = run_session(server.address(), &config).expect("delayed handshake enters");
    assert!(report.registered, "registered: {report:?}");
    assert!(report.entered, "entered: {report:?}");
    let lines = server.wait_for("registration answered", 1);
    let log = lines.join("\n");
    assert_eq!(count_line(&lines, "registration answered"), 1, "{log}");
    assert_eq!(
        count_line(&lines, "connect request answered (10)"),
        1,
        "{log}"
    );
}

#[test]
fn single_player_enters_walks_leaves_and_returns() {
    let server = WorldServer::start(&[ACTOR_A]);
    let config = server.config(
        PathMode::Walk,
        Duration::from_millis(700),
        Ending::CleanLeave,
    );
    let reports =
        run_with_reconnect(server.address(), &config, 1).expect("enter, walk, leave and reconnect");
    assert_eq!(reports.len(), 2, "first session and one reconnect");
    for (index, report) in reports.iter().enumerate() {
        assert!(
            report.registered,
            "session {} registered: {report:?}",
            index + 1
        );
        assert!(report.entered, "session {} entered: {report:?}", index + 1);
        assert!(
            report.time_to_enter.is_some(),
            "session {} enter time",
            index + 1
        );
        assert!(report.acks_sent > 0, "session {} sent ACKs", index + 1);
        assert!(
            report.records_received > 0,
            "session {} saw records",
            index + 1
        );
        assert_eq!(
            report.resends_seen,
            0,
            "session {} no resends: {report:?}",
            index + 1
        );
        assert!(
            report.own_actor == Some(actor_guid(ACTOR_A)),
            "session {} actor: {report:?}",
            index + 1
        );
        assert!(
            report.input_packets_sent >= 10,
            "session {} sent input: {report:?}",
            index + 1
        );
        assert!(
            report.walked_units > 2.0,
            "session {} walked its path: {report:?}",
            index + 1
        );
        assert_initial_angles_zero(report);
        assert!(report.udp_datagrams_sent > 0 && report.udp_bytes_sent > 0);
        assert!(report.udp_datagrams_received > 0 && report.udp_bytes_received > 0);
    }
    let lines = server.wait_for("close_notify", 2);
    let log = lines.join("\n");
    assert_eq!(count_line(&lines, "registration answered"), 2, "{log}");
    assert_eq!(count_line(&lines, "close_notify"), 2, "{log}");
    assert!(
        count_line(&lines, "movement-decision: action=accept") >= 2,
        "walk accepted in both sessions: {log}"
    );
    assert!(
        count_line(&lines, "movement-live") >= 2,
        "both sessions went live: {log}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("input: ") && line.contains("yaw=0.0000 pitch=0.0000")),
        "server saw zero initial angles: {log}"
    );
    assert_eq!(count_line(&lines, "NOT PARSED"), 0, "{log}");
    assert_eq!(count_line(&lines, "malformed=1"), 0, "{log}");
}

#[test]
fn two_players_see_each_other_enter_and_leave() {
    let server = WorldServer::start(&[ACTOR_A, ACTOR_B]);
    let address = server.address();
    let a_config = server.config(
        PathMode::Stand,
        Duration::from_millis(1900),
        Ending::CleanLeave,
    );
    let mut b_config = server.config(
        PathMode::Walk,
        Duration::from_millis(900),
        Ending::CleanLeave,
    );
    b_config.character_id = everfall_identity::character_for_instance(Some(4));
    let a = thread::spawn(move || run_session(address, &a_config));
    let b = thread::spawn(move || run_session(address, &b_config));
    let a_report: SessionReport = a.join().expect("A thread").expect("A session");
    let b_report: SessionReport = b.join().expect("B thread").expect("B session");
    assert!(
        a_report.entered && b_report.entered,
        "A={a_report:?} B={b_report:?}"
    );
    let a_actor = a_report.own_actor.expect("A own actor");
    let b_actor = b_report.own_actor.expect("B own actor");
    assert_ne!(a_actor, b_actor, "each player gets its own actor");
    let expected = [actor_guid(ACTOR_A), actor_guid(ACTOR_B)];
    assert!(
        expected.contains(&a_actor) && expected.contains(&b_actor),
        "assigned actors are the configured ones: A={a_actor:02x?} B={b_actor:02x?}"
    );
    assert!(
        b_report.walked_units > 2.0,
        "B walked its 0.9 s path: {b_report:?}"
    );
    assert!(a_report.walked_units < 0.05, "A stood still: {a_report:?}");
    assert_initial_angles_zero(&a_report);
    assert_initial_angles_zero(&b_report);
    assert!(
        a_report.remote_entered_actors.contains(&b_actor),
        "A saw concrete actor B={b_actor:02x?}: {a_report:?}"
    );
    assert!(
        a_report.remote_left_actors.contains(&b_actor),
        "A saw concrete actor B leave: {a_report:?}"
    );
    assert!(
        b_report.remote_entered_actors.contains(&a_actor),
        "B saw concrete actor A={a_actor:02x?}: {b_report:?}"
    );
    let lines = server.wait_for("remote-actor leave", 1);
    let log = lines.join("\n");
    assert_eq!(count_line(&lines, "registration answered"), 2, "{log}");
    assert!(
        count_line(
            &lines,
            &format!("remote-actor enter actor={}", actor_hex(b_actor))
        ) >= 1,
        "observer log has actor B entering: {log}"
    );
    assert!(
        count_line(
            &lines,
            &format!("remote-actor leave actor={}", actor_hex(b_actor))
        ) >= 1,
        "observer log has actor B leaving: {log}"
    );
    assert!(
        count_line(
            &lines,
            &format!("remote-actor enter actor={}", actor_hex(a_actor))
        ) >= 1,
        "observer log has actor A entering: {log}"
    );
    assert_eq!(count_line(&lines, "NOT PARSED"), 0, "{log}");
    assert_eq!(count_line(&lines, "malformed=1"), 0, "{log}");
}

#[test]
fn duplicate_character_replaces_silent_old_session_and_closes_it() {
    let server = WorldServer::start(&[ACTOR_A, ACTOR_B]);
    let address = server.address();
    let a_config = server.config(PathMode::Stand, Duration::from_millis(300), Ending::Silence);
    let b_config = server.config(
        PathMode::Stand,
        Duration::from_millis(300),
        Ending::CleanLeave,
    );
    let a = thread::spawn(move || run_session(address, &a_config));
    server.wait_for("input: ", 1);
    // A sent for 300 ms, then remains in its silence wait; >1500 ms without a
    // datagram makes it dead while its connection is still in worldd.
    thread::sleep(Duration::from_millis(2_100));
    let b = run_session(address, &b_config).expect("new session enters");
    assert!(b.entered, "{b:?}");
    let lines = server.wait_for("Closed: duplicate-character", 1);
    let a_report = a.join().expect("A thread").expect("A session");
    assert!(a_report.entered, "{a_report:?}");
    let log = lines.join("\n");
    assert_eq!(
        count_line(&lines, "Closed: duplicate-character"),
        1,
        "{log}"
    );
    assert_eq!(count_line(&lines, "NOT PARSED"), 0, "{log}");
}

#[test]
fn living_duplicate_is_refused_with_one_short_line() {
    let server = WorldServer::start(&[ACTOR_A, ACTOR_B]);
    let address = server.address();
    let a_config = server.config(
        PathMode::Stand,
        Duration::from_millis(1_800),
        Ending::CleanLeave,
    );
    let b_config = server.config(
        PathMode::Stand,
        Duration::from_millis(300),
        Ending::CleanLeave,
    );
    let a = thread::spawn(move || run_session(address, &a_config));
    server.wait_for("input: ", 1);
    let _ = run_session(address, &b_config);
    let lines = server.wait_for("Closed: duplicate-refused", 1);
    let a_report = a.join().expect("A thread").expect("A session");
    assert!(a_report.entered, "{a_report:?}");
    let log = lines.join("\n");
    assert_eq!(count_line(&lines, "Closed: duplicate-refused"), 1, "{log}");
    assert_eq!(count_line(&lines, "registration answered"), 1, "{log}");
    assert_eq!(
        count_line(&lines, "ACTOR CONNECTION WINDOW OPEN"),
        1,
        "{log}"
    );
    assert_eq!(count_line(&lines, "NOT PARSED"), 0, "{log}");
}

#[test]
fn silence_closes_peer_automatically_and_then_reconnects() {
    let server = WorldServer::start(&[ACTOR_A]);
    let silence = server.config(PathMode::Walk, Duration::from_millis(300), Ending::Silence);
    let first = run_session(server.address(), &silence).expect("silent session");
    assert!(first.registered && first.entered, "{first:?}");
    assert!(first.acks_sent > 0, "{first:?}");
    assert_eq!(first.resends_seen, 0, "{first:?}");
    assert!(first.walked_units > 0.8, "silent session walked: {first:?}");
    assert_eq!(first.own_actor, Some(actor_guid(ACTOR_A)));
    assert_initial_angles_zero(&first);
    let lines = server.wait_for("Closed: silent for 10 s", 1);
    assert_eq!(count_line(&lines, "Closed: silent for 10 s"), 1);
    assert_eq!(
        count_line(&lines, "close_notify"),
        0,
        "silence is not a close_notify"
    );

    let clean = server.config(
        PathMode::Walk,
        Duration::from_millis(600),
        Ending::CleanLeave,
    );
    let second = run_session(server.address(), &clean).expect("reconnect after silence");
    assert!(second.registered && second.entered, "{second:?}");
    assert!(second.walked_units > 2.0, "reconnect walked: {second:?}");
    assert_eq!(second.own_actor, Some(actor_guid(ACTOR_A)));
    assert_initial_angles_zero(&second);
    let lines = server.wait_for("close_notify", 1);
    let log = lines.join("\n");
    assert_eq!(count_line(&lines, "Closed: silent for 10 s"), 1, "{log}");
    assert_eq!(count_line(&lines, "registration answered"), 2, "{log}");
    assert_eq!(count_line(&lines, "close_notify"), 1, "{log}");
    assert_eq!(count_line(&lines, "NOT PARSED"), 0, "{log}");
    assert_eq!(count_line(&lines, "malformed=1"), 0, "{log}");
}

#[test]
fn missing_and_wrong_trust_are_rejected_and_nonloopback_refused() {
    let server = WorldServer::start(&[ACTOR_A]);
    let other = WorldServer::start(&[ACTOR_A]);
    let base = server.config(
        PathMode::Stand,
        Duration::from_millis(100),
        Ending::CleanLeave,
    );
    let mut missing = base.clone();
    missing.trusted_certificate_pem.clear();
    let error = run_session(server.address(), &missing).expect_err("missing trust");
    assert!(error.to_string().contains("trusted certificate"), "{error}");
    let mut wrong = base.clone();
    wrong.trusted_certificate_pem = other.certificate_pem.clone();
    let error = run_session(server.address(), &wrong).expect_err("wrong trust");
    assert!(
        error.to_string().contains("certificate verify failed"),
        "{error}"
    );
    let non_loopback = SocketAddr::from(([192, 0, 2, 10], 9000));
    let error = run_session(non_loopback, &base).expect_err("non-loopback");
    assert!(error.to_string().contains("loopback"), "{error}");
}

#[test]
fn entry_accepts_a_different_outfit_and_backpack_length() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "everfall-sim-client-wardrobe-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("wardrobe dir");
    let items = dir.join("items.tsv");
    fs::write(
        &items,
        "number\tid\tslots\tdurability\tweight\ttier\tmin\tmax\tclass\ttwo\tperks\n\
         4890\tTestBagItem\tConsumable\t0\t1\t5\t0\t0\t-\t0\t\n",
    )
    .expect("items table");
    fs::write(dir.join("default.txt"), "head -\nbag TestBagItem x2\n").expect("wardrobe file");
    let wardrobe = dir.to_str().expect("utf8 temp dir");
    let items_path = items.to_str().expect("utf8 items path");
    let server = WorldServer::start_with_env(
        &[ACTOR_A],
        &[
            ("EVERFALL_WARDROBE_DIR", wardrobe),
            ("EVERFALL_ITEMS_FILE", items_path),
        ],
    );
    let config = server.config(
        PathMode::Stand,
        Duration::from_millis(250),
        Ending::CleanLeave,
    );
    let report = run_session(server.address(), &config).expect("entry with changed wardrobe");
    assert!(
        report.entered,
        "client entered with changed spawn: {report:?}"
    );
    let (captured_body, captured_paperdoll, captured_backpack) = fixture_spawn_shape();
    let body_len = report.spawn_body_len.expect("spawn body length");
    let paperdoll = report.spawn_paperdoll_len.expect("paperdoll length");
    let backpack = report.spawn_backpack_len.expect("backpack length");
    assert_ne!(body_len, captured_body as u64, "spawn body length changed");
    assert_ne!(
        paperdoll, captured_paperdoll as u64,
        "paperdoll length changed"
    );
    assert_ne!(
        backpack, captured_backpack as u64,
        "backpack length changed"
    );
    let lines = server.wait_for("close_notify", 1);
    let log = lines.join("\n");
    assert!(log.contains("1 items to wear"), "items loaded: {log}");
    assert_eq!(count_line(&lines, "NOT PARSED"), 0, "{log}");
    assert_eq!(count_line(&lines, "malformed=1"), 0, "{log}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn freeze_drain_after_leave_and_return_recovers_and_prints_counts() {
    let server = WorldServer::start(&[ACTOR_A, ACTOR_B]);
    let address = server.address();
    let a_config = server.config_with_freeze(
        PathMode::Stand,
        Duration::from_millis(5000),
        Ending::CleanLeave,
        FreezeOptions {
            duration: Duration::from_millis(2500),
            delay: Duration::from_millis(1000),
        },
    );
    let mut b_config = server.config(
        PathMode::Stand,
        Duration::from_millis(600),
        Ending::CleanLeave,
    );
    b_config.character_id = everfall_identity::character_for_instance(Some(4));
    let a = thread::spawn(move || run_session(address, &a_config));
    let b = thread::spawn(move || run_with_reconnect(address, &b_config, 1));
    let a_report = a.join().expect("A thread").expect("A session");
    let b_reports = b.join().expect("B thread").expect("B sessions");
    assert_eq!(b_reports.len(), 2, "B entered and returned once");
    assert!(a_report.entered, "A session recovered: {a_report:?}");
    let b_actor = b_reports[0].own_actor.expect("B actor");
    assert_eq!(
        b_reports[1].own_actor,
        Some(b_actor),
        "B returns as the same free actor"
    );
    let freeze = a_report.freeze.as_ref().expect("A froze once");
    println!(
        "freeze counts: datagrams_waiting={} distinct_reliable_messages={} repeated_reliable_copies={} repeated_presence_copies={} state_bundles_waiting={} time_to_drain_ms={:.3}",
        freeze.datagrams_waiting,
        freeze.distinct_reliable_messages,
        freeze.repeated_reliable_copies,
        freeze.repeated_presence_copies,
        freeze.state_bundles_waiting,
        freeze.time_to_drain.as_secs_f64() * 1000.0
    );
    let events = hex_actor_events(&a_report);
    println!("freeze presence order: {events:?}");
    let lines = server.wait_for("close_notify", 3);
    assert!(freeze.datagrams_waiting > 0, "{freeze:?}");
    assert!(freeze.distinct_reliable_messages > 0, "{freeze:?}");
    assert!(freeze.state_bundles_waiting > 0, "{freeze:?}");
    assert!(
        freeze
            .presence_order
            .iter()
            .any(|event| { event.actor == b_actor && event.kind == PresenceKind::Enter }),
        "B enter seen in drain: {freeze:?}"
    );
    // A silent peer pauses new remote state bursts; the leave can arrive after
    // the freeze drain once A speaks again, but must still arrive in order and
    // before A's session ends.
    let freeze_ends_with_leave = freeze
        .presence_order
        .last()
        .map(|event| (event.kind, event.actor))
        == Some((PresenceKind::Leave, b_actor));
    assert!(
        freeze_ends_with_leave || a_report.remote_left_actors.last() == Some(&b_actor),
        "presence ends with B leave, during the drain or after wake: freeze={freeze:?} report={a_report:?}"
    );
    let creature = *b"TESTCREATURE0001";
    assert!(
        a_report
            .remote_present_actors
            .iter()
            .all(|actor| *actor == creature),
        "only the server-owned test creature remains: {a_report:?}"
    );
    assert!(
        a_report.remote_left_actors.contains(&b_actor),
        "A saw the concrete B leave: {a_report:?}"
    );
    let log = lines.join("\n");
    assert_eq!(count_line(&lines, "registration answered"), 3, "{log}");
    assert!(count_line(&lines, "close_notify") >= 3, "{log}");
    assert_eq!(count_line(&lines, "reliable stalled"), 0, "{log}");
    assert_eq!(count_line(&lines, "NOT PARSED"), 0, "{log}");
    assert_eq!(count_line(&lines, "malformed=1"), 0, "{log}");
    assert!(
        count_line(&lines, "resent:") > 0,
        "freeze produced repeated copies: {log}"
    );
}

#[test]
fn scripted_weapon_actions_enter_and_are_parsed() {
    let server = WorldServer::start(&[ACTOR_A]);
    let address = server.address();
    let mut config = server.config(
        PathMode::Stand,
        Duration::from_millis(2_000),
        Ending::CleanLeave,
    );
    config.actions = vec![
        ActionStep {
            press: true,
            hold_attack: false,
            secondary: false,
            hold: Duration::from_millis(300),
        },
        ActionStep {
            press: true,
            hold_attack: true,
            secondary: false,
            hold: Duration::from_millis(800),
        },
        ActionStep {
            press: false,
            hold_attack: false,
            secondary: true,
            hold: Duration::from_millis(600),
        },
        ActionStep {
            press: true,
            hold_attack: false,
            secondary: true,
            hold: Duration::from_millis(100),
        },
        ActionStep {
            press: false,
            hold_attack: false,
            secondary: false,
            hold: Duration::from_millis(1_600),
        },
    ];
    let report = run_session(address, &config).expect("action session");
    assert!(report.entered, "{report:?}");
    assert!(report.input_packets_sent > 0);
    let log = server.lines().join("\n");
    assert_eq!(count_line(&server.lines(), "NOT PARSED"), 0, "{log}");
    assert_eq!(
        count_line(&server.lines(), "inbound datagram NOT PARSED"),
        0,
        "{log}"
    );
}
