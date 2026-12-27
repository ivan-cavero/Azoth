//! Print the counts of one simulated player session.

use std::process::ExitCode;

use everfall_sim_client::{PresenceKind, SessionReport, config, run_with_reconnect};

fn main() -> ExitCode {
    let cli = match config::parse_process_args() {
        Ok(cli) => cli,
        Err(message) => {
            eprintln!("{message}\n{}", config::usage());
            return ExitCode::FAILURE;
        }
    };
    let trusted_certificate_pem = match std::fs::read(&cli.certificate_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "cannot read certificate {}: {error}",
                cli.certificate_path.display()
            );
            return ExitCode::FAILURE;
        }
    };
    let mut config = cli.config;
    config.trusted_certificate_pem = trusted_certificate_pem;
    match run_with_reconnect(cli.address, &config, cli.reconnects) {
        Ok(reports) => {
            for (index, report) in reports.iter().enumerate() {
                if reports.len() > 1 {
                    println!("session {}:", index + 1);
                }
                print_report(report);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("simulated client failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_report(report: &SessionReport) {
    let enter = report.time_to_enter.map_or_else(
        || "-".to_owned(),
        |time| format!("{:.3} s", time.as_secs_f64()),
    );
    println!(
        "udp: sent {} datagrams / {} bytes; received {} datagrams / {} bytes",
        report.udp_datagrams_sent,
        report.udp_bytes_sent,
        report.udp_datagrams_received,
        report.udp_bytes_received
    );
    println!(
        "carrier: sent {} datagrams / {} bytes; received {} datagrams / {} bytes",
        report.carrier_datagrams_sent,
        report.carrier_bytes_sent,
        report.carrier_datagrams_received,
        report.carrier_bytes_received
    );
    println!("records received: {}", report.records_received);
    println!("acks sent: {}", report.acks_sent);
    println!("time to enter: {enter}");
    println!("resends seen: {}", report.resends_seen);
    println!(
        "remote actors: entered {}, left {}",
        report.remote_actors_entered, report.remote_actors_left
    );
    if let Some(freeze) = &report.freeze {
        println!(
            "freeze drain: datagrams_waiting={} distinct_reliable_messages={} repeated_reliable_copies={} repeated_presence_copies={} state_bundles_waiting={} time_to_drain_ms={:.3}",
            freeze.datagrams_waiting,
            freeze.distinct_reliable_messages,
            freeze.repeated_reliable_copies,
            freeze.repeated_presence_copies,
            freeze.state_bundles_waiting,
            freeze.time_to_drain.as_secs_f64() * 1000.0
        );
        let order: Vec<String> = freeze
            .presence_order
            .iter()
            .map(|event| {
                let mut actor = String::with_capacity(32);
                for byte in event.actor {
                    use std::fmt::Write as _;
                    let _ = write!(actor, "{byte:02x}");
                }
                let kind = match event.kind {
                    PresenceKind::Enter => "enter",
                    PresenceKind::Leave => "leave",
                };
                format!("{kind}:{actor}")
            })
            .collect();
        println!("freeze presence order: [{}]", order.join(", "));
    }
}
