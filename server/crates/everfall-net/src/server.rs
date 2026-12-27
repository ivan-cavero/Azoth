//! A multi-peer OpenSSL DTLS 1.2 server driven from a blocking loop.
//!
//! No Tokio, no async. OpenSSL owns one state machine per remote address and
//! drives it through a `Read + Write` transport ([`UdpTransport`]) that pops
//! one queued datagram per call and writes one datagram per call, which
//! preserves DTLS record boundaries over UDP. [`Server::step`] reads at most one
//! datagram from the shared socket for up to the socket's read timeout, routes
//! it to that address's session, then advances every peer: the handshake while
//! unconnected and application data while connected. It then reports the
//! milestones it observed, each carrying its peer address.
//! The binary prints them with timestamps; the `handshake` test asserts on them.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use openssl::error::ErrorStack;
use openssl::ssl::{
    Error as SslError, ErrorCode, Ssl, SslContext, SslMethod, SslStream, SslVerifyMode, SslVersion,
};

use crate::cert::RsaIdentity;

/// Largest application-data payload read from the peer in one record.
const MAX_APPLICATION: usize = 2_048;

/// Largest UDP payload read into the transport inbox in one datagram.
const MAX_DATAGRAM: usize = 65_535;

/// Maximum bytes kept from a fatal per-peer error reason in `Closed`.
const MAX_CLOSED_REASON_BYTES: usize = 200;

/// DTLS path MTU advertised to OpenSSL. Small enough to stay under any
/// loopback limit; large enough for the handshake flights.
const MTU: u32 = 1_200;

/// How long a peer may stay silent before its session is dropped.
///
/// The largest gap measured between datagrams of a live client across the 2026-12 runs is
/// 0.95 s (`run-20261223-efm-live`), and the client itself declares `transportError 4`
/// after 10 s of silence (`finding-2026-12-25-entry-states-and-limits`). Ten seconds keeps
/// a tenfold margin over the measured gap and drops a dead or closed peer in ~10.5 s
/// instead of the previous 30.5 s.
const SILENCE_LIMIT: Duration = Duration::from_secs(10);

/// A milestone the server observed while driving the handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Milestone {
    /// A datagram arrived on the socket.
    Datagram {
        /// Sender address.
        from: SocketAddr,
        /// Datagram length in bytes.
        bytes: usize,
    },
    /// A DTLS record was sent to the peer.
    FlightSent {
        /// Destination address.
        to: SocketAddr,
        /// Record length in bytes.
        bytes: usize,
    },
    /// The handshake completed for `peer`.
    Connected {
        /// Remote address whose session connected.
        peer: SocketAddr,
    },
    /// Plaintext application data arrived from `peer`.
    ApplicationData {
        /// Remote address that sent the record.
        peer: SocketAddr,
        /// Plaintext application payload.
        data: Vec<u8>,
    },
    /// `peer` sent `close_notify`.
    CloseNotify {
        /// Remote address that closed its session.
        peer: SocketAddr,
    },
    /// A peer's DTLS session failed and was removed without affecting others.
    Closed {
        /// Remote address whose session failed.
        peer: SocketAddr,
        /// Fatal per-peer error that ended the session.
        reason: String,
    },
}

/// A fatal error while driving the server or one peer session.
#[derive(Debug)]
pub enum NetError {
    /// The UDP socket failed.
    Io(io::Error),
    /// OpenSSL reported a fatal DTLS error; the connection must be dropped.
    Ssl(SslError),
    /// An OpenSSL configuration step failed before any datagram was exchanged.
    Stack(ErrorStack),
    /// OpenSSL's random generator failed.
    Random(ErrorStack),
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "socket error: {error}"),
            Self::Ssl(error) => write!(f, "dtls error: {error}"),
            Self::Stack(error) => write!(f, "openssl error: {error}"),
            Self::Random(error) => write!(f, "openssl random error: {error}"),
        }
    }
}

impl std::error::Error for NetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Ssl(error) => Some(error),
            Self::Stack(error) | Self::Random(error) => Some(error),
        }
    }
}

impl From<io::Error> for NetError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<SslError> for NetError {
    fn from(error: SslError) -> Self {
        Self::Ssl(error)
    }
}

