//! Gateway settings. Paths default to the checkout the crate was built in.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// Size at which the traffic JSONL rotates to `.1` (one previous generation kept).
pub(crate) const DEFAULT_MAX_LOG_BYTES: u64 = 64 * 1024 * 1024;
/// Size at which raw payload sidecars rotate with the JSONL.
pub(crate) const DEFAULT_MAX_PAYLOAD_BYTES: u64 = 256 * 1024 * 1024;

/// Repository root derived from the crate's compile-time location.
pub(crate) fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(3)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Checked-in seed data: the world list and the channel document.
pub(crate) fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

/// Traffic capture paths and rotation limits.
#[derive(Debug, Clone)]
pub struct TrafficConfig {
    /// Whether capture is enabled (`AZOTH_NO_TRAFFIC` disables it).
    pub enabled: bool,
    /// Append-only JSONL request/response log.
    pub jsonl_path: PathBuf,
    /// Accumulated endpoint-family atlas.
    pub atlas_path: PathBuf,
    /// Exact (redacted) body sidecar directory.
    pub payload_dir: PathBuf,
    /// Rotate the JSONL when a write would pass this many bytes.
    pub max_log_bytes: u64,
    /// Rotate payloads together with the JSONL when they pass this budget.
    pub max_payload_bytes: u64,
}

impl Default for TrafficConfig {
    fn default() -> Self {
        let root = repo_root().join(".azoth").join("gateway");
        Self {
            enabled: true,
            jsonl_path: root.join("traffic.jsonl"),
            atlas_path: root.join("observed-endpoints.json"),
            payload_dir: root.join("traffic-payloads"),
            max_log_bytes: DEFAULT_MAX_LOG_BYTES,
            max_payload_bytes: DEFAULT_MAX_PAYLOAD_BYTES,
        }
    }
}

/// Runtime configuration for one gateway process.
#[derive(Debug, Clone)]
pub struct Config {
    /// Bind address, normally loopback.
    pub host: String,
    /// Bind port; 0 asks the OS for a free port (tests).
    pub port: u16,
    /// Directory with `cms_news.json` and `cms_tiles.json`.
    pub schemas: PathBuf,
    /// Directory for overrides and discovery dumps.
    pub discovery_dir: PathBuf,
    /// `AZOTH_REP_ADDRESS` override for queue tickets.
    pub rep_address: Option<String>,
    /// Loopback listener for the identity compare/redeem routes; off when None.
    pub identity_compare: Option<SocketAddr>,
    /// Shared secret for worldd's check, from `EVERFALL_IDENTITY_SECRET`.
    pub identity_secret: Option<String>,
    /// Traffic capture and rotation settings.
    pub traffic: TrafficConfig,
}

impl Default for Config {
    fn default() -> Self {
        let root = repo_root();
        Self {
            host: "127.0.0.1".to_owned(),
            port: 8080,
            schemas: root.join("research").join("schemas").join("live"),
            discovery_dir: root.join(".azoth").join("gateway").join("mock_discovery"),
            rep_address: None,
            identity_compare: None,
            identity_secret: None,
            traffic: TrafficConfig::default(),
        }
    }
}
