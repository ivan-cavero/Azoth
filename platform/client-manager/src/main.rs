//! `efm`: runs up to four private New World clients for agents and people.
mod app;
mod arsenal;
mod bar;
mod capture;
mod character;
mod chart;
mod cli;
mod client;
mod compare;
mod control;
mod demo;
mod font;
mod guide;
mod history;
mod identity;
mod image;
mod input;
mod install;
mod metrics;
mod pair;
mod ports;
mod probe;
mod profile;
mod progress;
mod raw;
mod scenario;
mod scene;
mod segments;
mod server;
mod services;
mod snapshot;
mod trust;
mod turn;
mod view;
mod vision;
mod world_control;
use cli::{as_agent, as_agent_pair, parse_f32, parse_meet_args, parse_move_options};
use client::{SLOTS, Slot};
use control::Owner;
use metrics::Query;
use rune::AppSpec;
use std::{thread, time::Duration};

fn restart(slot: Slot) -> client::Result<String> {
    as_agent(slot, "Relaunch and enter the world", 600, || {
        client::restart(slot)?;
        input::enter_world(slot).map(|entered| entered.message)
    })
}

const USAGE: &str = "Usage: efm COMMAND
  status [CLIENT] | events [COUNT] | logs CLIENT [COUNT] | server [COUNT] | metrics | doctor | controllers [SECONDS]
  start CLIENT... | enter CLIENT | ensure CLIENT... | scenarios | run NAME [--out DIR] | close CLIENT | capture CLIENT | fit CLIENT | focus CLIENT | changes CLIENT
  key CLIENT NAME|0xSCAN MS | text CLIENT STRING | button CLIENT left|right|middle MS
  look CLIENT DX DY | wheel CLIENT STEPS
  click|rclick|move CLIENT X Y     pixels of the `capture` picture
  places                            named test places from platform/client-manager/places.json
  routes                            named routes from places.json
  scenarios                        list declarative scenarios
  run NAME [--out DIR] [--both-ways] run a scenario, writing result.json and optional recording/verdict
  go CLIENT X Y [--route NAME] [--tol M] [--timeout SECONDS]   closed-loop walk, optionally by a named route
  face CLIENT OTHER|X Y            turn towards a client or a coordinate
  meet A B --at PLACE [--distance M] [--tol M] [--timeout SECONDS]   bring both to a place, facing each other
  place CLIENT X Y                 put a player's server actor at a point (local world control)
  creature reset                   put the server-owned test creature back at its origin
  creature damage N                lower the server-owned test creature's health by N
  creature pose STATE SEQUENCE     put the full-body pose of the server-owned test creature at a state and sequence
  restart CLIENT                   closes it, launches it again and enters the world
  segments CLIENT PLAN [OUT] [CORPUS]   drive a labelled input plan and write segments.json
  snapshot CLIENT                  snapshot Game.log, world log slice and gateway traffic
  services status                  gateway, world server and Caddy, host names and certificate
  services start|stop|restart [gateway|world|caddy...]   all without a name; stop and restart are
                                   refused while a client runs
  services start ACTOR [OBJECTIVE...]   the world server plays with this actor
  services logs gateway|world|caddy [COUNT]
  services trust                   make Windows trust the certificate Caddy uses now
  players                          who is connected to the world server, with identity, place and movement
  install check|patch              check the private game copy, or write its one change on disk
  shrink FILE [OUT] [MAXPX] | diff BEFORE AFTER   offline picture tools
  compare OUT.png [--crop X,Y,W,H] [--left TITLE] [--right TITLE] ROW...
                                   one labelled side-by-side sheet per ROW (LABEL|LEFT|RIGHT or
                                   LABEL|LEFT|RIGHT|X,Y,W,H|X,Y,W,H); splits into OUT-2.png etc.
  compare-now OUT.png LABEL        captures clients A and B at the same moment and writes
                                   a one-row sheet; no client reservation, like capture
  verdict DIR [--actor A|B]        offline: decide the other body and check animations, place and height
  show DIR FROM_MS TO_MS           offline: changes in the recorded window, at most 20 rows
  probe CLIENT -- PROGRAM ARGS...  runs a measuring program with EVERFALL_CLIENT_PID set; the client
                                   stays reserved until it ends, and `efm` returns its exit code
  lock CLIENT SECONDS | unlock CLIENT   (commands reserve the client for 2 minutes by themselves)
  takeover CLIENT [SECONDS] | release CLIENT | home   (for people, not for agents)