impl From<ErrorStack> for NetError {
    fn from(error: ErrorStack) -> Self {
        Self::Stack(error)
    }
}

/// One OpenSSL DTLS 1.2 server bound to a UDP socket, with one DTLS session per
/// remote address.
#[derive(Debug)]
pub struct Server {
    socket: UdpSocket,
    context: SslContext,
    recv_buffer: Vec<u8>,
    peers: HashMap<SocketAddr, Peer>,
    pending_closed: Vec<(SocketAddr, String)>,
}

impl Server {
    /// Bind `addr` and prepare a DTLS 1.2 server that presents `identity`.
    ///
    /// Client certificates are not requested: the New World REP client does not
    /// present one, so verification stays off and no `CertificateRequest` is
    /// sent. The DTLS version is pinned to 1.2, the version the client speaks.
    ///
    /// # Errors
    ///
    /// Returns [`NetError::Io`] if the socket cannot be bound, or
    /// [`NetError::Stack`] if the OpenSSL context cannot be configured.
    pub fn bind(addr: SocketAddr, identity: &RsaIdentity) -> Result<Self, NetError> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_nonblocking(true)?;
        let context = dtls_context(identity)?;

        Ok(Self {
            socket,
            context,
            recv_buffer: vec![0u8; MAX_DATAGRAM],
            peers: HashMap::new(),
            pending_closed: Vec::new(),
        })
    }

    /// The actual bound address (useful when binding port 0).
    ///
    /// # Errors
    ///
    /// Returns the socket error from `local_addr`.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Whether `peer` has completed its DTLS handshake.
    pub fn is_connected(&self, peer: SocketAddr) -> bool {
        self.peers.get(&peer).is_some_and(|state| state.connected)
    }

    /// Queue application data for `peer`.
    ///
    /// A transient OpenSSL `WANT_READ`/`WANT_WRITE` error is returned without
    /// closing the peer. A fatal OpenSSL error removes only that peer and queues
    /// a [`Milestone::Closed`] milestone for the next [`Self::step`].
    ///
    /// # Errors
    ///
    /// Returns [`NetError::Io`] with [`io::ErrorKind::NotConnected`] for an
    /// unknown peer, [`NetError::Ssl`] if the connection is closed or
    /// handshaking, or [`NetError::Io`] if the underlying datagram could not be
    /// sent.
    pub fn send_application_data(
        &mut self,
        peer: SocketAddr,
        data: &[u8],
    ) -> Result<usize, NetError> {
        let Some(state) = self.peers.get_mut(&peer) else {
            return Err(unknown_peer(peer));
        };
        match state.stream.ssl_write(data) {
            Ok(bytes) => Ok(bytes),
            Err(error) if wants_io(&error) => Err(NetError::Ssl(error)),
            Err(error) => {
                let reason = sanitize_closed_reason(&format!("dtls error: {error}"));
                self.peers.remove(&peer);
                self.pending_closed.push((peer, reason));
                Err(NetError::Ssl(error))
            }
        }
    }

    /// Remove `peer` and its DTLS session, returning whether it was present.
    pub fn remove(&mut self, peer: SocketAddr) -> bool {
        self.peers.remove(&peer).is_some()
    }

    /// Send the peer a DTLS `close_notify` and remove its session.
    pub fn close_notify(&mut self, peer: SocketAddr) -> bool {
        let Some(mut state) = self.peers.remove(&peer) else {
            return false;
        };
        let _ = state.stream.shutdown();
        true
    }

    /// Read at most one datagram from the shared socket, waiting up to
    /// `max_wait`. A timeout leaves no datagram so OpenSSL can still run its
    /// retransmit timers.
    ///
    /// The wait polls instead of using a socket timeout: Windows rounds that
    /// timeout to its 15.6 ms timer, and the 4 ms chunk gap measured 15.4 ms.
    /// `thread::sleep` uses a high-resolution timer.
    fn receive(&mut self, max_wait: Duration) -> Result<Option<(SocketAddr, Vec<u8>)>, NetError> {
        const POLL: Duration = Duration::from_millis(1);
        let deadline = Instant::now() + max_wait;
        loop {
            match self.socket.recv_from(&mut self.recv_buffer) {
                Ok((bytes, from)) => {
                    return Ok(Some((from, self.recv_buffer[..bytes].to_vec())));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Ok(None);
                    }
                    std::thread::sleep(left.min(POLL));
                }
                Err(error) if is_no_datagram_error(&error) => return Ok(None),
                Err(error) => return Err(NetError::Io(error)),
            }
        }
    }

    /// Get the session for `peer`, creating it with its own OpenSSL state and
    /// a cloned socket handle when the address is new.
    fn ensure_peer(&mut self, peer: SocketAddr) -> Result<&mut Peer, NetError> {
        if !self.peers.contains_key(&peer) {
            let socket = self.socket.try_clone()?;
            let state = Peer::new(socket, peer, &self.context)?;
            self.peers.insert(peer, state);
        }
        Ok(self.peers.get_mut(&peer).expect("peer was inserted above"))
    }

    /// Drive one step: read at most one datagram from the socket for up to
    /// `max_wait` and queue it to its address's session, then advance every
    /// peer: accept while unconnected (always called, so OpenSSL's DTLS
    /// retransmit timer runs without a datagram), then read application data
    /// until `WantRead`. A peer that sends `close_notify` is removed after the
    /// step; a per-peer fatal DTLS error emits [`Milestone::Closed`], removes
    /// only that peer and lets the rest of the step continue. Returns the
    /// milestones observed this step.
    ///
    /// # Errors
    ///
    /// Returns [`NetError`] only for a truly global failure: a central socket
    /// error that is not a timeout/would-block/Windows reset, or failure to
    /// create a new peer session (socket clone/OpenSSL setup).
    pub fn step(&mut self, max_wait: Duration) -> Result<Vec<Milestone>, NetError> {
        let mut events: Vec<Milestone> = self
            .pending_closed
            .drain(..)
            .map(|(peer, reason)| Milestone::Closed { peer, reason })
            .collect();

        let received = self.receive(max_wait)?;
        // After a stall of our own, what the peers sent is still waiting in the socket.
        let all_read = received.is_none();
        if let Some((from, datagram)) = received {
            // The game client always binds the same local port, so a restarted client
            // reaches us as an address that already has a session (RFC 6347, 4.2.8).
            if self.is_connected(from) && is_client_hello(&datagram) {
                self.peers.remove(&from);
                events.push(Milestone::Closed {
                    peer: from,
                    reason: String::from("replaced by a new handshake"),
                });
            }
            let peer = self.ensure_peer(from)?;
            peer.last_heard = Instant::now();
            peer.stream.get_mut().queue(datagram);
        }

        let mut addresses: Vec<SocketAddr> = self.peers.keys().copied().collect();
        addresses.sort_unstable();
        let mut closed = Vec::new();
        for address in addresses {
            let Some(state) = self.peers.get_mut(&address) else {
                continue;
            };
            if all_read && state.last_heard.elapsed() >= SILENCE_LIMIT {
                events.push(Milestone::Closed {
                    peer: address,
                    reason: format!("silent for {} s", SILENCE_LIMIT.as_secs()),
                });
                closed.push(address);
                continue;
            }
            match state.advance(address, &mut events) {
                Ok(is_closed) => {
                    if is_closed {
                        closed.push(address);
                    }
                }
                Err(error) => {
                    state.stream.get_mut().drain_events(&mut events);
                    events.push(Milestone::Closed {
                        peer: address,
                        reason: sanitize_closed_reason(&error.to_string()),
                    });
                    closed.push(address);
                }
            }
        }
        for address in closed {
            self.peers.remove(&address);
        }

        Ok(events)
    }
}

