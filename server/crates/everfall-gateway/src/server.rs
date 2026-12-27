//! Blocking HTTP/1.1 server: one std thread per connection, a shared
//! State, and the same keep-alive/HEAD/error semantics as the Python gateway.

use std::fmt;
use std::io::{self, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use crate::app::{State, dispatch};
use crate::http::{ReadOutcome, Response, read_request_head, write_response};
use crate::redact::redact_path;
use crate::routes::entry;
use crate::settings::Config;

/// Failures that stop the gateway before or while it serves.
#[derive(Debug)]
pub enum GatewayError {
    /// Socket bind or accept failure.
    Io(io::Error),
    /// Missing or unreadable gateway data file.
    Data(String),
}

impl fmt::Display for GatewayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::Data(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for GatewayError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Data(_) => None,
        }
    }
}

/// Bound gateway; call [`Gateway::run`] or [`Gateway::spawn`].
#[derive(Debug)]
pub struct Gateway {
    listener: TcpListener,
    compare_listener: Option<TcpListener>,
    state: Arc<State>,
}

impl Gateway {
    /// Load data files and bind the configured address.
    pub fn bind(config: Config) -> Result<Self, GatewayError> {
        let state = State::new(config).map_err(GatewayError::Data)?;
        let listener = TcpListener::bind((state.cfg.host.as_str(), state.cfg.port))
            .map_err(GatewayError::Io)?;
        let compare_listener = match state.cfg.identity_compare {
            Some(address) => match TcpListener::bind(address) {
                Ok(listener) => Some(listener),
                Err(error) => {
                    println!(
                        "[gw] warning: identity compare listener unavailable at {address}: {error}"
                    );
                    None
                }
            },
            None => None,
        };
        Ok(Self {
            listener,
            compare_listener,
            state: Arc::new(state),
        })
    }

    /// The address actually bound (useful when the configured port is 0).
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// The separate compare listener address, when the diagnostic is enabled.
    pub fn compare_local_addr(&self) -> io::Result<Option<SocketAddr>> {
        self.compare_listener
            .as_ref()
            .map(TcpListener::local_addr)
            .transpose()
    }

    /// Serve forever on the calling thread.
    pub fn run(self) -> Result<(), GatewayError> {
        let Gateway {
            listener,
            compare_listener,
            state,
        } = self;
        let addr = listener.local_addr().map_err(GatewayError::Io)?;
        println!(
            "[gw] listening {}:{} schemas={}",
            state.cfg.host,
            addr.port(),
            state.cfg.schemas.display()
        );
        let stop = Arc::new(AtomicBool::new(false));
        if let Some(compare) = compare_listener {
            let compare_state = Arc::clone(&state);
            let compare_stop = Arc::clone(&stop);
            let compare_addr = compare.local_addr().map_err(GatewayError::Io)?;
            println!("[gw] identity compare listening {compare_addr}");
            std::thread::Builder::new()
                .name("gw-compare".to_owned())
                .spawn(move || {
                    let _ = entry::accept_compare(&compare, &compare_state, &compare_stop);
                })
                .map_err(GatewayError::Io)?;
        }
        accept_loop(&listener, &state, &stop).map_err(GatewayError::Io)
    }

    /// Start the accept loop on a background thread.
    pub fn spawn(self) -> Result<GatewayHandle, GatewayError> {
        let addr = self.listener.local_addr().map_err(GatewayError::Io)?;
        println!(
            "[gw] listening {}:{} schemas={}",
            self.state.cfg.host,
            addr.port(),
            self.state.cfg.schemas.display()
        );
        let stop = Arc::new(AtomicBool::new(false));
        let Gateway {
            listener,
            compare_listener,
            state,
        } = self;
        let thread_stop = Arc::clone(&stop);
        let main_state = Arc::clone(&state);
        let thread = std::thread::Builder::new()
            .name("everfall-gateway".to_owned())
            .spawn(move || {
                let _ = accept_loop(&listener, &main_state, &thread_stop);
            })
            .map_err(GatewayError::Io)?;
        let compare_addr = match &compare_listener {
            Some(listener) => Some(listener.local_addr().map_err(GatewayError::Io)?),
            None => None,
        };
        let compare_thread = match compare_listener {
            Some(listener) => {
                let compare_state = Arc::clone(&state);
                let compare_stop = Arc::clone(&stop);
                println!(
                    "[gw] identity compare listening {}",
                    compare_addr.unwrap_or(addr)
                );
                Some(
                    std::thread::Builder::new()
                        .name("gw-compare".to_owned())
                        .spawn(move || {
                            let _ = entry::accept_compare(&listener, &compare_state, &compare_stop);
                        })
                        .map_err(GatewayError::Io)?,
                )
            }
            None => None,
        };
        Ok(GatewayHandle {
            addr,
            compare_addr,
            stop,
            thread: Some(thread),
            compare_thread,
        })
    }
}

