//! The services every client needs: how they are, what can be done with them and what they wrote.
use super::kit::{
    self, CONTROL, Entry, GAP, LACRE, Look, Mark, SIDE, VELLUM_100, VELLUM_300, VELLUM_500, act,
    body, caption, card, duration, fact, headline, label, mark, memory, meta, percent, segments,
    title,
};
use crate::{
    app::{Action, Detail, State},
    server,
    services::{ALL, Change, Service, Status, refusal, why_not},
};
use rune::{El, ScrollSpec, col, row, spacer};

pub(super) fn page(s: &State) -> El {
    let cards = ALL.map(|service| service_card(s, service));
    col()
        .w_full()
        .h_full()
        .gap(GAP)
        .child(head(s))
        .child(row().w_full().gap(GAP).children(cards))
        .child(
            row()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .gap(GAP)
                .child(checks(s).w(SIDE))
                .child(log(s)),
        )
}

/// Why this change cannot be made now, also before anything is known about the services.
fn refused(s: &State, change: Change, chosen: &[Service]) -> Option<String> {
    s.report().map_or_else(
        || Some("The services are still being checked".into()),
        |report| why_not(change, chosen, report),
    )
}

fn change(s: &State, key: String, name: &str, look: Look, what: Change, chosen: &[Service]) -> El {
    let why = refused(s, what, chosen);
    let action = Action::Services(what, chosen.to_vec());
    act(s, key, name, look, why.as_deref(), action)
}

fn head(s: &State) -> El {
    // Said once, for every Stop and Restart on the page.
    let text = match s.report() {
        None => "Checking the services".into(),
        Some(report) => refusal(&report.users).map_or_else(
            || "No client is using the services".into(),
            |why| format!("{why} to stop or restart"),
        ),
    };
    // Brass only when it is what a person came for: something is missing.
    let is_missing = refused(s, Change::Start, &ALL).is_none();
    let look = if is_missing {
        Look::Primary
    } else {
        Look::Plain
    };
    let all = |key: &str, name, look, what| change(s, key.into(), name, look, what, &ALL);
    row()
        .w_full()
        .min_h(CONTROL)
        .gap(8.)
        .center_y()
        .child(headline("Server"))
        .child(
            row()
                .grow(1.)
                .min_w(0.)
                .pl(4.)
                .child(label(text, VELLUM_300).max_lines(2)),
        )
        .child(all(
            "start-all",
            "Start what is missing",
            look,
            Change::Start,
        ))
        .child(all(
            "restart-all",
            "Restart all",
            Look::Plain,
            Change::Restart,
        ))
        .child(all("stop-all", "Stop all", Look::Plain, Change::Stop))
}

/// How a service is, in a few words.
pub(super) fn state(status: &Status) -> (Mark, String) {
    match (status.running, status.answers, &status.taken_by) {
        (true, true, _) => (Mark::Good, "Running".into()),
        (_, _, Some(who)) => (Mark::Bad, format!("Port taken by {who}")),
        (true, false, None) => (Mark::Unknown, "Running, but it does not answer".into()),
        (false, _, None) => (Mark::Off, "Stopped".into()),
    }
}

