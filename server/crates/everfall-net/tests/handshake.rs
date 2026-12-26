//! Loopback proof that the crate is wired correctly.
//!
//! This runs real `openssl`-crate DTLS 1.2 clients against
//! [`everfall_net::Server`] over real loopback UDP. Every client must reach
//! `Connected`, and each application-data round trip must complete against its
//! own peer session. It proves the ceremony and the RSA certificate are valid to
//! a peer; it does **not** prove the New World client accepts them, because the
//! stock client pins its own trust root.

use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use everfall_net::{Milestone, NetError, RsaIdentity, Server};
use openssl::nid::Nid;
use openssl::ssl::{
    ErrorCode, ShutdownResult, Ssl, SslContext, SslMethod, SslStream, SslVerifyMode,
};

const PING: &[u8] = b"everfall-ping";
const PONG: &[u8] = b"everfall-pong";
const PING_A: &[u8] = b"everfall-a-ping";
const PONG_A: &[u8] = b"everfall-a-pong";
const PING_B: &[u8] = b"everfall-b-ping";
const PONG_B: &[u8] = b"everfall-b-pong";
const DEADLINE: Duration = Duration::from_secs(10);
const IO_WAIT: Duration = Duration::from_millis(100);
const MTU: u32 = 1200;
const MAX_RECORD: usize = 4096;

#[test]
fn openssl_dtls12_handshake_and_round_trip_over_loopback() {
    let identity = RsaIdentity::generate().expect("server identity");
    let server =
        Server::bind("127.0.0.1:0".parse().expect("server addr"), &identity).expect("bind server");
    let client_context = verified_client_context(&identity);
    let server_addr = server.local_addr().expect("server local addr");

    let stop = Arc::new(AtomicBool::new(false));
    let server_thread = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || run_server(server, &stop))
    };

    let client_connected =
        run_client(&client_context, server_addr, PING, PONG).expect("client run");

    stop.store(true, Ordering::Relaxed);
    let milestones = server_thread.join().expect("server thread panicked");

    assert!(client_connected, "client did not reach Connected");
    let peer = milestone_peer_for(&milestones, PING).expect("server received the ping");
    assert!(
        milestones.contains(&Milestone::Connected { peer }),
        "server did not reach Connected for {peer}: {milestones:?}"
    );
    assert!(
        milestones
            .iter()
            .any(|m| matches!(m, Milestone::Datagram { from, .. } if *from == peer)),
        "server saw no datagrams from {peer}: {milestones:?}"
    );
    assert!(
        milestones
            .iter()
            .any(|m| matches!(m, Milestone::FlightSent { to, .. } if *to == peer)),
        "server sent no flights to {peer}: {milestones:?}"
    );
}

#[test]
fn a_different_server_certificate_with_the_same_name_is_rejected() {
    let trusted = RsaIdentity::generate().expect("trusted test identity");
    let context = verified_client_context(&trusted);
    let other = RsaIdentity::generate().expect("different test identity");
    let server = Server::bind("127.0.0.1:0".parse().expect("loopback"), &other).expect("bind");
    let addr = server.local_addr().expect("local address");
    let stop = AtomicBool::new(false);
    let (result, milestones) = thread::scope(|scope| {
        let worker = scope.spawn(|| run_server(server, &stop));
        let result = run_client(&context, addr, PING, PONG);
        stop.store(true, Ordering::Relaxed);
        (result, worker.join().expect("server thread"))
    });
    assert!(
        matches!(&result, Err(NetError::Ssl(error)) if error.to_string().contains("certificate verify failed")),
        "expected certificate rejection, got {result:?}"
    );
    assert!(!milestones.iter().any(|event| matches!(
        event,
        Milestone::Connected { .. } | Milestone::ApplicationData { .. }
    )));
}