/// Running gateway handle for tests and embedding; stops on drop.
#[derive(Debug)]
pub struct GatewayHandle {
    addr: SocketAddr,
    compare_addr: Option<SocketAddr>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    compare_thread: Option<JoinHandle<()>>,
}

impl GatewayHandle {
    /// The bound socket address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The separate compare listener address, when the diagnostic is enabled.
    pub fn compare_addr(&self) -> Option<SocketAddr> {
        self.compare_addr
    }

    /// Stop accepting and join the server thread.
    pub fn shutdown(mut self) {
        self.stop_and_join();
    }

    fn stop_and_join(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the blocking accepts with one loopback connection each.
        let _ = TcpStream::connect(self.addr);
        if let Some(addr) = self.compare_addr {
            let _ = TcpStream::connect(addr);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        if let Some(thread) = self.compare_thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for GatewayHandle {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

fn accept_loop(
    listener: &TcpListener,
    state: &Arc<State>,
    stop: &Arc<AtomicBool>,
) -> io::Result<()> {
    loop {
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        match listener.accept() {
            Ok((stream, _peer)) => {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                let connection_state = Arc::clone(state);
                if let Err(error) = std::thread::Builder::new()
                    .name("gw-conn".to_owned())
                    .spawn(move || handle_connection(stream, &connection_state))
                {
                    eprintln!("[gw] could not spawn connection thread: {error}");
                }
            }
            Err(error) => {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                eprintln!("[gw] accept failed: {error}");
            }
        }
    }
}

/// Largest request body accepted. The client's own bodies are far smaller; this
/// only stops a wrong Content-Length from filling memory.
const MAX_BODY: usize = 64 * 1024 * 1024;

/// Read the declared body, or `None` when it declares more than [`MAX_BODY`].
fn read_body(reader: &mut impl Read, headers: &crate::http::Headers) -> Option<Vec<u8>> {
    let length = headers
        .get("Content-Length")
        .map_or(0i64, |value| value.trim().parse::<i64>().unwrap_or(0));
    if length <= 0 {
        return Some(Vec::new());
    }
    let mut remaining = usize::try_from(length)
        .ok()
        .filter(|&length| length <= MAX_BODY)?;
    let mut body = Vec::with_capacity(remaining.min(1024 * 1024));
    let mut buffer = [0u8; 8192];
    while remaining > 0 {
        let step = remaining.min(buffer.len());
        match reader.read(&mut buffer[..step]) {
            Ok(0) => break,
            Ok(count) => {
                body.extend_from_slice(&buffer[..count]);
                remaining -= count;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    Some(body)
}

fn handle_connection(stream: TcpStream, state: &State) {
    // Without TCP_NODELAY, writing headers and body separately hits the Windows
    // delayed-ACK/Nagle stall: the region ping the client shows for /ping read
    // about 40-70 ms on loopback, against about 2 ms with it.
    let _ = stream.set_nodelay(true);
    let Ok(reader_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader_stream);
    let mut writer = stream;

    loop {
        let Ok(head) = read_request_head(&mut reader) else {
            return;
        };
        let request = match head {
            ReadOutcome::Eof => return,
            ReadOutcome::Error(response) => {
                let _ = write_response(&mut writer, &response, "");
                return;
            }
            ReadOutcome::Request(request) => request,
        };

        let mut close = !request.version.at_least_1_1();
        if let Some(connection) = request.headers.get("Connection") {
            let lower = connection.to_ascii_lowercase();
            if lower == "close" {
                close = true;
            } else if lower == "keep-alive" {
                close = false;
            }
        }
        if request.version.at_least_1_1()
            && request
                .headers
                .get("Expect")
                .is_some_and(|value| value.eq_ignore_ascii_case("100-continue"))
        {
            let _ = writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
            let _ = writer.flush();
        }
        let body = if matches!(request.method.as_str(), "POST" | "PUT" | "DELETE") {
            let Some(body) = read_body(&mut reader, &request.headers) else {
                let response = Response::error(413, "Request body too large");
                let _ = write_response(&mut writer, &response, &request.method);
                return;
            };
            body
        } else {
            Vec::new()
        };

        let response: Response = dispatch(state, &request, &body);
        if write_response(&mut writer, &response, &request.method).is_err() {
            return;
        }
        if let Some(traffic) = &state.traffic {
            let response_capture: &[u8] = if request.method == "HEAD" || response.status == 304 {
                &[]
            } else {
                &response.body[..response.body.len().min(64 * 1024)]
            };
            traffic.record_full(
                &request.method,
                &request.path,
                response.status,
                &request.headers,
                &body,
                response_capture,
            );
        }
        println!(
            "[gw] {} {} \"{method} {path} HTTP/1.{minor}\" {} -",
            request.method,
            redact_path(&request.path),
            response.status,
            method = request.method,
            path = redact_path(&request.path),
            minor = request.version.minor,
        );
        if close || response.close_after {
            return;
        }
    }
}
