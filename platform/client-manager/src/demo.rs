//! Fixed data in every kind of state: for the tests that press the buttons, and to look at pages.
#![expect(
    clippy::cast_precision_loss,
    reason = "small counts that shape made-up curves"
)]
use crate::{
    app::{Action, Checks, HISTORY, Page, Picture, Run, State, accept_sample, index, request},
    client::{SLOTS, Slot},
    control::{Event, Holder, Lease, Probe},
    metrics::{Client, Sample, Usage},
    progress::{Line, Progress, Stage},
    server::{self, Movement, Place, Player, Step, World},
    services::{ALL, Names, Report, Status},
    trust::Certificate,
};
use rune::Pixels;
use std::sync::atomic::Ordering::Relaxed;

/// The moment all of it stands for.
const NOW: u64 = 1_797_973_600_000;
const MINUTE: u64 = 60_000;

/// Nothing is known yet, as in the first moments.
pub(crate) fn loading(s: &mut State) {
    s.demo = Some(NOW);
}

/// Everything answered, and nothing runs.
pub(crate) fn idle(s: &mut State) {
    s.demo = Some(NOW);
    let mut services = services(Vec::new());
    for status in &mut services.services {
        status.running = false;
        status.answers = false;
        status.pids.clear();
        status.up_seconds = None;
        status.usage = None;
    }
    // Something else took the gateway's port.
    services.services[0].taken_by = Some("node.exe (PID 4120)".into());
    let sample = Sample {
        system: usage(1., 0.),
        services,
        ..Sample::default()
    };
    accept_sample(s, sample);
    s.world = Some(Err("The system cannot find the file specified".into()));
    s.checks = Some(Checks {
        names: Ok(Names {
            local: 33,
            elsewhere: vec!["queue.newworld.test".into()],
        }),
        certificate: Certificate {
            trusted: false,
            old: 1,
            error: None,
        },
    });
    s.runs = Some(Vec::new());
    s.arsenal = Some(Ok(crate::arsenal::Arsenal::default()));
}

/// The services run and nobody uses them.
pub(crate) fn quiet(s: &mut State) {
    idle(s);
    let sample = Sample {
        system: usage(1., 0.),
        services: services(Vec::new()),
        ..Sample::default()
    };
    accept_sample(s, sample);
    s.world = Some(Ok(World::default()));
}

/// A person wants to close the client an agent works with.
pub(crate) fn asking(s: &mut State) {
    fill(s);
    if let Some(sample) = &mut s.sample {
        sample.clients[0].probe = None;
    }
    s.page = Page::Client(SLOTS[0]);
    request(s, Action::Close(SLOTS[0]));
}

/// Three clients: an agent walks with one, a person has another and the third lost the server.
pub(crate) fn fill(s: &mut State) {
    s.demo = Some(NOW);
    for tick in 0..HISTORY {
        let wave = (tick as f64 / 7.).sin() + (tick as f64 / 41.).cos();
        let clients = SLOTS[..3].iter().map(|slot| client(*slot, wave)).collect();
        accept_sample(
            s,
            Sample {
                system: usage(3., wave),
                manager: Usage {
                    cpu_percent: Some(0.8),
                    ram_mib: Some(212.),
                    ..Usage::default()
                },
                manager_and_clients: usage(2.8, wave),
                clients,
                services: services(vec![
                    "Client A".into(),
                    "Client B".into(),
                    "Client C".into(),
                ]),
            },
        );
    }
    for (at, light) in [0.8, 1., 0.35].into_iter().enumerate() {
        s.frames[at] = picture(light);
        s.shown[at].store(NOW, Relaxed);
    }
    s.written.events = events();
    s.written.games[0] = vec![Line {
        at_ms: Some(NOW - 3 * MINUTE),
        level: "Info".into(),
        text: "[GameConnection] spawn point found".into(),
    }];
    s.written.gateway = ["GET /ping 200", "POST /prod/login/jwt/omni?… 200"]
        .map(|text| Line {
            at_ms: None,
            level: "Info".into(),
            text: text.into(),
        })
        .into();
    s.written.caddy = vec![Line {
        at_ms: Some(NOW - MINUTE),
        level: "Error".into(),
        text: "GET cms.newworld.test/worlds.json 502 in 12 ms".into(),
    }];
    s.world = Some(Ok(world()));
    s.checks = Some(Checks {
        names: Ok(Names {
            local: 34,
            elsewhere: Vec::new(),
        }),
        certificate: Certificate {
            trusted: true,
            old: 0,
            error: None,
        },
    });
    let runs = runs();
    let taken = runs.iter().flat_map(|run| &run.captures);
    s.pictures = taken
        .enumerate()
        .map(|(at, path)| {
            let picture = match at {
                2 => Picture::Reading,
                3 => Picture::Unreadable,
                _ => Picture::Ready(picture(1. - at as f32 * 0.1)),
            };
            (path.clone(), picture)
        })
        .collect();
    s.written.captures[0].clone_from(&runs[1].captures);
    s.runs = Some(runs);
    s.arsenal = Some(Ok(crate::arsenal::sample()));
}

