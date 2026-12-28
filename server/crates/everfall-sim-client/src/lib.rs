//! One simulated Everfall player over the real DTLS and REP network path.
//!
//! The library runs a single player session through DTLS handshake, Carrier
//! connection, V3 registration, world entry with coalesced ACKs, 20 Hz 0x635
//! input, clean close or silence, and optional reconnect. It prints nothing;
//! the binary prints the returned counts.

mod ack;
mod client;
pub mod config;
mod encode;
mod player;

pub use crate::client::NetError;
pub use crate::config::{ActionStep, Cli, Ending, FreezeOptions, PathMode, RunConfig};
pub use crate::encode::encode_action_list_input;
pub use crate::player::{
    ClientError, FreezeReport, PresenceEvent, PresenceKind, SessionReport, run_session,
    run_with_reconnect,
};