/// `true` for a plaintext (epoch 0) DTLS handshake record that starts a `ClientHello`.
fn is_client_hello(datagram: &[u8]) -> bool {
    matches!(datagram, [22, _, _, 0, 0, ..]) && datagram.get(13) == Some(&1)
}

/// Keep a fatal per-peer reason to one bounded, single log line.
fn sanitize_closed_reason(reason: &str) -> String {
    let mut out = String::with_capacity(reason.len().min(MAX_CLOSED_REASON_BYTES));
    for character in reason.chars() {
        let character = if character.is_control() {
            ' '
        } else {
            character
        };
        if out.len() + character.len_utf8() > MAX_CLOSED_REASON_BYTES {
            break;
        }
        out.push(character);
    }
    out
}

/// `true` when a UDP read produced no datagram and should be retried:
/// timeouts (Windows reports them as `TimedOut`/WSAETIMEDOUT, Unix as
/// `WouldBlock`) and Windows's `ConnectionReset` after an ICMP port-unreachable
/// for a client that already quit.
fn is_no_datagram_error(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::ConnectionReset
    )
}

/// The error for addressing a peer that has no DTLS session.
fn unknown_peer(peer: SocketAddr) -> NetError {
    NetError::Io(io::Error::new(
        io::ErrorKind::NotConnected,
        format!("unknown peer {peer}"),
    ))
}