/// A sky over some land, so a picture is told from an empty place.
fn picture(light: f32) -> Pixels {
    const WIDTH: u32 = 160;
    const HEIGHT: u32 = 90;
    let color = |at: u32| {
        let along = (at % WIDTH) as f32 / WIDTH as f32;
        let down = (at / WIDTH) as f32 / HEIGHT as f32;
        let hills = 0.56 + 0.05 * (along * 7.).sin() + 0.02 * (along * 23.).sin();
        let rgb = if down < hills {
            [70. + 90. * down, 92. + 70. * down, 108. + 30. * down]
        } else {
            let near = (down - hills) * 60.;
            [44. + near, 52. + near, 36. + near / 2.]
        };
        let [red, green, blue] = rgb.map(|part| (part * light) as u8);
        [red, green, blue, 255]
    };
    let bytes: Vec<u8> = (0..WIDTH * HEIGHT).flat_map(color).collect();
    Pixels::from_rgba(WIDTH, HEIGHT, bytes)
}

fn usage(share: f64, wave: f64) -> Usage {
    Usage {
        cpu_percent: Some(8. * share + 2. * wave),
        ram_mib: Some(6300. * share),
        gpu_percent: Some(18. * share + 5. * wave),
        vram_mib: Some(1000. * share),
        read_mib_s: Some(0.4),
        write_mib_s: Some(1.2),
    }
}

fn client(slot: Slot, wave: f64) -> Client {
    let at = index(slot);
    let launched_ms = NOW - 13 * MINUTE;
    let mut timeline = vec![
        (Stage::Title, launched_ms + 21_400),
        (Stage::Menu, launched_ms + 25_900),
        (Stage::Queue, launched_ms + 31_000),
        (Stage::EnteringWorld, launched_ms + 35_200),
        (Stage::LoadingWorld, launched_ms + 41_300),
        (Stage::InWorld, launched_ms + 52_700),
    ];
    if at == 2 {
        timeline.push((Stage::Disconnected, NOW - 40_000));
    }
    let (stage, since) = timeline[timeline.len() - 1];
    let is_inside = stage == Stage::InWorld;
    let lease = Lease {
        agent: "scout".into(),
        doing: Some("Walk forward for 1.5 s".into()),
        since_ms: NOW - 9 * MINUTE,
        until_ms: u64::MAX,
        probe: None,
    };
    let holders = [Holder::Agent(lease), Holder::Human, Holder::Free];
    Client {
        slot,
        pid: 1000 + at as u32,
        holder: holders[at].clone(),
        probe: (at == 0).then(|| Probe {
            pid: 2000,
            created: 0,
            label: "watch.py".into(),
        }),
        fps: Some(20. + wave),
        progress: Some(Progress {
            stage,
            attention: None,
            stage_seconds: (NOW - since) / 1000,
            up_seconds: (NOW - launched_ms) / 1000,
            seconds_to_world: is_inside.then_some(52.7),
            moving: is_inside.then_some(at == 0),
            position: is_inside.then_some([9341.9, 2789.2]),
            launched_ms,
            timeline,
        }),
        usage: usage(1., wave),
    }
}

fn services(users: Vec<String>) -> Report {
    let statuses = ALL.map(|service| Status {
        service,
        running: true,
        pids: vec![5000 + u32::from(service.port())],
        answers: true,
        taken_by: None,
        up_seconds: Some(11_520),
        usage: Some(Usage {
            cpu_percent: Some(0.3),
            ram_mib: Some(24.),
            ..Usage::default()
        }),
    });
    Report {
        services: statuses.into(),
        users,
    }
}

fn event(slot: usize, minutes_ago: u64, text: &str) -> Event {
    Event {
        at_ms: NOW - minutes_ago * MINUTE,
        client: SLOTS[slot],
        event: text.into(),
    }
}

fn events() -> Vec<Event> {
    vec![
        event(0, 13, "Launched, PID 1000"),
        event(1, 12, "Launched, PID 1001"),
        event(
            0,
            11,
            "In the world, 52.7 s after launch (step took 11.4 s)",
        ),
        event(0, 9, "scout is using the client"),
        event(
            2,
            7,
            "scout: Enter the world (stopped) the client lost the server",
        ),
        event(1, 4, "Human took control. Agents are blocked"),
        event(0, 2, "Screenshot saved"),
        event(0, 1, "scout: Walk forward for 1.5 s"),
    ]
}

