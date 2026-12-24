//! Constants carried from the Python capture kit.
//!
//! These are literal values the kit already used: the Steam app id, the
//! channel-config URL and the process names it records as roles.

/// New World's Steam app id.
pub(crate) const STEAM_APP_ID: &str = "1063730";

/// Public channel-config JSON for the Steam build.
pub(crate) const CHANNEL_CONFIG_URL: &str =
    "https://d2c74t4zimux3r.cloudfront.net/STEAM_APP_ID.1063730.json";

/// Process executable names recorded by the watcher, mapped to a role.
pub(crate) const PROCESS_NAMES: &[(&str, &str)] = &[
    ("newworldlauncher.exe", "launcher"),
    ("newworld.exe", "client"),
    ("gamecrashuploader.exe", "crash-uploader"),
    ("easyanticheat_eos.exe", "eac-eos"),
    ("easyanticheat.exe", "eac"),
    ("start_protected_game.exe", "eac-start"),
    ("steam.exe", "steam"),
];

/// Process role for an executable name, ignoring ASCII case.
#[must_use]
pub(crate) fn process_role(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    PROCESS_NAMES
        .iter()
        .find_map(|(exe, role)| (*exe == lower).then_some(*role))
}