#[test]
fn two_openssl_clients_get_their_own_pong() {
    let identity = RsaIdentity::generate().expect("server identity");
    let server =
        Server::bind("127.0.0.1:0".parse().expect("server addr"), &identity).expect("bind server");
    let client_context = verified_client_context(&identity);
    let server_addr = server.local_addr().expect("server local addr");

    let stop = Arc::new(AtomicBool::new(false));
    let server_thread = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || run_server(server, &stop))
    };

    let context_a = client_context.clone();
    let client_a = thread::spawn(move || run_client(&context_a, server_addr, PING_A, PONG_A));
    let client_b = thread::spawn(move || run_client(&client_context, server_addr, PING_B, PONG_B));
    let connected_a = client_a
        .join()
        .expect("client A panicked")
        .expect("client A run");
    let connected_b = client_b
        .join()
        .expect("client B panicked")
        .expect("client B run");

    stop.store(true, Ordering::Relaxed);
    let milestones = server_thread.join().expect("server thread panicked");

    assert!(connected_a, "client A did not receive its own pong");
    assert!(connected_b, "client B did not receive its own pong");

    let peer_a = milestone_peer_for(&milestones, PING_A).expect("server received client A ping");
    let peer_b = milestone_peer_for(&milestones, PING_B).expect("server received client B ping");
    assert_ne!(peer_a, peer_b, "clients must use distinct source addresses");
    assert!(milestones.contains(&Milestone::Connected { peer: peer_a }));
    assert!(milestones.contains(&Milestone::Connected { peer: peer_b }));
    for peer in [peer_a, peer_b] {
        assert!(
            milestones
                .iter()
                .any(|m| matches!(m, Milestone::Datagram { from, .. } if *from == peer)),
            "server saw no datagram from {peer}: {milestones:?}"
        );
        assert!(
            milestones
                .iter()
                .any(|m| matches!(m, Milestone::FlightSent { to, .. } if *to == peer)),
            "server sent no flight to {peer}: {milestones:?}"
        );
    }
}

#[test]
fn garbage_from_second_address_does_not_break_first_client() {
    use std::sync::mpsc;

    let identity = RsaIdentity::generate().expect("server identity");
    let mut server =
        Server::bind("127.0.0.1:0".parse().expect("server addr"), &identity).expect("bind server");
    let client_context = verified_client_context(&identity);
    let server_addr = server.local_addr().expect("server local addr");
    let stop = Arc::new(AtomicBool::new(false));
    let (closed_tx, closed_rx) = mpsc::channel();
    let server_thread = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let mut milestones = Vec::new();
            while !stop.load(Ordering::Relaxed) {
                let events = server
                    .step(Duration::from_millis(100))
                    .expect("server step failed");
                for event in &events {
                    if let Milestone::Closed { peer, .. } = event {
                        closed_tx.send(*peer).expect("report closed peer");
                    }
                    if let Milestone::ApplicationData { peer, data } = event
                        && let Some(reply) = reply_for(data)
                    {
                        server
                            .send_application_data(*peer, reply)
                            .expect("queue pong");
                    }
                }
                milestones.extend(events);
            }
            milestones
        })
    };

    let (ready_tx, ready_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel();
    let client_thread = thread::spawn(move || -> Result<bool, NetError> {
        let mut stream = connect_client(&client_context, server_addr)?;
        if !exchange(&mut stream, PING, PONG)? {
            return Ok(false);
        }
        ready_tx.send(()).expect("ready signal");
        go_rx.recv().expect("go signal");
        exchange(&mut stream, PING, PONG)
    });

    ready_rx.recv_timeout(DEADLINE).expect("client ready");
    let garbage = UdpSocket::bind("127.0.0.1:0").expect("bind garbage socket");
    let garbage_peer = garbage.local_addr().expect("garbage addr");
    // A fatal DTLS alert record from a second address forces a per-peer SSL error.
    let fatal_alert = [0x15, 0xfe, 0xfd, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 40];
    garbage
        .send_to(&fatal_alert, server_addr)
        .expect("send invalid DTLS record");
    assert_eq!(
        closed_rx
            .recv_timeout(DEADLINE)
            .expect("garbage peer Closed"),
        garbage_peer
    );
    go_tx.send(()).expect("go signal");

    let connected = client_thread
        .join()
        .expect("client thread panicked")
        .expect("client run");
    stop.store(true, Ordering::Relaxed);
    let milestones = server_thread.join().expect("server thread panicked");

    assert!(connected, "first client lost its round trip after garbage");
    let peer = milestone_peer_for(&milestones, PING).expect("first client peer");
    let pings = milestones
        .iter()
        .filter(|milestone| {
            matches!(
                milestone,
                Milestone::ApplicationData { peer: p, data }
                    if *p == peer && data.as_slice() == PING
            )
        })
        .count();
    assert!(
        pings >= 2,
        "server saw both pings from {peer}: {milestones:?}"
    );
    let closed_reason = milestones.iter().find_map(|milestone| match milestone {
        Milestone::Closed { peer: p, reason } if *p == garbage_peer => Some(reason),
        _ => None,
    });
    let closed_reason = closed_reason.expect("server reported Closed for garbage peer");
    assert!(
        closed_reason.contains("dtls error"),
        "Closed reason should name a DTLS error: {closed_reason:?}"
    );
    assert!(
        !closed_reason.contains('\n') && !closed_reason.contains('\r'),
        "Closed reason must be one line: {closed_reason:?}"
    );
    assert!(
        !milestones.iter().any(|milestone| matches!(
            milestone,
            Milestone::Closed { peer: p, .. } if *p == peer
        )),
        "first client {peer} was closed: {milestones:?}"
    );
}

