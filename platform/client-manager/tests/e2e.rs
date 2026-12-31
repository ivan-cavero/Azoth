//! Drives the real program: the window through Rune's headless scripts, the commands as an agent would.
//! Nothing here touches the user's screen, keyboard or running clients.
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

/// The least size the window can have: what fits here fits everywhere.
const SMALLEST: &str = "1120x720";

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("efm-e2e-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("scratch folder");
        Self(path)
    }
    fn efm(&self, agent: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_efm"))
            .args(args)
            .env("EFM_SESSIONS", &self.0)
            .env("EFM_AGENT", agent)
            .output()
            .expect("efm runs")
    }
    /// What the window shows in this scene after these events.
    fn screen(&self, scene: &str, events: &[Value]) -> Screen {
        let script = self.0.join("script.json");
        let tree = self.0.join("tree.json");
        let ends = events.iter().filter_map(|event| event["t"].as_f64());
        let at = (ends.fold(0., f64::max) + 0.4).to_string();
        fs::write(&script, json!({ "events": events }).to_string()).expect("write the script");
        let (script, tree_path) = (
            script.to_str().expect("UTF-8 temp path"),
            tree.to_str().expect("UTF-8 temp path"),
        );
        let output = self.efm(
            "test",
            &[
                "--scene", scene, "--size", SMALLEST, "--script", script, "--at", &at, "--tree",
                tree_path,
            ],
        );
        assert!(output.status.success(), "{output:?}");
        // Rune says so when what comes or goes makes its neighbours change places.
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(
            !said.contains("unkeyed sibling"),
            "{scene} {events:?}: {said}"
        );
        let tree = fs::read_to_string(tree).expect("the window wrote its tree");
        Screen(serde_json::from_str(&tree).expect("the tree is JSON"))
    }
    /// What the demo window shows after pressing these buttons in order.
    fn window(&self, taps: &[&str]) -> Screen {
        self.screen("demo", &presses(taps))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Everything on screen, as the window describes it.
struct Screen(Value);
impl Screen {
    fn elements(&self) -> impl Iterator<Item = &Value> {
        self.0["elements"].as_array().into_iter().flatten()
    }
    fn element(&self, key: &str) -> &Value {
        assert!(self.has(key), "{key} is not on screen");
        let mut found = self.elements().filter(|element| element["key"] == key);
        found.next().expect("it is on screen")
    }
    fn has(&self, key: &str) -> bool {
        self.elements().any(|element| element["key"] == key)
    }
    fn says(&self, text: &str) -> bool {
        let said = |element: &Value| element["text"].as_str().is_some_and(|t| t.contains(text));
        self.elements().any(said)
    }
    fn is_disabled(&self, key: &str) -> bool {
        self.element(key)["disabled"] == true
    }
    /// Whether a switch or choice is on, as the accessibility tree says.
    fn is_checked(&self, key: &str) -> bool {
        fn find(node: &Value, key: &str) -> Option<bool> {
            if node["key"] == key {
                let on = |states: &Vec<Value>| states.iter().any(|state| state == "checked");
                return Some(node["states"].as_array().is_some_and(on));
            }
            node["children"]
                .as_array()?
                .iter()
                .find_map(|child| find(child, key))
        }
        find(&self.0["accessibility"], key).unwrap_or(false)
    }
    /// The page that is open, as its tab tells a screen reader.
    fn page(&self) -> &str {
        fn open(node: &Value) -> Option<&str> {
            let is_selected = |states: &Vec<Value>| states.iter().any(|state| state == "selected");
            if node["role"] == "tab" && node["states"].as_array().is_some_and(is_selected) {
                return node["name"].as_str();
            }
            node["children"].as_array()?.iter().find_map(open)
        }
        open(&self.0["accessibility"]).unwrap_or("none")
    }
}

/// When the event with this place in a script happens.
fn at(place: usize) -> f64 {
    f64::from(u8::try_from(place).expect("a short script")).mul_add(0.2, 0.1)
}
fn presses(keys: &[&str]) -> Vec<Value> {
    let press = |(place, key)| json!({"t": at(place), "type": "tap", "key": key});
    keys.iter().enumerate().map(press).collect()
}

fn out(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}
fn error(output: &Output) -> String {
    assert!(!output.status.success(), "should have failed: {output:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn every_button_reaches_its_action() {
    let scratch = Scratch::new("buttons");
    for (scene, keys, action) in [
        ("demo", &["take-A"][..], "TakeOver(Slot('A'))"),
        ("demo", &["release-B"], "Release(Slot('B'))"),
        ("demo", &["restart-C"], "Restart(Slot('C'))"),
        ("demo", &["start-D"], "Start(Slot('D'), Ai)"),
        ("demo", &["mine-D"], "Start(Slot('D'), Manual)"),
        ("demo", &["open-A", "shot-A"], "Capture(Slot('A'))"),
        ("demo", &["open-B", "close-B"], "Close(Slot('B'))"),
        (
            "demo",
            &["open-A", "show-D", "start-D"],
            "Start(Slot('D'), Ai)",
        ),
        ("demo", &["page-server", "verify"], "Verify"),
        ("idle", &["page-server", "trust"], "Trust"),
        (
            "idle",
            &["page-server", "start-caddy"],
            "Services(Start, [Caddy])",
        ),
        (
            "quiet",
            &["page-server", "stop-world"],
            "Services(Stop, [World])",
        ),
        (
            "quiet",
            &["page-server", "restart-world"],
            "Services(Restart, [World])",
        ),
        (
            "quiet",
            &["page-server", "restart-all"],
            "Services(Restart, [Gateway, World, Caddy])",
        ),
    ] {
        let screen = scratch.screen(scene, &presses(keys));
        let done = format!("Demo: {action}");
        assert!(screen.says(&done), "{keys:?} did not do {action}");
    }
}

#[test]
fn a_button_that_waits_says_why_and_does_nothing() {
    let scratch = Scratch::new("waiting");
    for (scene, page, key, why) in [
        (
            "demo",
            "page-server",
            "restart-all",
            "Client A, Client B and Client C are using",
        ),
        (
            "demo",
            "page-server",
            "stop-world",
            "Client A, Client B and Client C are using",
        ),
        ("demo", "open-A", "close-A", "watch.py"),
        ("demo", "open-B", "restart-B", "Release it first"),
        (
            "idle",
            "page-server",
            "start-gateway",
            "node.exe (PID 4120)",
        ),
        ("idle", "page-server", "restart-world", "Not running"),
        ("quiet", "page-server", "start-all", "Already running"),
        ("loading", "page-server", "start-all", "still being checked"),
    ] {
        let screen = scratch.screen(scene, &presses(&[page, key]));
        assert!(screen.is_disabled(key), "{key} in {scene}");
        let reason = screen.element(key)["description"]
            .as_str()
            .unwrap_or_default();
        assert!(reason.contains(why), "{key} in {scene}: {reason}");
        assert!(!screen.says("Demo: "), "{key} in {scene} did something");
    }
}

#[test]
fn closing_a_client_an_agent_works_with_asks_first() {
    let scratch = Scratch::new("question");
    let asked = scratch.screen("asking", &[]);
    assert!(asked.has("question") && asked.says("scout is working with it"));
    assert_eq!(
        asked.element("answer-no")["focused"],
        true,
        "Return keeps it open"
    );
    assert!(!asked.says("Demo: "));

    let escape = json!({"t": 0.1, "type": "key", "name": "Escape"});
    for no in [presses(&["answer-no"]), vec![escape]] {
        let kept = scratch.screen("asking", &no);
        assert!(!kept.has("question") && !kept.says("Demo: "));
    }
    let closed = scratch.screen("asking", &presses(&["answer-yes"]));
    assert!(!closed.has("question") && closed.says("Demo: Close(Slot('A'))"));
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
    assert!([client, game, server].iter().all(|text| all.says(text)));
    assert!(all.says("probe watch.py"), "the card names the probe");
    assert!(!all.says("world tick summary"), "a detail");
    let actions = scratch.window(&["activity-actions"]);
    assert!(actions.says(client) && !actions.says(game) && !actions.says(server));

    let one = scratch.window(&["open-A", "tab-game"]);
    assert!(one.says(game) && !one.says(server));
    let one = scratch.window(&["open-A", "tab-server"]);
    assert!(one.says(server) && !one.says(game) && !one.says("Closed: "));

    let world = scratch.window(&["page-server"]);
    assert!(world.says(server) && !world.says(game));
    // Its client is gone, so only the port says whose line it is.
    assert!(world.says("Port 27030: Closed: silent"));
    assert!(
        scratch
            .window(&["page-server", "log-all"])
            .says("world tick summary")
    );
    assert!(
        scratch
            .window(&["page-server", "log-gateway"])
            .says("GET /ping 200")
    );
    assert!(
        scratch
            .window(&["page-server", "log-caddy"])
            .says("worlds.json 502")
    );
}

#[test]
fn the_preview_shows_every_running_client() {
    let scratch = Scratch::new("preview");
    let screen = scratch.window(&["page-preview"]);
    assert_eq!(screen.page(), "Preview");
    assert!(screen.says("3 clients are running"));
    for slot in ["A", "B", "C"] {
        assert!(screen.has(&format!("preview-{slot}")), "{slot}");
    }
    // Stopped clients belong to the Clients page, not the live preview.
    assert!(!screen.has("preview-D"));
    assert!(screen.says("Walking") && screen.says("Lost the server"));
    assert!(screen.says("Moves rejected") && screen.says("Not connected to the server"));
    assert!(screen.says("scout: Walk forward for 1.5 s"));
    assert!(screen.says("You have it. Agents wait until you release it"));

    let opened = scratch.window(&["page-preview", "open-A"]);
    assert!(opened.has("shot-A") && opened.page() == "Clients");
}

#[test]
fn the_map_layers_can_be_switched_off() {
    let scratch = Scratch::new("layers");
    let on = scratch.window(&["page-map"]);
    assert!(on.is_checked("map-paths") && on.is_checked("map-views"));
    let off = scratch.window(&["page-map", "map-paths", "map-views"]);
    assert!(!off.is_checked("map-paths") && !off.is_checked("map-views"));
    // The map, its players and the way to switch the layers back stay where they are.
    assert!(off.has("player-27000") && off.has("list-27001"));
}

#[test]
fn a_player_on_the_map_leads_to_its_client() {
    let scratch = Scratch::new("map");
    let everybody = scratch.window(&["page-map"]);
    // The one without a position is in the list, and nowhere on the map.
    assert!(everybody.has("list-27021") && !everybody.has("player-27021"));
    assert!(everybody.says("No position yet") && everybody.says("Last heard 12 s ago"));
    assert!(!everybody.has("player-details"));

    for row in ["player-27001", "list-27001"] {
        let chosen = scratch.window(&["page-map", row]);
        assert!(
            chosen.has("player-details") && chosen.says("Server has it"),
            "{row}"
        );
    }
    let client = scratch.window(&["page-map", "player-27001", "map-client"]);
    assert!(client.says("Client B") && client.has("close-B"));
    let back = scratch.window(&["open-B", "map-B"]);
    assert!(back.page() == "Map" && back.has("player-details"));
}

#[test]
fn a_moved_map_stays_until_everybody_is_asked_for() {
    let scratch = Scratch::new("chart");
    let place = |screen: &Screen| screen.element("player-27000")["rect"][0].as_f64();
    let still = scratch.window(&["page-map"]);
    assert!(!still.has("map-all"));

    let open = json!({"t": 0.1, "type": "tap", "key": "page-map"});
    let drag = json!({"t": 0.4, "type": "drag", "key": "chart", "dx": 80, "dy": 0});
    let dragged = scratch.screen("demo", &[open.clone(), drag]);
    let (before, after) = (place(&still), place(&dragged));
    let moved = after.zip(before).map(|(after, before)| after - before);
    assert!(moved.is_some_and(|by| (by - 80.).abs() < 1.), "{moved:?}");
    assert!(dragged.has("map-all") && !dragged.has("player-details"));

    let everybody = scratch.window(&["page-map", "map-closer", "map-closer", "map-all"]);
    assert_eq!(place(&everybody), before);
    assert!(!everybody.has("map-all"));
    let arrow = json!({"t": 0.5, "type": "key", "name": "Right"});
    let focus = json!({"t": 0.3, "focus_key": "chart"});
    let by_key = scratch.screen("demo", &[open, focus, arrow]);
    assert!(place(&by_key) < before && by_key.has("map-all"));
}

#[test]
fn the_keyboard_reaches_every_page() {
    let scratch = Scratch::new("keys");
    let page = |t: f64, digit: &str| json!({"t": t, "type": "key", "name": digit, "cmd": true});
    for (digit, name) in [
        ("1", "Clients"),
        ("2", "Preview"),
        ("3", "Map"),
        ("4", "Server"),
        ("5", "Sessions"),
        ("6", "Arsenal"),
    ] {
        let screen = scratch.screen("demo", &[page(0.1, digit)]);
        assert_eq!(screen.page(), name);
    }
    let details = scratch.window(&["open-A"]);
    assert!(details.has("shot-A") && details.page() == "Clients");
    let mut events = presses(&["open-A"]);
    events.push(json!({"t": 0.4, "type": "key", "name": "Escape"}));
    let back = scratch.screen("demo", &events);
    assert!(back.has("open-A") && !back.has("shot-A"));
    // A question is answered before anything else.
    let asked = scratch.screen("asking", &[page(0.1, "2")]);
    assert!(asked.has("question") && asked.has("shot-A"));
}

#[test]
fn a_session_shows_its_pictures() {
    let scratch = Scratch::new("sessions");
    let screen = scratch.window(&["page-sessions", "run-1"]);
    assert!(screen.says("4 pictures") && screen.says("In the world, 52.7 s after launch"));
    assert!(screen.says("This picture cannot be read"));
    let opened = scratch.window(&["page-sessions", "run-1", "open-run"]);
    assert!(opened.says("Demo: Open("));
}

/// Rune reports what does not fit where it is.
#[test]
fn every_page_fits_the_smallest_window() {
    let scratch = Scratch::new("fit");
    let pages = ["page-clients", "page-map", "page-server", "page-sessions"];
    let scenes = ["demo", "idle", "quiet", "loading"].into_iter();
    let mut visits: Vec<_> = scenes
        .flat_map(|scene| pages.map(|page| (scene, vec![page])))
        .collect();
    visits.extend([
        ("asking", vec![]),
        ("demo", vec!["page-map", "player-27001"]),
        ("demo", vec!["page-sessions", "run-1"]),
        ("demo", vec!["open-A", "tab-captures"]),
        ("demo", vec!["open-A", "show-B"]),
        ("demo", vec!["open-A", "show-C"]),
        ("demo", vec!["open-A", "show-D"]),
        ("demo", vec!["page-preview"]),
        ("demo", vec!["page-arsenal"]),
        ("demo", vec!["page-arsenal", "arsenal-run-1"]),
        ("demo", vec!["page-map", "map-paths", "map-views"]),
        ("idle", vec!["page-preview"]),
        ("quiet", vec!["page-preview"]),
    ]);
    for (scene, keys) in visits {
        let screen = scratch.screen(scene, &presses(&keys));
        assert_eq!(screen.0["warnings"], json!([]), "{scene} {keys:?}");
    }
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

/// Stands for a running probe: this test's own process.
fn own_creation_time() -> u64 {
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let (mut created, mut exit, mut kernel, mut user) = Default::default();
    // SAFETY: returns the pseudo handle of this process, which is always valid.
    let me = unsafe { GetCurrentProcess() };
    // SAFETY: that handle, and distinct local outputs.
    unsafe {
        GetProcessTimes(
            me,
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
        .expect("own process times");
    }
    u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime)
}

#[test]
fn an_attached_probe_keeps_the_client_after_the_lease_time() {
    let scratch = Scratch::new("probe");
    let lease = json!({
        "agent": "ana", "doing": "Probe watch.py", "since_ms": 0, "until_ms": 0,
        "probe": {"pid": std::process::id(), "created": own_creation_time(), "label": "watch.py"},
    });
    fs::write(scratch.0.join("lease-a.json"), lease.to_string()).expect("write the lease");

    let refused = error(&scratch.efm("ben", &["lock", "A", "300"]));
    assert!(
        refused.contains("busy: ") && refused.contains("watch.py"),
        "{refused}"
    );
    assert!(error(&scratch.efm("ben", &["key", "A", "w", "100"])).contains("busy: "));
    assert!(out(&scratch.efm("ben", &["status", "A"])).contains("watch.py"));
    assert!(error(&scratch.efm("ana", &["unlock", "A"])).contains("probe_running: "));
    // The owner keeps working with the client, and the probe stays recorded.
    assert!(out(&scratch.efm("ana", &["lock", "A", "300"])).contains("watch.py"));
    assert!(error(&scratch.efm("ana", &["unlock", "A"])).contains("probe_running: "));
}

#[test]
fn a_probe_needs_a_running_client() {
    let scratch = Scratch::new("no-client");
    // Refused for the missing client, or earlier for Easy Anti-Cheat; either way nothing runs.
    let marker = scratch.0.join("ran");
    let command = format!("type nul > {}", marker.display());
    error(&scratch.efm("ana", &["probe", "A", "--", "cmd.exe", "/c", &command]));
    assert!(!marker.exists());
}

#[test]
fn a_person_keeps_agents_out_until_released() {
    let scratch = Scratch::new("person");
    fs::write(scratch.0.join("control-a"), "human").expect("write control state");
    assert!(error(&scratch.efm("ana", &["key", "A", "w", "100"])).contains("human_control: "));
    assert!(error(&scratch.efm("ana", &["enter", "A"])).contains("human_control: "));
    assert!(scratch.efm("person", &["release", "A"]).status.success());
    assert!(scratch.efm("ana", &["lock", "A", "300"]).status.success());
}
