//! Verified DTLS 1.2 client used by the simulated player.
//!
//! This lives in `everfall-sim-client` only; `everfall-net` keeps its production
//! server unchanged. The client asks for no certificate, accepts only the
//! supplied public certificate PEM as trust anchor, and checks loopback here.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use openssl::ssl::{
    Error as SslError, ErrorCode, ShutdownResult, Ssl, SslContext, SslMethod, SslStream,
    SslVerifyMode, SslVersion,
};
use openssl::x509::X509;

/// Largest application-data payload read in one record.
const MAX_APPLICATION: usize = 4_096;

/// DTLS path MTU advertised to OpenSSL.
const MTU: u32 = 1_200;

/// How long the handshake may take before it is reported as timed out.
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);

/// Poll interval with a non-blocking socket; keeps Windows timer rounding out.
const POLL: Duration = Duration::from_millis(1);

/// UDP datagrams and bytes seen by one client, handshake included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Traffic {
    pub(crate) datagrams_sent: u64,
    pub(crate) bytes_sent: u64,
    pub(crate) datagrams_received: u64,
    pub(crate) bytes_received: u64,
}

/// One decrypted application datagram, a `close_notify`, or no datagram in time.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub(crate) enum Received {
    /// One plaintext application datagram.
    Data(Vec<u8>),
    /// The peer sent `close_notify` or the stream ended.
    Closed,
    /// No application datagram was ready within the wait.
    Timeout,
}

/// A DTLS or UDP failure of one simulated client session.
#[derive(Debug)]
pub enum NetError {
    /// Socket failure or timeout.
    Io(io::Error),
    /// OpenSSL reported a fatal DTLS or certificate error.
    Ssl(SslError),
    /// OpenSSL context or certificate loading failed.
    Stack(openssl::error::ErrorStack),
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "socket error: {error}"),
            Self::Ssl(error) => write!(f, "dtls error: {error}"),
            Self::Stack(error) => write!(f, "openssl error: {error}"),
        }
    }
}

impl std::error::Error for NetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Ssl(error) => Some(error),
            Self::Stack(error) => Some(error),
        }
    }
}

impl From<io::Error> for NetError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// One connected DTLS 1.2 client session to a single loopback peer.
#[derive(Debug)]
pub(crate) struct DtlsClient {
    stream: SslStream<ClientTransport>,
    counters: Arc<Counters>,
}

impl DtlsClient {
    /// Bind an ephemeral loopback port and complete a verified DTLS 1.2 handshake.
    ///
    /// `trusted_certificate_pem` is the explicit trust anchor; empty PEM is
    /// refused before any packet.
    pub(crate) fn connect(
        peer: SocketAddr,
        trusted_certificate_pem: &[u8],
    ) -> Result<Self, NetError> {
        if !peer.ip().is_loopback() {
            return Err(NetError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("DTLS client only connects to loopback, got {peer}"),
            )));
        }
        if trusted_certificate_pem.is_empty() {
            return Err(NetError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "trusted certificate is required",
            )));
        }
        let local = if peer.is_ipv4() {
            SocketAddr::from((Ipv4Addr::LOCALHOST, 0))
        } else {
            SocketAddr::from((Ipv6Addr::LOCALHOST, 0))
        };
        let socket = UdpSocket::bind(local)?;
        socket.set_nonblocking(true)?;
        let counters = Arc::new(Counters::default());
        let context = client_context(trusted_certificate_pem)?;
        let mut ssl = Ssl::new(&context).map_err(NetError::Stack)?;
        ssl.set_mtu(MTU).map_err(NetError::Stack)?;
        let transport = ClientTransport {
            socket,
            peer,
            counters: Arc::clone(&counters),
        };
        let mut stream = SslStream::new(ssl, transport).map_err(NetError::Stack)?;

        let deadline = Instant::now() + HANDSHAKE_LIMIT;
        loop {
            match stream.connect() {
                Ok(()) => break,
                Err(error) if wants_io(&error) => {
                    if Instant::now() >= deadline {
                        return Err(NetError::Io(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "DTLS handshake timed out",
                        )));
                    }
                    thread::sleep(POLL);
                }
                Err(error) => return Err(NetError::Ssl(error)),
            }
        }
        Ok(Self { stream, counters })
    }

    pub(crate) fn traffic(&self) -> Traffic {
        self.counters.snapshot()
    }

    pub(crate) fn write_application_data(&mut self, data: &[u8]) -> Result<usize, NetError> {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            match self.stream.ssl_write(data) {
                Ok(bytes) => return Ok(bytes),
                Err(error) if wants_io(&error) => {
                    if Instant::now() >= deadline {
                        return Err(NetError::Io(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "DTLS write timed out",
                        )));
                    }
                    thread::sleep(POLL);
                }
                Err(error) => return Err(NetError::Ssl(error)),
            }
        }
    }

    /// Read one application datagram without blocking past `wait`.
    ///
    /// With `Duration::ZERO` this returns immediately if no datagram is queued,
    /// which lets the freeze wake-up drain what the socket held.
    pub(crate) fn read_application_data(&mut self, wait: Duration) -> Result<Received, NetError> {
        let deadline = Instant::now() + wait;
        let mut buffer = [0_u8; MAX_APPLICATION];
        loop {
            match self.stream.ssl_read(&mut buffer) {
                Ok(0) => return Ok(Received::Closed),
                Ok(bytes) => return Ok(Received::Data(buffer[..bytes].to_vec())),
                Err(error) if wants_io(&error) => {
                    if Instant::now() >= deadline {
                        return Ok(Received::Timeout);
                    }
                    thread::sleep(POLL);
                }
                Err(error) if error.code() == ErrorCode::ZERO_RETURN => {
                    return Ok(Received::Closed);
                }
                Err(error) => return Err(NetError::Ssl(error)),
            }
        }
    }

    pub(crate) fn close_notify(&mut self) -> Result<ShutdownResult, NetError> {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            match self.stream.shutdown() {
                Ok(result) => return Ok(result),
                Err(error) if wants_io(&error) => {
                    if Instant::now() >= deadline {
                        return Err(NetError::Io(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "DTLS close_notify timed out",
                        )));
                    }
                    thread::sleep(POLL);
                }
                Err(error) => return Err(NetError::Ssl(error)),
            }
        }
    }
}