/// Build the DTLS 1.2 server context around `identity`.
fn dtls_context(identity: &RsaIdentity) -> Result<SslContext, NetError> {
    let mut builder = SslContext::builder(SslMethod::dtls_server())?;
    builder.set_min_proto_version(Some(SslVersion::DTLS1_2))?;
    builder.set_max_proto_version(Some(SslVersion::DTLS1_2))?;
    builder.set_certificate(identity.certificate())?;
    builder.set_private_key(identity.private_key())?;
    builder.check_private_key()?;
    builder.set_verify(SslVerifyMode::NONE);
    Ok(builder.build())
}

/// `true` when OpenSSL wants more datagrams or writability before continuing.
fn wants_io(error: &SslError) -> bool {
    matches!(error.code(), ErrorCode::WANT_READ | ErrorCode::WANT_WRITE)
}

/// One peer's DTLS session: its OpenSSL state and connection flag.
#[derive(Debug)]
struct Peer {
    stream: SslStream<UdpTransport>,
    connected: bool,
    last_heard: Instant,
}

impl Peer {
    fn new(socket: UdpSocket, peer: SocketAddr, context: &SslContext) -> Result<Self, NetError> {
        let mut ssl = Ssl::new(context)?;
        ssl.set_mtu(MTU)?;
        let stream = SslStream::new(ssl, UdpTransport::new(socket, peer))?;
        Ok(Self {
            stream,
            connected: false,
            last_heard: Instant::now(),
        })
    }

    /// Advance this peer's handshake or application data, returning `true`
    /// when the peer sent `close_notify`.
    fn advance(&mut self, peer: SocketAddr, events: &mut Vec<Milestone>) -> Result<bool, NetError> {
        let mut is_closed = false;

        if !self.connected {
            match self.stream.accept() {
                Ok(()) => {
                    self.connected = true;
                    events.push(Milestone::Connected { peer });
                }
                Err(error) if wants_io(&error) => {}
                Err(error) => return Err(NetError::Ssl(error)),
            }
        }

        if self.connected {
            let mut buffer = [0u8; MAX_APPLICATION];
            loop {
                match self.stream.ssl_read(&mut buffer) {
                    Ok(0) => {
                        events.push(Milestone::CloseNotify { peer });
                        is_closed = true;
                        break;
                    }
                    Ok(bytes) => {
                        events.push(Milestone::ApplicationData {
                            peer,
                            data: buffer[..bytes].to_vec(),
                        });
                    }
                    Err(error) if wants_io(&error) => break,
                    Err(error) if error.code() == ErrorCode::ZERO_RETURN => {
                        events.push(Milestone::CloseNotify { peer });
                        is_closed = true;
                        break;
                    }
                    Err(error) => return Err(NetError::Ssl(error)),
                }
            }
        }

        self.stream.get_mut().drain_events(events);
        Ok(is_closed)
    }
}

/// A UDP transport for OpenSSL's memory BIO, one per peer: [`Server::step`]
/// reads the shared socket and queues datagrams, OpenSSL pops them from the
/// inbox, and writes go to the session's fixed peer through a cloned socket.
#[derive(Debug)]
struct UdpTransport {
    socket: UdpSocket,
    peer: SocketAddr,
    inbox: VecDeque<Vec<u8>>,
    events: Vec<Milestone>,
}