fn service_card(s: &State, service: Service) -> El {
    let status = s.service(service);
    let (sign, text) = status.map_or((Mark::Unknown, "Checking".into()), state);
    let ink = if sign == Mark::Bad { LACRE } else { VELLUM_300 };
    let known = |value: Option<String>| {
        value.map_or_else(|| meta("–", VELLUM_500), |value| meta(value, VELLUM_100))
    };
    let protocol = if service == Service::World {
        "UDP"
    } else {
        "TCP"
    };
    let running = status.filter(|status| status.running);
    let up = running.and_then(|status| status.up_seconds).map(duration);
    let pids = running.map(|status| {
        let pids: Vec<_> = status.pids.iter().map(u32::to_string).collect();
        pids.join(", ")
    });
    let usage = running.and_then(|status| status.usage.as_ref());
    let usage = usage.filter(|usage| usage.ram_mib.is_some()).map(|usage| {
        let cpu = percent(usage.cpu_percent);
        format!("{cpu} CPU, {}", memory(usage.ram_mib))
    });
    let one = |name: &str, what| {
        let key = format!("{}-{}", name.to_lowercase(), service.name());
        change(s, key, name, Look::Plain, what, &[service])
    };
    card()
        .grow(1.)
        .min_w(0.)
        .child(
            row()
                .w_full()
                .h(20.)
                .gap(8.)
                .center_y()
                .child(mark(sign))
                .child(title(service.title()))
                .child(
                    row().grow(1.).min_w(0.).justify_end().child(
                        caption(text.clone(), ink)
                            .truncate()
                            .help_when_truncated(text),
                    ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.)
                .child(fact(
                    "Port",
                    known(Some(format!("{protocol} {}", service.port()))),
                ))
                .child(fact("Up for", known(up)))
                .child(fact("PID", known(pids)))
                .child(fact("Uses", known(usage))),
        )
        .child(
            row()
                .gap(8.)
                .child(one("Start", Change::Start))
                .child(one("Restart", Change::Restart))
                .child(one("Stop", Change::Stop)),
        )
}

/// What a client needs from this computer besides the services.
fn checks(s: &State) -> El {
    let checking = || (Mark::Unknown, "Checking".to_owned(), String::new());
    let (names, certificate) = match &s.checks {
        None => (checking(), checking()),
        Some(checks) => {
            let names = match &checks.names {
                Err(e) => (Mark::Bad, "Cannot be checked".to_owned(), e.clone()),
                Ok(names) if names.elsewhere.is_empty() => (
                    Mark::Good,
                    format!("{} point to this computer", names.local),
                    String::new(),
                ),
                Ok(names) => (
                    Mark::Bad,
                    format!("{} point elsewhere", names.elsewhere.len()),
                    names.elsewhere.join(", "),
                ),
            };
            let old = match checks.certificate.old {
                0 => String::new(),
                1 => "Windows also trusts 1 older certificate".into(),
                n => format!("Windows also trusts {n} older certificates"),
            };
            let certificate = match &checks.certificate {
                own if own.trusted => (Mark::Good, "Trusted by Windows".to_owned(), old),
                own => (
                    Mark::Bad,
                    "Not trusted by Windows".to_owned(),
                    own.error.clone().unwrap_or_else(|| {
                        "Clients stop at the title screen until it is trusted".into()
                    }),
                ),
            };
            (names, certificate)
        }
    };
    let needs_trust = certificate.0 == Mark::Bad;
    // One table: the status mark keeps its column, labels line up, values end on the right.
    let line = |sign: Option<Mark>, name: &str, value: El| {
        row()
            .w_full()
            .min_h(20.)
            .gap(8.)
            .center_y()
            .child(row().w(12.).h(12.).center_y().children(sign.map(mark)))
            .child(label(name, VELLUM_300))
            .child(spacer())
            .child(value)
    };
    let note = |text: String| {
        row()
            .w_full()
            .pl(20.)
            .child(body(text, VELLUM_500).wrap().max_lines(4))
    };
    let check = |name: &str, (sign, text, more): (Mark, String, String), action: Option<El>| {
        let ink = if sign == Mark::Bad { LACRE } else { VELLUM_100 };
        col()
            .w_full()
            .gap(4.)
            .child(line(
                Some(sign),
                name,
                body(text.clone(), ink).truncate().help_when_truncated(text),
            ))
            .children((!more.is_empty()).then(|| note(more)))
            .children(action.map(|action| row().w_full().pl(20.).child(action)))
    };
    let trust = needs_trust.then(|| {
        let name = "Trust the certificate";
        row().child(act(s, "trust", name, Look::Plain, None, Action::Trust))
    });
    let system = s.sample.as_ref().map(|sample| &sample.system);
    let used = [
        ("Processor", percent(system.and_then(|u| u.cpu_percent))),
        ("Graphics", percent(system.and_then(|u| u.gpu_percent))),
        ("Memory", memory(system.and_then(|u| u.ram_mib))),
    ];
    let used = used
        .into_iter()
        .map(|(name, value)| line(None, name, meta(value, VELLUM_100)));
    let verify =
        act(s, "verify", "Verify", Look::Plain, None, Action::Verify).label("Verify the game copy");
    card()
        .h_full()
        .child(title("This computer"))
        .child(col().w_full().gap(4.).children(used))
        .child(
            col()
                .w_full()
                .gap(8.)
                .child(check("Game host names", names, None))
                .child(check("Caddy's certificate", certificate, trust)),
        )
        .child(
            col()
                .w_full()
                .gap(4.)
                .child(line(None, "Game copy", verify))
                .child(note("Compares it with the build this project knows".into())),
        )
        // Many names that point elsewhere need more room than there is.
        .scroll(ScrollSpec::default())
}

fn log(s: &State) -> El {
    let (service, detail) = s.log;
    let services = ALL.map(|service| (format!("log-{}", service.name()), service));
    let services = services
        .each_ref()
        .map(|(key, service)| (key.as_str(), service.title(), *service));
    let details = [
        ("log-main", "Main lines", Detail::Main),
        ("log-all", "All lines", Detail::All),
    ];
    let entries: Vec<Entry> = match service {
        Service::World => {
            let lines = s.server_lines().iter().rev();
            let lines = lines.filter(|line| detail == Detail::All || server::is_main(line));
            lines.take(200).map(Entry::server).collect()
        }
        Service::Gateway | Service::Caddy => {
            let lines = if service == Service::Gateway {
                &s.written.gateway
            } else {
                &s.written.caddy
            };
            let lines = lines.iter().rev();
            lines.map(Entry::program).collect()
        }
    };
    let detail = (service == Service::World).then(|| {
        segments("How much of the log", &details, detail, |s, detail| {
            s.log.1 = detail;
        })
    });
    card()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .child(
            row()
                .w_full()
                .child(segments("Whose log", &services, service, |s, service| {
                    s.log.0 = service;
                }))
                .child(spacer())
                .children(detail),
        )
        .child(kit::log(
            &format!("service-{}", service.name()),
            "Nothing in this log. A service started from this window writes here.",
            entries,
        ))
}

#[test]
fn a_service_that_runs_and_does_not_answer_is_not_good() {
    let status = |running, answers, taken_by: Option<&str>| Status {
        service: Service::Gateway,
        running,
        pids: Vec::new(),
        answers,
        taken_by: taken_by.map(str::to_owned),
        up_seconds: None,
        usage: None,
    };
    assert_eq!(state(&status(true, true, None)).0, Mark::Good);
    assert_eq!(state(&status(true, false, None)).0, Mark::Unknown);
    assert_eq!(state(&status(false, false, None)).0, Mark::Off);
    for running in [true, false] {
        let (sign, text) = state(&status(running, false, Some("other.exe (PID 77)")));
        assert_eq!(sign, Mark::Bad);
        assert!(text.contains("other.exe (PID 77)"), "{text}");
    }
}
