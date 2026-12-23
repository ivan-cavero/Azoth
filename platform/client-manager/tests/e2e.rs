//! Drives the real program: the window through Rune's headless scripts, the commands as an agent would.
//! Nothing here touches the user's screen, keyboard or running clients.
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("efm-e2e-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn efm(&self, agent: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_efm"))
            .args(args)
            .env("EFM_SESSIONS", &self.0)
            .env("EFM_AGENT", agent)
            .output()
            .unwrap()
    }
    /// Opens the demo window, taps these buttons in order and returns what is on screen.
    fn window(&self, taps: &[&str]) -> String {
        let events: Vec<_> = taps
            .iter()
            .enumerate()
            .map(|(i, key)| serde_json::json!({"t": 0.1 + 0.2 * i as f64, "type": "tap", "key": key}))
            .collect();
        let script = self.0.join("script.json");
        let tree = self.0.join("tree.json");
        fs::write(&script, serde_json::json!({ "events": events }).to_string()).unwrap();
        let at = (0.3 + 0.2 * taps.len() as f64).to_string();
        let (script, tree_arg) = (script.to_str().unwrap(), tree.to_str().unwrap());
        let output = self.efm(
            "test",
            &[
                "--scene", "demo", "--size", "1360x860", "--script", script, "--at", &at, "--tree",
                tree_arg,
            ],
        );
        assert!(output.status.success(), "{output:?}");
        fs::read_to_string(tree).unwrap()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn out(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}
fn error(output: &Output) -> String {
    assert!(!output.status.success(), "should have failed: {output:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn every_client_button_reaches_its_action() {
    let scratch = Scratch::new("buttons");
    for (key, action) in [
        ("take-A", "TakeOver"),
        ("shot-A", "Capture"),
        ("close-A", "Close"),
        ("start-D", "Start"),
        ("mine-D", "Manual"),
        ("restart-C", "Restart"),
        ("verify", "Verify"),
    ] {
        let screen = scratch.window(&[key]);
        assert!(
            screen.contains("Demo: ") && screen.contains(action),
            "{key} did not do {action}"
        );
    }
}

#[test]
fn logs_can_be_read_together_and_apart() {
    let scratch = Scratch::new("logs");
    let (client, game, server) = (
        "Launched, PID 1000",
        "spawn point found",
        "Started walking at",
    );
    let all = scratch.window(&[]);
    assert!([client, game, server].iter().all(|text| all.contains(text)));
    let actions = scratch.window(&["tab-actions"]);
    assert!(actions.contains(client) && !actions.contains(game) && !actions.contains(server));
    let one = scratch.window(&["log-A", "tab-game"]);
    assert!(one.contains(game) && !one.contains(server));
    let world = scratch.window(&["log-server"]);
    assert!(world.contains(server) && !world.contains(game));
}

#[test]
fn sessions_dialog_opens_and_closes() {
    let scratch = Scratch::new("sessions");
    assert!(!scratch.window(&[]).contains("sessions-dialog"));
    assert!(scratch.window(&["sessions"]).contains("sessions-dialog"));
    assert!(
        !scratch
            .window(&["sessions", "close-sessions"])
            .contains("sessions-dialog")
    );
}

#[test]
fn a_client_belongs_to_one_agent_at_a_time() {
    let scratch = Scratch::new("lock");
    assert!(out(&scratch.efm("ana", &["lock", "A", "300"])).contains("ana"));
    assert!(error(&scratch.efm("ben", &["lock", "A", "300"])).contains("busy: "));
    assert!(error(&scratch.efm("ben", &["key", "A", "w", "100"])).contains("busy: "));
    assert!(out(&scratch.efm("ben", &["lock", "B", "300"])).contains("ben"));
    assert!(scratch.efm("ana", &["unlock", "A"]).status.success());
    assert!(out(&scratch.efm("ben", &["lock", "A", "300"])).contains("ben"));
}

#[test]
fn a_person_keeps_agents_out_until_released() {
    let scratch = Scratch::new("person");
    fs::write(scratch.0.join("control-a"), "human").unwrap();
    assert!(error(&scratch.efm("ana", &["key", "A", "w", "100"])).contains("human_control: "));
    assert!(error(&scratch.efm("ana", &["enter", "A"])).contains("human_control: "));
    assert!(scratch.efm("person", &["release", "A"]).status.success());
    assert!(scratch.efm("ana", &["lock", "A", "300"]).status.success());
}
