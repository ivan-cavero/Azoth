//! Worldd closes a peer that stops sending after the net layer's 10 s silence limit.

use std::io::{BufRead, BufReader};
use std::net::UdpSocket;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn a_silent_udp_peer_is_closed_by_worldd_after_ten_seconds() {
    let probe = UdpSocket::bind("127.0.0.1:0").expect("free port probe");
    let port = probe.local_addr().expect("probe addr").port();
    drop(probe);
    let mut child = Command::new(env!("CARGO_BIN_EXE_everfall-worldd"))
        .arg(port.to_string())
        .env_remove("EVERFALL_WORLD_CONTROL")
        .env_remove("EVERFALL_NET_PORT")
        .env_remove("EVERFALL_PEER_ACTORS")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn worldd");
    let stdout = child.stdout.take().expect("stdout pipe");
    let (line_tx, line_rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else {
                break;
            };
            if line_tx.send(line).is_err() {
                break;
            }
        }
    });

    let deadline = Instant::now() + Duration::from_secs(10);
    let listening = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match line_rx.recv_timeout(remaining) {
            Ok(line) if line.contains("listening on") => break true,
            Ok(_) => {}
            Err(_) => break false,
        }
    };
    assert!(listening, "worldd did not reach its listening line");
    let peer = UdpSocket::bind("127.0.0.1:0").expect("peer socket");
    let sent = Instant::now();
    peer.send_to(&[0_u8; 1], ("127.0.0.1", port))
        .expect("send one datagram");
    let closed = loop {
        match line_rx.recv_timeout(Duration::from_secs(13)) {
            Ok(line) if line.contains("Closed: silent for 10 s") => {
                break Some(sent.elapsed());
            }
            Ok(_) => {}
            Err(_) => break None,
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    let _ = reader.join();
    let elapsed = closed.expect("worldd did not close a silent peer");
    assert!(
        elapsed >= Duration::from_secs(9) && elapsed <= Duration::from_secs(13),
        "silence close timing: {elapsed:?}"
    );
}