/// Build the client context with exactly the supplied certificate as trust anchor.
fn client_context(trusted_certificate_pem: &[u8]) -> Result<SslContext, NetError> {
    let mut builder = SslContext::builder(SslMethod::dtls_client()).map_err(NetError::Stack)?;
    builder
        .set_min_proto_version(Some(SslVersion::DTLS1_2))
        .map_err(NetError::Stack)?;
    builder
        .set_max_proto_version(Some(SslVersion::DTLS1_2))
        .map_err(NetError::Stack)?;
    let certificate = X509::from_pem(trusted_certificate_pem).map_err(NetError::Stack)?;
    builder
        .cert_store_mut()
        .add_cert(certificate)
        .map_err(NetError::Stack)?;
    builder.set_verify(SslVerifyMode::PEER);
    Ok(builder.build())
}

fn wants_io(error: &SslError) -> bool {
    matches!(error.code(), ErrorCode::WANT_READ | ErrorCode::WANT_WRITE)
}

#[derive(Debug, Default)]
struct Counters {
    datagrams_sent: AtomicU64,
    bytes_sent: AtomicU64,
    datagrams_received: AtomicU64,
    bytes_received: AtomicU64,
}

impl Counters {
    fn snapshot(&self) -> Traffic {
        Traffic {
            datagrams_sent: self.datagrams_sent.load(Ordering::Relaxed),
            bytes_sent: self.bytes_sent.load(Ordering::Relaxed),
            datagrams_received: self.datagrams_received.load(Ordering::Relaxed),
            bytes_received: self.bytes_received.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug)]
struct ClientTransport {
    socket: UdpSocket,
    peer: SocketAddr,
    counters: Arc<Counters>,
}

impl Read for ClientTransport {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            match self.socket.recv_from(buffer) {
                Ok((bytes, from)) if from == self.peer => {
                    self.counters
                        .datagrams_received
                        .fetch_add(1, Ordering::Relaxed);
                    self.counters
                        .bytes_received
                        .fetch_add(bytes as u64, Ordering::Relaxed);
                    return Ok(bytes);
                }
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    return Err(io::Error::from(io::ErrorKind::WouldBlock));
                }
                Err(error) => return Err(error),
            }
        }
    }
}

impl Write for ClientTransport {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        match self.socket.send_to(buffer, self.peer) {
            Ok(bytes) => {
                self.counters.datagrams_sent.fetch_add(1, Ordering::Relaxed);
                self.counters
                    .bytes_sent
                    .fetch_add(bytes as u64, Ordering::Relaxed);
                Ok(bytes)
            }
            Err(error) => Err(error),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