impl UdpTransport {
    fn new(socket: UdpSocket, peer: SocketAddr) -> Self {
        Self {
            socket,
            peer,
            inbox: VecDeque::new(),
            events: Vec::new(),
        }
    }

    /// Queue one datagram for OpenSSL and record its arrival milestone.
    fn queue(&mut self, datagram: Vec<u8>) {
        self.events.push(Milestone::Datagram {
            from: self.peer,
            bytes: datagram.len(),
        });
        self.inbox.push_back(datagram);
    }

    /// Move the queued transport milestones into `events`.
    fn drain_events(&mut self, events: &mut Vec<Milestone>) {
        events.append(&mut self.events);
    }
}

impl Read for UdpTransport {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(datagram) = self.inbox.pop_front() else {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        };
        let bytes = datagram.len().min(buf.len());
        buf[..bytes].copy_from_slice(&datagram[..bytes]);
        Ok(bytes)
    }
}

impl Write for UdpTransport {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let bytes = self.socket.send_to(buf, self.peer)?;
        self.events.push(Milestone::FlightSent {
            to: self.peer,
            bytes,
        });
        Ok(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn loopback() -> UdpSocket {
        UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).expect("bind loopback")
    }

    /// A socket timeout never waits less than about 15 ms on Windows. The best of
    /// several tries is compared, so a busy machine does not fail the test.
    #[test]
    fn a_short_wait_is_not_rounded_up_to_the_windows_timer() {
        let identity = RsaIdentity::generate().expect("identity");
        let bind = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let mut server = Server::bind(bind, &identity).expect("bind");
        let wait = Duration::from_millis(4);
        let best = (0..20)
            .map(|_| {
                let started = Instant::now();
                server.step(wait).expect("step");
                started.elapsed()
            })
            .min()
            .expect("twenty tries");
        assert!(best >= wait, "returned early: {best:?}");
        assert!(best < Duration::from_millis(10), "waited {best:?}");
    }

    #[test]
    fn transport_read_pops_inbox_in_order_then_would_block() {
        let peer_addr = loopback().local_addr().expect("peer addr");
        let mut transport = UdpTransport::new(loopback(), peer_addr);
        transport.inbox.push_back(vec![1, 2, 3]);
        transport.inbox.push_back(vec![4]);
        let mut buffer = [0u8; 8];

        assert_eq!(transport.read(&mut buffer).expect("first datagram"), 3);
        assert_eq!(&buffer[..3], &[1, 2, 3]);
        assert_eq!(transport.read(&mut buffer).expect("second datagram"), 1);
        assert_eq!(&buffer[..1], &[4]);
        let error = transport.read(&mut buffer).expect_err("empty inbox");
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    }

    #[test]
    fn queue_records_datagram_and_write_replies_to_peer() {
        let peer_socket = loopback();
        let peer_addr = peer_socket.local_addr().expect("peer addr");
        let socket = loopback();
        let local_addr = socket.local_addr().expect("local addr");
        let mut transport = UdpTransport::new(socket, peer_addr);

        transport.queue(b"hello".to_vec());
        assert!(matches!(
            transport.events.as_slice(),
            [Milestone::Datagram { from, bytes: 5 }] if *from == peer_addr
        ));
        assert_eq!(transport.inbox.len(), 1);

        let mut buffer = [0u8; 8];
        assert_eq!(transport.read(&mut buffer).expect("queued datagram"), 5);
        assert_eq!(&buffer[..5], b"hello");

        assert_eq!(transport.write(b"pong").expect("write reply"), 4);
        peer_socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .expect("peer timeout");
        let mut reply = [0u8; 8];
        let (bytes, from) = peer_socket.recv_from(&mut reply).expect("receive reply");
        assert_eq!(bytes, 4);
        assert_eq!(from, local_addr);
        assert_eq!(&reply[..4], b"pong");
        assert!(matches!(
            transport.events.as_slice(),
            [Milestone::Datagram { .. }, Milestone::FlightSent { to, bytes: 4 }] if *to == peer_addr
        ));
    }

