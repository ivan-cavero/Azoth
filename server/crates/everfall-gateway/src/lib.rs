//! Everfall HTTP gateway.
//!
//! The gateway is the client's local HTTP entry point (normally behind Caddy
//! on port 443). It is a blocking, thread-per-connection HTTP/1.1 server on
//! loopback: Caddy terminates TLS and the client count is tiny, so there is no
//! async runtime. All wire quirks live next to the route that needs them.

#![expect(
    clippy::doc_markdown,
    reason = "measurement and route comments name client/game identifiers; backticks would obstruct the preserved record"
)]

mod app;
mod character_store;
mod discovery;
mod etag;
mod http;
mod identity;
mod json;
mod redact;
mod registry;
mod routes;
mod server;
mod settings;
mod timefmt;
mod traffic;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use server::{Gateway, GatewayError, GatewayHandle};
pub use settings::{Config, TrafficConfig};