#[test]
fn a_client_close_notify_closes_only_that_peer() {
    let identity = RsaIdentity::generate().expect("server identity");
    let server =
        Server::bind("127.0.0.1:0".parse().expect("server addr"), &identity).expect("bind server");
    let client_context = verified_client_context(&identity);
    let server_addr = server.local_addr().expect("server local addr");

    let stop = Arc::new(AtomicBool::new(false));
    let server_thread = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || run_server(server, &stop))
    };

    let mut client_a = connect_client(&client_context, server_addr).expect("client A connect");
    assert!(
        exchange(&mut client_a, PING_A, PONG_A).expect("client A round trip"),
        "client A did not receive its own pong"
    );
    let mut client_b = connect_client(&client_context, server_addr).expect("client B connect");
    assert!(
        exchange(&mut client_b, PING_B, PONG_B).expect("client B round trip"),
        "client B did not receive its own pong"
    );
    assert_eq!(
        client_a.shutdown().expect("client A close_notify"),
        ShutdownResult::Sent,
        "client A did not send close_notify"
    );
    assert!(
        exchange(&mut client_b, PING_B, PONG_B).expect("client B round trip after A closed"),
        "client B lost its pong after client A closed"
    );

    stop.store(true, Ordering::Relaxed);
    let milestones = server_thread.join().expect("server thread panicked");
    let peer_a = milestone_peer_for(&milestones, PING_A).expect("server received client A ping");
    let peer_b = milestone_peer_for(&milestones, PING_B).expect("server received client B ping");
    assert!(
        milestones.contains(&Milestone::CloseNotify { peer: peer_a }),
        "server did not see close_notify from {peer_a}: {milestones:?}"
    );
    assert!(
        !milestones
            .iter()
            .any(|m| matches!(m, Milestone::CloseNotify { peer } if *peer == peer_b)),
        "client B was closed with client A: {milestones:?}"
    );
    assert!(
        !milestones
            .iter()
            .any(|m| matches!(m, Milestone::Closed { peer, .. } if *peer == peer_a)),
        "closed client A was also reported as a failure: {milestones:?}"
    );
    assert!(
        !milestones
            .iter()
            .any(|m| matches!(m, Milestone::Closed { peer, .. } if *peer == peer_b)),
        "live client B was closed: {milestones:?}"
    );
}

#[test]
fn certificate_is_rsa_2048_with_cn_new_world() {
    let identity = RsaIdentity::generate().expect("identity");
    let certificate = identity.certificate();

    let key = certificate.public_key().expect("public key");
    let rsa = key.rsa().expect("RSA public key");
    assert_eq!(rsa.size(), 256, "RSA modulus must be 2048 bits (256 bytes)");

    let subject_cn = certificate
        .subject_name()
        .entries_by_nid(Nid::COMMONNAME)
        .next()
        .expect("subject CN entry");
    assert_eq!(subject_cn.data().as_slice(), b"New World");

    let issuer_cn = certificate
        .issuer_name()
        .entries_by_nid(Nid::COMMONNAME)
        .next()
        .expect("issuer CN entry");
    assert_eq!(issuer_cn.data().as_slice(), b"New World");
}

/// Peer address that sent `payload`, if the server saw it.
fn milestone_peer_for(milestones: &[Milestone], payload: &[u8]) -> Option<SocketAddr> {
    milestones.iter().find_map(|milestone| match milestone {
        Milestone::ApplicationData { peer, data } if data.as_slice() == payload => Some(*peer),
        _ => None,
    })
}

