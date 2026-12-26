//! Standalone worldd must never enable the local control channel by accident.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn standalone_worldd_ignores_control_lines_on_stdin() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_everfall-worldd"))
        .arg("0")
        .env_remove("EVERFALL_WORLD_CONTROL")
        .env_remove("EVERFALL_NET_PORT")
        .env_remove("EVERFALL_PEER_ACTORS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn worldd");
    let stdout = child.stdout.take().expect("stdout pipe");
    let (ready, listening) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut sent = false;
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else {
                break;
            };
            if !sent && line.contains("listening on") {
                sent = true;
                let _ = ready.send(());
            }
        }
    });
    let ready = listening.recv_timeout(Duration::from_secs(5)).is_ok();
    if !ready {
        let _ = child.kill();
        let _ = child.wait();
    }
    assert!(ready, "standalone worldd did not reach its listening line");

    let mut stdin = child.stdin.take().expect("stdin pipe");
    stdin
        .write_all(b"session q 27001\nclose c 1 1\nshutdown\n")
        .expect("write control lines");
    stdin.flush().expect("flush");
    std::thread::sleep(Duration::from_millis(250));
    let still_running = child.try_wait().expect("poll worldd").is_none();
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    let _ = reader.join();
    assert!(
        still_running,
        "standalone worldd must ignore control lines and keep running"
    );
}