/// A character that walked a curve for some minutes and may still do.
fn walker(port: u16, slot: Option<Slot>, name: Option<&str>, from: [f32; 2], bend: f32) -> Player {
    const STEPS: u64 = 400;
    let at = |step: u64| {
        let along = step as f32 / STEPS as f32;
        [
            from[0] + 46. * along + bend * (along * 9.).sin(),
            from[1] + 30. * along * bend.signum() + bend * (along * 5.).cos(),
        ]
    };
    let trail = (0..STEPS).map(|step| Step {
        at_ms: NOW - (STEPS - step) * 1000,
        position: at(step),
        // It was somewhere else first, and came here by teleport.
        jump: step == 0 || step == 60,
    });
    Player {
        port,
        client: slot,
        connected_ms: Some(NOW - 12 * MINUTE),
        last_ms: Some(NOW),
        actor: Some(format!("00112233445566778899aabbccdd{port:04x}")),
        character_id: Some("11111111-1111-1111-1111-111111111111".into()),
        name: name.map(str::to_owned),
        sees: Some(2),
        place: Some(Place {
            at_ms: NOW,
            position: at(STEPS),
            yaw: bend / 6.,
            pitch: 0.,
            moving: bend > 0.,
            from_body: false,
        }),
        height: Some(87.489),
        motion: Some(if bend > 0. {
            "Run".into()
        } else {
            "Idle".into()
        }),
        remote_at_ms: Some(NOW),
        held: None,
        movement: Movement {
            authority: Some("client".into()),
            samples: Some(201),
            adopted: Some(201),
            held_claims: Some(0),
            violations: Some(0),
            stream_flowing: Some(true),
            pending: Some(0),
            dropped: Some(0),
            dropped_nonmonotonic: Some(0),
            action: Some("accept".into()),
            reason: Some("plausible".into()),
            ready_after_ms: Some(9_720),
            ready_observations: Some(148),
            at_ms: Some(NOW),
        },
        trail: trail.collect(),
    }
}

fn world() -> World {
    let mut old = walker(27014, None, None, [9290., 2840.], -9.);
    if let Some(place) = &mut old.place {
        place.at_ms = NOW - 12_000;
    }
    let mut held = walker(
        27001,
        Some(SLOTS[1]),
        Some("Azoth_Dev_2"),
        [9312., 2748.],
        7.,
    );
    held.held = held
        .place
        .map(|place| [place.position[0] - 14., place.position[1] - 9.]);
    let unplaced = Player {
        port: 27021,
        connected_ms: Some(NOW - 4000),
        ..Player::default()
    };
    let line = |minutes_ago: u64, client: Option<u16>, text: &str| server::Line {
        at_ms: NOW - minutes_ago * MINUTE,
        client: client.and_then(|at| SLOTS.get(usize::from(at)).copied()),
        port: client.map(|at| 27000 + at),
        text: text.into(),
    };
    World {
        lines: vec![
            line(12, None, "Listening on 0.0.0.0:9000"),
            line(11, Some(0), "Connected"),
            line(8, Some(30), "Closed: silent for 30 s"),
            line(3, Some(0), "Started walking at 9342, 2789"),
            line(2, Some(1), "movement-held: reason=speed 40.761 u/s"),
            line(1, None, "world tick summary: ticks=3000 late=0"),
        ],
        players: vec![
            walker(27000, Some(SLOTS[0]), Some("Azoth_Dev"), [9296., 2768.], 5.),
            held,
            old,
            unplaced,
        ],
        radius: Some(50.),
    }
}

fn runs() -> Vec<Run> {
    let run = |slot: usize, minutes_ago: u64, pictures: u64| {
        let created_ms = NOW - minutes_ago * MINUTE;
        let path = std::path::PathBuf::from(format!("{}-{minutes_ago}", SLOTS[slot].file()));
        let captures = (0..pictures)
            .map(|at| path.join(format!("{}.png", created_ms + (pictures - at) * 90_000)));
        Run {
            slot: SLOTS[slot],
            created_ms,
            captures: captures.collect(),
            events: events()
                .into_iter()
                .filter(|event| event.client == SLOTS[slot] && event.at_ms >= created_ms)
                .collect(),
            path,
        }
    };
    vec![
        run(1, 12, 1),
        run(0, 13, 4),
        run(2, 14, 0),
        run(0, 210, 2),
        run(1, 1500, 0),
    ]
}