/// Drive the server until told to stop, echoing each client's ping as its pong
/// to the same peer address.
fn run_server(mut server: Server, stop: &AtomicBool) -> Vec<Milestone> {
    let mut milestones = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        let events = server
            .step(Duration::from_millis(100))
            .expect("server step failed");

        for event in &events {
            if let Milestone::ApplicationData { peer, data } = event
                && let Some(reply) = reply_for(data)
            {
                server
                    .send_application_data(*peer, reply)
                    .expect("queue pong");
            }
        }
        milestones.extend(events);
    }
    milestones
}

/// The pong matching one client's ping.
fn reply_for(ping: &[u8]) -> Option<&'static [u8]> {
    if ping == PING {
        Some(PONG)
    } else if ping == PING_A {
        Some(PONG_A)
    } else if ping == PING_B {
        Some(PONG_B)
    } else {
        None
    }
}

/// Run the `openssl` client to `Connected` plus one application-data round trip.
fn run_client(
    context: &SslContext,
    server_addr: SocketAddr,
    outbound: &[u8],
    expected: &[u8],
) -> Result<bool, NetError> {
    let mut stream = connect_client(context, server_addr)?;
    exchange(&mut stream, outbound, expected)
}

/// Trust only the certificate generated for this loopback server.
fn verified_client_context(identity: &RsaIdentity) -> SslContext {
    let mut context = SslContext::builder(SslMethod::dtls_client()).expect("DTLS context");
    context
        .cert_store_mut()
        .add_cert(identity.certificate().to_owned())
        .expect("test server trust anchor");
    context.set_verify(SslVerifyMode::PEER);
    context.build()
}

/// Run the DTLS client handshake up to Connected.
fn connect_client(
    context: &SslContext,
    server_addr: SocketAddr,
) -> Result<SslStream<UdpTransport>, NetError> {
    let socket = UdpSocket::bind("127.0.0.1:0")?;
    let mut ssl = Ssl::new(context).map_err(NetError::Stack)?;
    ssl.set_mtu(MTU).map_err(NetError::Stack)?;
    let mut stream = SslStream::new(
        ssl,
        UdpTransport {
            socket,
            peer: server_addr,
        },
    )
    .map_err(NetError::Stack)?;

    let deadline = Instant::now() + DEADLINE;
    loop {
        stream
            .get_ref()
            .socket
            .set_read_timeout(Some(IO_WAIT))
            .expect("client read timeout");

        match stream.connect() {
            Ok(()) => break,
            Err(error) if wants_io(&error) => {}
            Err(error) => return Err(NetError::Ssl(error)),
        }
        if Instant::now() >= deadline {
            return Err(NetError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "client handshake timed out",
            )));
        }
    }
    Ok(stream)
}

/// Send one application payload and wait for its exact reply.
fn exchange(
    stream: &mut SslStream<UdpTransport>,
    outbound: &[u8],
    expected: &[u8],
) -> Result<bool, NetError> {
    stream.ssl_write(outbound).map_err(NetError::Ssl)?;

    let deadline = Instant::now() + DEADLINE;
    let mut buffer = [0u8; MAX_RECORD];
    loop {
        stream
            .get_ref()
            .socket
            .set_read_timeout(Some(IO_WAIT))
            .expect("client read timeout");

        match stream.ssl_read(&mut buffer) {
            Ok(bytes) if &buffer[..bytes] == expected => return Ok(true),
            Ok(_) => {}
            Err(error) if wants_io(&error) => {}
            Err(error) => return Err(NetError::Ssl(error)),
        }
        if Instant::now() >= deadline {
            return Err(NetError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "client did not receive the pong",
            )));
        }
    }
}

/// `true` when OpenSSL wants more datagrams or writability before continuing.
fn wants_io(error: &openssl::ssl::Error) -> bool {
    matches!(error.code(), ErrorCode::WANT_READ | ErrorCode::WANT_WRITE)
}

/// A UDP transport for rust-openssl's `SslStream`, one datagram per read/write.
struct UdpTransport {
    socket: UdpSocket,
    peer: SocketAddr,
}

impl std::io::Read for UdpTransport {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.socket.recv_from(buf) {
            Ok((bytes, _from)) => Ok(bytes),
            // See `Server::receive`: a UDP read timeout must reach OpenSSL as
            // `WouldBlock`, or the DTLS state machine treats it as fatal.
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                Err(std::io::Error::from(std::io::ErrorKind::WouldBlock))
            }
            Err(error) => Err(error),
        }
    }
}

impl std::io::Write for UdpTransport {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.socket.send_to(buf, self.peer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