Set EFM_AGENT to the name other agents and people should see.
Errors start with `busy:` (another agent has it) or `human_control:` (a person has it) or
`needs_you:` (`enter` met something unexpected: look at its picture, answer it, run `enter` again) or
`disconnected:` (run `restart`), `login_timeout:` (start waited for the client's turn),
`gateway_down:` (the gateway is not on port 8080; run `services start`) or
`probe_running:` (a probe is attached: no unlock, close or restart until it ends).";

fn status(slot: Slot) -> client::Result<serde_json::Value> {
    let mut status = match client::pid(slot) {
        Ok(pid) => {
            let progress = progress::read(slot)?;
            let in_world = progress.stage == progress::Stage::InWorld;
            let mut status = serde_json::json!({
                "client": slot, "running": true, "pid": pid, "holder": control::holder(slot),
                "progress": progress,
            });
            if in_world {
                status["character"] = serde_json::json!(server::character_of(slot));
            }
            status
        }
        Err(_) => serde_json::json!({"client": slot, "running": false}),
    };
    // A probe can outlive its game, and it keeps the client reserved.
    if let Some(probe) = control::probe(slot) {
        status["probe"] = serde_json::json!(probe);
    }
    Ok(status)
}

fn shrink(
    source: &str,
    out: Option<&std::path::Path>,
    max_px: u32,
) -> client::Result<serde_json::Value> {
    let result = image::shrink(std::path::Path::new(source), out, max_px)?;
    Ok(serde_json::json!({
        "result": result.path.display().to_string(),
        "shrunk": result.shrunk,
        "width": result.width,
        "height": result.height,
    }))
}

fn run_segments(
    slot: Slot,
    plan: &str,
    out: Option<&str>,
    corpus: Option<&str>,
) -> client::Result<()> {
    let segments = segments::plan(plan).ok_or_else(|| {
        format!(
            "Unknown plan {plan}; expected one of {}",
            segments::names().join(", ")
        )
    })?;
    let seconds = segments::total_seconds(segments) + 30;
    let (path, count) = as_agent(slot, "Record input segments", seconds, || {
        segments::run(slot, plan, out, corpus)
    })?;
    println!(
        "{}",
        serde_json::json!({
            "result": path.display().to_string(),
            "plan": plan,
            "segments": count,
        })
    );
    Ok(())
}

fn parse_compare_args(rest: &[&str]) -> client::Result<(compare::Options, Vec<compare::Row>)> {
    let mut options = compare::Options::default();
    let mut rows = Vec::new();
    let mut words = rest.iter();
    while let Some(&word) = words.next() {
        match word {
            "--crop" => {
                let value = words.next().ok_or("--crop needs X,Y,W,H")?;
                options.crop = Some(compare::Crop::parse(value)?);
            }
            "--left" => {
                (*words.next().ok_or("--left needs a TITLE")?).clone_into(&mut options.left_title);
            }
            "--right" => {
                (*words.next().ok_or("--right needs a TITLE")?)
                    .clone_into(&mut options.right_title);
            }
            _ if word.starts_with("--") => return Err(format!("Unknown option {word}").into()),
            _ => rows.push(compare::Row::parse(word)?),
        }
    }
    if rows.is_empty() {
        return Err("At least one ROW is required".into());
    }
    Ok((options, rows))
}

fn change_services(verb: &str, words: &[&str]) -> client::Result<Vec<services::Changed>> {
    use services::{ALL, Change};
    let change = match verb {
        "start" => Change::Start,
        "stop" => Change::Stop,
        "restart" => Change::Restart,
        _ => return Err(USAGE.into()),
    };
    match services::named(words) {
        Some(chosen) if chosen.is_empty() => services::change(change, &ALL, &[]),
        Some(chosen) => services::change(change, &chosen, &[]),
        // Not names of services: what the world server plays with.
        None if change == Change::Start => services::change(change, &ALL, words),
        None => Err(format!("Expected gateway, world or caddy, got {}", words.join(" ")).into()),
    }
}

fn service_lines(name: &str, count: usize) -> client::Result<Vec<serde_json::Value>> {
    let lines: serde_json::Result<Vec<_>> = match services::named(&[name]).as_deref() {
        Some([services::Service::World]) => {
            let lines = server_lines(count)?;
            lines.iter().map(serde_json::to_value).collect()
        }
        Some([service]) => {
            let lines = services::log_lines(*service, count)?;
            lines.iter().map(serde_json::to_value).collect()
        }
        _ => return Err(format!("Expected gateway, world or caddy, got {name}").into()),
    };
    Ok(lines?)
}

fn server_lines(count: usize) -> client::Result<Vec<server::Line>> {
    let mut world = server::Follower::default();
    world.read()?;
    let skip = world.lines.len().saturating_sub(count);
    Ok(world.lines.into_iter().skip(skip).collect())
}

#[expect(
    clippy::too_many_lines,
    reason = "one match arm per command; splitting hides the CLI table"
)]
fn cli(args: &[String]) -> client::Result<()> {
    use serde_json::{json, to_value};
    let print = |value: serde_json::Value| println!("{value}");
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["status"] => {
            for slot in SLOTS {
                print(status(slot)?);
            }
        }
        ["events"] => control::recent(20)?
            .iter()
            .try_for_each(|e| to_value(e).map(print))?,
        ["events", count] => control::recent(count.parse()?)?
            .iter()
            .try_for_each(|e| to_value(e).map(print))?,
        ["server"] => server_lines(40)?
            .iter()
            .try_for_each(|l| to_value(l).map(print))?,
        ["server", count] => server_lines(count.parse()?)?
            .iter()
            .try_for_each(|l| to_value(l).map(print))?,
        ["metrics"] => {
            let mut query = Query::open()?;
            query.sample()?;
            thread::sleep(Duration::from_secs(1));
            print(to_value(query.sample()?)?);
        }
        ["doctor"] => print(json!({"result": client::doctor()?})),
        ["services", "status"] => services::status()?.into_iter().for_each(print),
        ["services", "trust"] => print(to_value(trust::apply()?)?),
        ["services", "logs", name] => service_lines(name, 40)?.into_iter().for_each(print),
        ["services", "logs", name, count] => {
            service_lines(name, count.parse()?)?
                .into_iter()
                .for_each(print);
        }
        ["services", verb, ref words @ ..] => change_services(verb, words)?
            .iter()
            .try_for_each(|done| to_value(done).map(print))?,
        ["players"] => {
            let mut world = server::Follower::whole();
            world.read()?;
            let players = world.world().players;
            players.iter().try_for_each(|p| to_value(p).map(print))?;
        }
        ["install", "check"] => {
            let findings = install::check()?;
            findings.iter().try_for_each(|f| to_value(f).map(print))?;
            if findings.iter().any(|f| !f.ok) {
                return Err("The private game copy or this computer is not ready".into());
            }
        }
        ["install", "patch"] => print(json!({"result": install::patch()?})),
        ["controllers"] => input::controllers(0)?,
        ["controllers", seconds] => input::controllers(seconds.parse()?)?,
        ["home"] => client::home()?,
        ["diff", before, after] => {
            print(to_value(image::diff(
                std::path::Path::new(before),
                std::path::Path::new(after),
            )?)?);
        }
        ["shrink", source] => print(shrink(source, None, image::DEFAULT_MAX_PX)?),
        ["shrink", source, out] => print(shrink(
            source,
            Some(std::path::Path::new(out)),
            image::DEFAULT_MAX_PX,
        )?),
        ["shrink", source, out, max] => {
            let max: u32 = max.parse()?;
            if max == 0 {
                return Err("MAXPX must be at least 1".into());
            }
            print(shrink(source, Some(std::path::Path::new(out)), max)?);
        }
        ["snapshot", slot] => {
            let slot: Slot = slot.parse()?;
            let snap = snapshot::snapshot(slot)?;
            let mut value = json!({
                "result": snap.path.display().to_string(),
                "world_log_lines": snap.world_lines,
            });
            if let Some(note) = snap.note {
                value["note"] = json!(note);
            }
            print(value);
        }
        ["places"] => {
            guide::places_json()?.into_iter().for_each(print);
        }
        ["routes"] => {
            guide::routes_json()?.into_iter().for_each(print);
        }
        ["ensure", ref slots @ ..] if !slots.is_empty() => {
            let mut parsed = Vec::with_capacity(slots.len());
            for slot in slots {
                parsed.push(slot.parse::<Slot>()?);
            }
            for value in guide::ensure_many(&parsed)? {
                print(value);
            }
        }
        ["scenarios"] => {
            for name in scenario::names()? {
                print(json!(name));
            }
        }
        ["run", name, ref rest @ ..] => {
            let mut out = None;
            let mut both_ways = false;
            let mut words = rest.iter();
            while let Some(word) = words.next() {
                match *word {
                    "--out" => {
                        out = Some((*words.next().ok_or("--out needs a directory")?).to_owned());
                    }
                    "--both-ways" => both_ways = true,
                    other => return Err(format!("Unknown option {other}").into()),
                }
            }
            let scenario = scenario::load(name)?;
            let a: Slot = scenario.clients[0].parse()?;
            let b: Slot = scenario.clients[1].parse()?;
            let value = as_agent_pair(
                a,
                b,
                &format!("Run scenario {}", scenario.name),
                600,
                || {
                    scenario::run(
                        &scenario,
                        out.as_deref(),
                        if both_ways {
                            scenario::Ways::Both
                        } else {
                            scenario::Ways::One
                        },
                    )
                },
            )?;
            print(value.clone());
            if value["ok"].as_bool() == Some(false) {
                std::process::exit(1);
            }
        }
        ["go", slot, x, y, ref rest @ ..] => {
            let slot: Slot = slot.parse()?;
            let target = [parse_f32(x)?, parse_f32(y)?];
            let options = parse_move_options(rest)?;
            let value = as_agent(slot, "Go to point", options.timeout.as_secs() + 30, || {
                guide::go_via(
                    slot,
                    target,
                    options.route.as_deref(),
                    options.tolerance,
                    options.timeout,
                )
            })?;
            print(value.clone());
            if value["ok"].as_bool() == Some(false) {
                std::process::exit(1);
            }
        }
        ["face", slot, other] => {
            let slot: Slot = slot.parse()?;
            let other: Slot = other.parse()?;
            let value = as_agent(slot, "Face client", 15, || guide::face_slot(slot, other))?;
            print(value.clone());
            if value["ok"].as_bool() == Some(false) {
                std::process::exit(1);
            }
        }
        ["face", slot, x, y] => {
            let slot: Slot = slot.parse()?;
            let target = [parse_f32(x)?, parse_f32(y)?];
            let value = as_agent(slot, "Face point", 15, || guide::face(slot, target))?;
            print(value.clone());
            if value["ok"].as_bool() == Some(false) {
                std::process::exit(1);
            }
        }
        ["meet", a, b, ref rest @ ..] => {
            let a: Slot = a.parse()?;
            let b: Slot = b.parse()?;
            let options = parse_meet_args(rest)?;
            let value = as_agent_pair(
                a,
                b,
                "Meet at a place",
                options.timeout.as_secs() * 2 + 30,
                || {
                    guide::meet(
                        a,
                        b,
                        &options.mark,
                        options.distance,
                        options.tolerance,
                        options.timeout,
                    )
                },
            )?;
            print(value.clone());
            if value["ok"].as_bool() == Some(false) {
                std::process::exit(1);
            }
        }
        ["creature", "reset"] => match world_control::creature_reset() {
            Some(world_control::CreatureOutcome::Reset) => {
                print(json!({"result": "Test creature reset"}));
            }
            Some(world_control::CreatureOutcome::Rejected(reason)) => {
                return Err(format!("creature reset rejected: {reason}").into());
            }
            Some(
                world_control::CreatureOutcome::Damaged { .. }
                | world_control::CreatureOutcome::Posed { .. },
            ) => {
                return Err("creature reset: unexpected answer".into());
            }
            None => return Err("creature reset: local world control is unavailable".into()),
        },
        ["creature", "damage", amount] => {
            let amount: u32 = amount
                .parse()
                .map_err(|_| "creature damage: N must be a u32")?;
            match world_control::creature_damage(amount) {
                Some(world_control::CreatureOutcome::Damaged {
                    health,
                    max_health,
                    dead,
                }) => {
                    print(json!({
                        "result": "Test creature damaged",
                        "health": health,
                        "max_health": max_health,
                        "dead": dead,
                    }));
                }
                Some(world_control::CreatureOutcome::Rejected(reason)) => {
                    return Err(format!("creature damage rejected: {reason}").into());
                }
                Some(
                    world_control::CreatureOutcome::Reset
                    | world_control::CreatureOutcome::Posed { .. },
                ) => {
                    return Err("creature damage: unexpected answer".into());
                }
                None => return Err("creature damage: local world control is unavailable".into()),
            }
        }
        ["creature", "pose", state, sequence] => {
            let state: u16 = state
                .parse()
                .map_err(|_| "creature pose: STATE must be a u16")?;
            let sequence: u16 = sequence
                .parse()
                .map_err(|_| "creature pose: SEQUENCE must be a u16")?;
            match world_control::creature_pose(state, sequence) {
                Some(world_control::CreatureOutcome::Posed { state, sequence }) => {
                    print(
                        json!({"result": "Test creature posed", "state": state, "sequence": sequence}),
                    );
                }
                Some(world_control::CreatureOutcome::Rejected(reason)) => {
                    return Err(format!("creature pose rejected: {reason}").into());
                }
                Some(
                    world_control::CreatureOutcome::Reset
                    | world_control::CreatureOutcome::Damaged { .. },
                )
                | None => {
                    return Err("creature pose: unexpected answer or control unavailable".into());
                }
            }
        }
        ["place", slot, x, y] => {
            let slot: Slot = slot.parse()?;
            let value = as_agent(slot, "Place player", 10, || {
                guide::place_on_server(slot, parse_f32(x)?, parse_f32(y)?)
            })?;
            print(value.clone());
            if value["ok"].as_bool() == Some(false) {
                std::process::exit(1);
            }
        }
        ["start", ref slots @ ..] if !slots.is_empty() => {
            for slot in slots {
                let slot = slot.parse()?;
                let result = client::start(slot, Owner::Ai)?;
                control::acquire(slot, None, 0)?;
                print(json!({"result": result}));
            }
        }
        ["verdict", dir, ref rest @ ..] => {
            let actor = match rest[..] {
                [] => None,
                ["--actor", who] => {
                    if !who.eq_ignore_ascii_case("A") && !who.eq_ignore_ascii_case("B") {
                        return Err(format!("--actor must be A or B, got {who}").into());
                    }
                    Some(who)
                }
                _ => return Err("Usage: efm verdict DIR [--actor A|B]".into()),
            };
            let (text, fail) = match pair::verdict(std::path::Path::new(dir), actor)? {
                pair::Outcome::Pass(text) => (text, false),
                pair::Outcome::Fail(text) => (text, true),
                pair::Outcome::Unclear => {
                    println!("{}", pair::unclear_text());
                    std::process::exit(2);
                }
            };
            println!("{text}");
            if fail {
                std::process::exit(1);
            }
        }
        ["show", dir, from, to] => {
            let from: i64 = from.parse()?;
            let to: i64 = to.parse()?;
            pair::show(std::path::Path::new(dir), from, to)?;
        }
        ["probe", slot, "--", program, ref rest @ ..] => {
            let code = probe::run(slot.parse()?, program, rest)?;
            if code != 0 {
                std::process::exit(code);
            }
        }
        ["keep", ref rest @ ..] => {
            println!("{}", history::keep_cli(rest)?);
        }
        ["compare", out, ref rest @ ..] => {
            let (options, rows) = parse_compare_args(rest)?;
            let paths = compare::compare(std::path::Path::new(out), &options, &rows)?;
            for (page, path) in paths.iter().enumerate() {
                print(json!({"result": path.display().to_string(), "page": page + 1}));
            }
        }
        ["compare-now", out, label] => {
            let paths = compare::compare_now(std::path::Path::new(out), label)?;
            for path in &paths {
                print(json!({"result": path.display().to_string()}));
            }
        }
        [command, slot, ref rest @ ..] => {
            let slot: Slot = slot.parse()?;
            match (command, rest) {
                ("status", []) => print(status(slot)?),
                ("logs", []) => progress::game_lines(slot, 40)?
                    .iter()
                    .try_for_each(|l| to_value(l).map(print))?,
                ("logs", [count]) => {
                    progress::game_lines(slot, count.parse()?)?
                        .iter()
                        .try_for_each(|l| to_value(l).map(print))?;
                }
                ("lock", [seconds]) => {
                    control::acquire(slot, None, seconds.parse::<u64>()?.min(3600))?;
                    print(json!({"holder": control::holder(slot)}));
                }
                ("unlock", []) => {
                    control::unlock(slot)?;
                    print(json!({"holder": control::holder(slot)}));
                }
                ("enter", []) => {
                    let entered =
                        as_agent(slot, "Enter the world", 600, || input::enter_world(slot))?;
                    let mut value =
                        json!({"result": entered.message, "character": entered.character});
                    if let Some(warning) = entered.warning {
                        value["warning"] = json!(warning);
                    }
                    print(value);
                }
                ("close", []) => {
                    print(
                        json!({"result": as_agent(slot, "Close the client", 0, || client::close(slot))?}),
                    );
                    control::unlock(slot)?;
                }
                ("capture", []) => print(json!({"result": capture::capture(slot)?})),
                ("restart", []) => print(json!({"result": restart(slot)?})),
                ("fit", []) => as_agent(slot, "Resize the window", 0, || input::fit(slot))?,
                ("focus", []) => print(input::focus(slot)?),
                ("changes", []) => print(to_value(profile::compare(slot)?)?),
                ("takeover", []) => client::take_over(slot, None)?,
                ("takeover", [seconds]) => {
                    client::take_over(slot, Some(Duration::from_secs(seconds.parse()?)))?;
                }
                ("release", []) => control::set(slot, Owner::Ai)?,
                ("segments", [plan]) => run_segments(slot, plan, None, None)?,
                ("segments", [plan, out]) => run_segments(slot, plan, Some(out), None)?,
                ("segments", [plan, out, corpus]) => {
                    run_segments(slot, plan, Some(out), Some(corpus))?;
                }
                ("key" | "text" | "button" | "look" | "wheel" | "click" | "rclick" | "move", _) => {
                    let doing = input::describe(command, &args[2..]);
                    as_agent(slot, &doing, 0, || input::post(command, slot, &args[2..]))?;
                    print(json!({"posted": args}));
                }
                _ => return Err(USAGE.into()),
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    // Without this, `--help` opens the window and blocks the agent that asked.
    if matches!(
        args.first().map(String::as_str),
        Some("--help" | "-h" | "help")
    ) {
        println!("{USAGE}");
    } else if args.first().is_none_or(|a| a.starts_with("--")) {
        rune::App::new(AppSpec {
            scenes: &[
                ("monitor", app::snapshot),
                ("demo", demo::fill),
                ("asking", demo::asking),
                ("idle", demo::idle),
                ("quiet", demo::quiet),
                ("loading", demo::loading),
            ],
            fonts: &[
                include_bytes!("../assets/fonts/Inter-VF.ttf"),
                include_bytes!("../assets/fonts/Newsreader-VF.ttf"),
            ],
            families: ("Inter", "Cascadia Mono, Consolas, ui-monospace"),
            min_size: Some((1120., 720.)),
            setup: Some(app::setup),
            poll: Some(app::poll),
            on_key: Some(view::on_key),
            ..AppSpec::new(app::TITLE, (1640., 960.), app::init, view::root)
        })
        .titlebar(rune::Titlebar::new(view::TITLE_HEIGHT))
        .run();
    } else if let Err(e) = cli(&args) {
        eprintln!("{}", serde_json::json!({"error": e.to_string()}));
        std::process::exit(1)
    }
}