    #[test]
    fn unknown_peer_and_remove_are_explicit() {
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), &identity)
            .expect("bind server");
        let unknown = loopback().local_addr().expect("unknown addr");

        assert!(!server.is_connected(unknown));
        assert!(!server.remove(unknown));
        let error = server
            .send_application_data(unknown, b"x")
            .expect_err("unknown peer");
        assert!(matches!(
            error,
            NetError::Io(ref io_error) if io_error.kind() == io::ErrorKind::NotConnected
        ));
        assert!(
            server
                .step(Duration::from_millis(1))
                .expect("idle step")
                .is_empty()
        );
    }

    #[test]
    fn remove_drops_known_peer() {
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), &identity)
            .expect("bind server");
        let address = loopback().local_addr().expect("peer addr");
        let socket = server.socket.try_clone().expect("clone socket");
        let peer = Peer::new(socket, address, &server.context).expect("peer session");
        server.peers.insert(address, peer);

        assert!(!server.is_connected(address));
        assert!(server.remove(address));
        assert!(!server.remove(address));
        assert!(!server.is_connected(address));
    }

    #[test]
    fn no_datagram_socket_errors_include_connection_reset() {
        for kind in [
            io::ErrorKind::TimedOut,
            io::ErrorKind::WouldBlock,
            io::ErrorKind::ConnectionReset,
        ] {
            assert!(
                is_no_datagram_error(&io::Error::from(kind)),
                "{kind:?} must be treated as no datagram"
            );
        }
        assert!(!is_no_datagram_error(&io::Error::from(
            io::ErrorKind::PermissionDenied
        )));
    }

    #[test]
    fn closed_reason_is_bounded_to_one_line() {
        let raw = format!("dtls error: first\nsecond\r\t{}", "é".repeat(200));
        let sanitized = sanitize_closed_reason(&raw);
        assert!(sanitized.len() <= MAX_CLOSED_REASON_BYTES);
        assert!(sanitized.starts_with("dtls error: first second"));
        assert!(!sanitized.chars().any(char::is_control));
    }

    #[test]
    fn fatal_write_retires_peer_once_and_next_send_is_not_connected() {
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), &identity)
            .expect("bind server");
        let address = loopback().local_addr().expect("peer addr");
        let socket = server.socket.try_clone().expect("clone socket");
        let peer = Peer::new(socket, address, &server.context).expect("peer session");
        server.peers.insert(address, peer);

        let error = server
            .send_application_data(address, b"before handshake")
            .expect_err("write before handshake fails");
        assert!(
            matches!(error, NetError::Ssl(_)),
            "unexpected error: {error}"
        );
        assert!(!server.peers.contains_key(&address));

        let events = server
            .step(Duration::from_millis(1))
            .expect("step drains pending Closed");
        let closed: Vec<&String> = events
            .iter()
            .filter_map(|event| match event {
                Milestone::Closed { peer, reason } if *peer == address => Some(reason),
                _ => None,
            })
            .collect();
        assert_eq!(closed.len(), 1, "Closed emitted exactly once: {events:?}");
        assert!(closed[0].contains("dtls error"));
        assert!(!closed[0].chars().any(char::is_control));

        let next = server
            .send_application_data(address, b"again")
            .expect_err("removed peer is unknown");
        assert!(matches!(
            next,
            NetError::Io(ref io_error) if io_error.kind() == io::ErrorKind::NotConnected
        ));
        let second = server.step(Duration::from_millis(1)).expect("second step");
        assert!(
            !second
                .iter()
                .any(|event| matches!(event, Milestone::Closed { .. })),
            "Closed must not repeat: {second:?}"
        );
    }

    #[test]
    fn client_hello_replaces_a_connected_peer_and_other_records_do_not() {
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), &identity)
            .expect("bind server");
        let address = loopback().local_addr().expect("peer addr");
        server.ensure_peer(address).expect("peer").connected = true;
        assert!(server.is_connected(address));

        let mut hello = [0u8; 14];
        hello[0] = 22;
        hello[13] = 1;
        assert!(is_client_hello(&hello));
        hello[4] = 1;
        assert!(!is_client_hello(&hello), "encrypted epoch");
        hello[4] = 0;
        hello[13] = 16;
        assert!(!is_client_hello(&hello), "later handshake message");
        assert!(!is_client_hello(&hello[..5]), "short record");

        hello[13] = 1;
        let sender = loopback();
        let sender_addr = sender.local_addr().expect("sender addr");
        server.ensure_peer(sender_addr).expect("peer").connected = true;
        let server_addr = server.local_addr().expect("server addr");
        sender.send_to(&hello, server_addr).expect("send hello");
        let events = server.step(Duration::from_millis(100)).expect("step");
        assert!(events.iter().any(|event| matches!(event,
            Milestone::Closed { peer, reason } if *peer == sender_addr && reason.starts_with("replaced"))));
        assert!(!server.is_connected(sender_addr));
    }

    #[test]
    fn a_silent_peer_is_closed_once_and_a_talking_one_stays() {
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), &identity)
            .expect("bind server");
        let (silent, talking) = (loopback(), loopback());
        let silent = silent.local_addr().expect("silent addr");
        let talking = talking.local_addr().expect("talking addr");
        server.ensure_peer(talking).expect("peer");
        server.ensure_peer(silent).expect("peer").last_heard = Instant::now()
            .checked_sub(SILENCE_LIMIT)
            .expect("clock is past the limit");

        let events = server.step(Duration::from_millis(1)).expect("step");
        assert!(matches!(events.as_slice(),
            [Milestone::Closed { peer, reason }] if *peer == silent && reason.contains("silent for 10 s")));
        assert!(!server.peers.contains_key(&silent));
        assert!(server.peers.contains_key(&talking));
        assert!(
            server
                .step(Duration::from_millis(1))
                .expect("next step")
                .is_empty()
        );
    }

    #[test]
    fn a_peer_silent_under_the_limit_keeps_its_session() {
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), &identity)
            .expect("bind server");
        let address = loopback().local_addr().expect("peer addr");
        server.ensure_peer(address).expect("peer").last_heard = Instant::now()
            .checked_sub(SILENCE_LIMIT.saturating_sub(Duration::from_secs(1)))
            .expect("clock is past the margin");

        let events = server.step(Duration::from_millis(1)).expect("step");
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Milestone::Closed { peer, .. } if *peer == address)),
            "a peer one second under the limit must stay: {events:?}"
        );
        assert!(server.peers.contains_key(&address));

        server.peers.get_mut(&address).expect("peer").last_heard = Instant::now()
            .checked_sub(SILENCE_LIMIT)
            .expect("clock is past the limit");
        let events = server.step(Duration::from_millis(1)).expect("step");
        assert!(matches!(events.as_slice(),
            [Milestone::Closed { peer, .. }] if *peer == address));
        assert!(!server.peers.contains_key(&address));
    }
    #[test]
    fn garbage_datagram_closes_its_peer_and_step_succeeds() {
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), &identity)
            .expect("bind server");
        let server_addr = server.local_addr().expect("server addr");
        let sender = loopback();
        let sender_addr = sender.local_addr().expect("sender addr");

        let garbage = [0x15, 0xfe, 0xfd, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 40];
        sender.send_to(&garbage, server_addr).expect("send garbage");
        let events = server
            .step(Duration::from_millis(100))
            .expect("step survives garbage");
        let reason = events
            .iter()
            .find_map(|event| match event {
                Milestone::Closed { peer, reason } if *peer == sender_addr => Some(reason.as_str()),
                _ => None,
            })
            .unwrap_or("(no Closed)");
        assert!(
            reason.contains("dtls error"),
            "expected a DTLS reason for {sender_addr}: {reason:?}"
        );
        assert!(
            !reason.contains('\n')
                && !reason.contains('\r')
                && !reason.chars().any(char::is_control),
            "reason must be one bounded line: {reason:?}"
        );
        assert!(reason.len() <= MAX_CLOSED_REASON_BYTES);
        assert!(!server.is_connected(sender_addr));
        assert!(server.peers.is_empty());
        assert!(
            server
                .step(Duration::from_millis(1))
                .expect("next step")
                .is_empty()
        );
    }
}
