use crate::control::{self, Owner};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    os::windows::{
        fs::OpenOptionsExt,
        io::{FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::*,
        Security::Cryptography::*,
        System::{Diagnostics::ToolHelp::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::PWSTR,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// One of the clients this manager can run, named A to D.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot(char);
pub const SLOTS: [Slot; 4] = [Slot('A'), Slot('B'), Slot('C'), Slot('D')];
impl Slot {
    pub fn file(self) -> char {
        self.0.to_ascii_lowercase()
    }
}
impl std::fmt::Display for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::str::FromStr for Slot {
    type Err = String;
    fn from_str(text: &str) -> std::result::Result<Self, String> {
        SLOTS
            .into_iter()
            .find(|s| text.eq_ignore_ascii_case(&s.to_string()))
            .ok_or_else(|| format!("Expected client A, B, C or D, got {text}"))
    }
}
const HASH: &str = "97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
pub fn exe() -> Result<PathBuf> {
    let pointer = repo().join(".azoth/private-install.json");
    let root = if let Some(root) = std::env::var_os("AZOTH_PRIVATE_ROOT") {
        PathBuf::from(root)
    } else if pointer.try_exists()? {
        #[derive(Deserialize)]
        struct Install {
            root: PathBuf,
        }
        serde_json::from_slice::<Install>(&fs::read(pointer)?)?.root
    } else {
        repo().join("private-client")
    };
    let path = root.join("runtime/Bin64/NewWorld.exe").canonicalize()?;
    if !path.ends_with("runtime/Bin64/NewWorld.exe") {
        return Err("Unexpected private client path".into());
    }
    Ok(path)
}

fn launch_path(path: &Path) -> Result<PathBuf> {
    use std::path::{Component, Prefix};
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err("Expected absolute private path".into());
    };
    let Prefix::VerbatimDisk(letter) = prefix.kind() else {
        return Err("Expected local private installation".into());
    };
    let mut ordinary = PathBuf::from(format!("{}:", char::from(letter)));
    ordinary.push(parts.as_path());
    if ordinary.canonicalize()? != path {
        return Err("Private path changed during normalization".into());
    }
    Ok(ordinary)
}

fn check_assets(bin: &Path) -> Result<usize> {
    let runtime = bin.parent().ok_or("Missing runtime")?;
    let list = fs::read_to_string(runtime.join("PaksList.lst"))?;
    let mut count = 0;
    for entry in list.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let path = Path::new(entry);
        if !path.starts_with("Assets")
            || !path
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            || path.extension() != Some("pak".as_ref())
        {
            return Err("Unexpected entry in PaksList.lst".into());
        }
        let info = runtime
            .join(path)
            .metadata()
            .map_err(|e| format!("{entry}: {e}"))?;
        if !info.is_file() || info.len() == 0 {
            return Err(format!("Missing or empty: {entry}").into());
        }
        count += 1;
    }
    if count == 0 {
        return Err("Empty PaksList.lst".into());
    }
    Ok(count)
}

#[test]
fn game_path_is_ordinary_and_resolves_to_same_file() -> Result<()> {
    let original = std::env::current_exe()?.canonicalize()?;
    let path = launch_path(&original)?;
    assert!(!path.starts_with(r"\\?\"));
    assert_eq!(path.canonicalize()?, original);
    Ok(())
}
fn check(path: &Path) -> Result<fs::File> {
    let mut file = fs::OpenOptions::new().read(true).share_mode(1).open(path)?;
    let mut hash = [0; 32];
    let mut data = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut data)?;
    // SAFETY: CNG accepts these slices and the predefined SHA-256 provider on Windows 11.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &data, &mut hash).ok()? }
    let digest: String = hash.iter().map(|b| format!("{b:02X}")).collect();
    if digest != HASH {
        return Err("Unrecognized private build".into());
    }
    check_assets(path.parent().ok_or("Missing Bin64")?)?;
    Ok(file)
}

pub fn doctor() -> Result<String> {
    let path = exe()?;
    check(&path)?;
    let path = launch_path(&path)?;
    Ok(format!("Build 1.460 verified · {}", path.display()))
}

pub fn sessions() -> PathBuf {
    // Tests point this at a scratch folder.
    std::env::var_os("EFM_SESSIONS").map_or_else(
        || {
            let path = repo().join(".azoth/sessions");
            // Without `..`, so people and agents can use the paths as printed.
            std::path::absolute(&path).unwrap_or(path)
        },
        PathBuf::from,
    )
}
#[derive(Serialize, Deserialize)]
struct Identity {
    pid: u32,
    created: u64,
    #[serde(default)]
    desktop: u64,
    #[serde(default)]
    manual: bool,
}
fn identity(handle: HANDLE, pid: u32) -> Result<Identity> {
    let (mut created, mut exit, mut kernel, mut user) = Default::default();
    // SAFETY: caller keeps the process handle alive and all FILETIME outputs are distinct.
    unsafe { GetProcessTimes(handle, &mut created, &mut exit, &mut kernel, &mut user)? }
    Ok(Identity {
        desktop: 0,
        manual: false,
        pid,
        created: u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime),
    })
}
fn anti_cheat_absent() -> Result<()> {
    // SAFETY: snapshot is owned until enumeration finishes; entry size is initialized.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let _owner = OwnedHandle::from_raw_handle(snapshot.0);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        Process32FirstW(snapshot, &mut entry)?;
        loop {
            let name = String::from_utf16_lossy(
                &entry.szExeFile[..entry
                    .szExeFile
                    .iter()
                    .position(|v| *v == 0)
                    .unwrap_or(entry.szExeFile.len())],
            )
            .to_ascii_lowercase();
            if name.starts_with("easyanticheat") {
                return Err("Easy Anti-Cheat is running. Close the retail game first".into());
            }
            if let Err(e) = Process32NextW(snapshot, &mut entry) {
                if e.code() == ERROR_NO_MORE_FILES.to_hresult() {
                    break;
                }
                return Err(e.into());
            }
        }
    }
    Ok(())
}

const KEEP_CAPTURES_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Deletes captures by the time in their name. Logs and anything else in the folder stay.
fn remove_old_captures(run: &Path, now: u64) -> Result<()> {
    for entry in fs::read_dir(run)? {
        let path = entry?.path();
        let taken = path
            .file_stem()
            .and_then(|name| name.to_str())
            .and_then(|name| name.parse::<u64>().ok());
        if path.extension().is_some_and(|e| e == "png")
            && taken.is_some_and(|at| at.saturating_add(KEEP_CAPTURES_MS) < now)
        {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}
pub fn start(slot: Slot, owner: Owner) -> Result<String> {
    let base = sessions();
    fs::create_dir_all(&base)?;
    let lock = fs::File::create(base.join("manager.lock"))?;
    lock.lock()?;
    if pid(slot).is_ok() {
        return Err(format!("Client {slot} is already running").into());
    }
    let path = exe()?;
    let _verified = check(&path)?;
    let path = launch_path(&path)?;
    let bin = path.parent().ok_or("Bin64 not found")?;
    if !bin.join("steam_api64.dll").is_file() || !bin.join("../bootstrap.cfg").is_file() {
        return Err("Private installation incomplete".into());
    }
    anti_cheat_absent()?;
    let before = serde_json::to_vec(&crate::profile::inspect()?)?;
    let file = slot.file();
    let temp = base.join(format!("temp-{file}"));
    fs::create_dir_all(&temp)?;
    if let Ok(run) = last_run(slot) {
        // Nothing to archive on the first launch.
        let _ = fs::rename(game_log(slot), run.join("Game.log"));
    }
    for (_, _, run) in runs()? {
        // A picture that is open somewhere is no reason not to launch.
        let _ = remove_old_captures(&run, control::now_ms());
    }
    let next = base.join(format!("client-{file}.next"));
    let mut current = fs::File::create(&next)?;
    let record = |id: &Identity| {
        current.write_all(&serde_json::to_vec(id)?)?;
        drop(current);
        let run = run_dir(slot, id);
        fs::create_dir(&run)?;
        let session = base.join(format!("client-{file}.json"));
        fs::rename(&next, &session)?;
        fs::copy(session, run.join("manifest.json"))?;
        fs::write(run.join("profile-before.json"), before)?;
        control::set(slot, owner)
    };
    let id = if owner == Owner::Manual {
        desktop::launch_manual(&path, &temp, record)?
    } else {
        desktop::launch(slot, &path, &temp, record)?
    };
    control::log(slot, &format!("Launched, PID {}", id.pid))?;
    Ok(format!("Client {slot} launched, PID {}", id.pid))
}

pub fn game_log(slot: Slot) -> PathBuf {
    sessions().join(format!("temp-{}/Game.log", slot.file()))
}

fn run_dir(slot: Slot, id: &Identity) -> PathBuf {
    sessions().join(format!("{}-{}", slot.file(), id.created))
}
fn last_identity(slot: Slot) -> Result<Identity> {
    let file = sessions().join(format!("client-{}.json", slot.file()));
    Ok(serde_json::from_slice(&fs::read(file).map_err(|_| {
        format!("Client {slot} has not been launched")
    })?)?)
}
/// Every recorded run: client, launch time in Unix milliseconds, and folder.
pub fn runs() -> Result<Vec<(Slot, u64, PathBuf)>> {
    let mut runs = Vec::new();
    for entry in fs::read_dir(sessions())? {
        let path = entry?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if let Some((slot, created)) = name.split_once('-')
            && let (Ok(slot), Ok(created)) = (slot.parse(), created.parse())
        {
            runs.push((slot, unix_ms(created), path));
        }
    }
    Ok(runs)
}
pub fn last_run(slot: Slot) -> Result<PathBuf> {
    Ok(run_dir(slot, &last_identity(slot)?))
}

/// The live process of `slot`, checked against PID reuse and its executable path.
/// Holding the returned handle keeps the PID from being reused.
fn process(slot: Slot) -> Result<(Identity, HANDLE, OwnedHandle)> {
    let id = last_identity(slot)?;
    let expired = || format!("Client {slot} is not running");
    // SAFETY: the handle is owned by the returned guard and outputs are sized buffers.
    unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        let handle = OpenProcess(access, false, id.pid).map_err(|_| expired())?;
        let owner = OwnedHandle::from_raw_handle(handle.0);
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        )
        .map_err(|_| expired())?;
        if WaitForSingleObject(handle, 0) != WAIT_TIMEOUT
            || identity(handle, id.pid)?.created != id.created
            || PathBuf::from(String::from_utf16(&path[..len as usize])?).canonicalize()? != exe()?
        {
            return Err(expired().into());
        }
        Ok((id, handle, owner))
    }
}
pub fn pid(slot: Slot) -> Result<u32> {
    Ok(process(slot)?.0.pid)
}
/// PID, launch time in Unix milliseconds, and run folder of a live client.
pub fn running(slot: Slot) -> Result<(u32, u64, PathBuf)> {
    let (id, _, _owner) = process(slot)?;
    Ok((id.pid, unix_ms(id.created), run_dir(slot, &id)))
}
/// Windows counts 100 ns steps since 1601.
pub fn unix_ms(filetime: u64) -> u64 {
    (filetime / 10_000).saturating_sub(11_644_473_600_000)
}
pub fn window<T>(slot: Slot, action: impl FnOnce(HWND, PathBuf, u32) -> Result<T>) -> Result<T> {
    let (id, _, _owner) = process(slot)?;
    desktop::window(&id, slot, |hwnd| action(hwnd, run_dir(slot, &id), id.pid))
}

/// Blocks while the user plays on the client's own desktop. Leaving frees the client for the
/// agents, unless the user chose to keep it.
pub fn take_over(slot: Slot, limit: Option<std::time::Duration>) -> Result<()> {
    let (id, handle, _owner) = process(slot)?;
    if id.manual {
        return Err("This client is already on your desktop".into());
    }
    control::set(slot, Owner::Human)?;
    // A running AI key press notices the change and releases its key within this time.
    std::thread::sleep(std::time::Duration::from_millis(60));
    window(slot, |hwnd, _, pid| {
        crate::raw::Channel::open(hwnd, pid)?.release_cursor()
    })?;
    if desktop::visit(&id, slot, handle, limit)? {
        control::log(slot, "Human left but keeps the client. Agents stay blocked")
    } else {
        control::log(slot, "Human left the client")?;
        control::set(slot, Owner::Ai)
    }
}

pub fn close(slot: Slot) -> Result<String> {
    window(slot, |hwnd, _, _| {
        // SAFETY: window() verified the process and its creation time; WM_CLOSE has no payload.
        unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))? }
        Ok(())
    })?;
    control::log(slot, "Close requested")?;
    Ok(format!("Closing client {slot}"))
}

/// Closes the client, waits until it is gone and launches it again for the same user.
pub fn restart(slot: Slot) -> Result<String> {
    let (id, handle, _owner) = process(slot)?;
    close(slot)?;
    // SAFETY: the handle stays open until this function returns.
    if unsafe { WaitForSingleObject(handle, 60_000) } != WAIT_OBJECT_0 {
        return Err(format!("Client {slot} did not close within a minute").into());
    }
    let owner = if id.manual { Owner::Manual } else { Owner::Ai };
    start(slot, owner)
}

pub use desktop::home;
#[path = "desktop.rs"]
mod desktop;

#[test]
fn only_captures_older_than_a_week_are_deleted() -> Result<()> {
    let run = std::env::temp_dir().join(format!("efm-captures-{}", std::process::id()));
    fs::create_dir_all(&run)?;
    let now = 1_798_045_221_220;
    let old = now - KEEP_CAPTURES_MS - 1;
    let names = [
        format!("{now}.png"),
        format!("{old}.png"),
        format!("{old}.json"),
        "notes.png".into(),
    ];
    for name in &names {
        fs::write(run.join(name), "")?;
    }
    remove_old_captures(&run, now)?;
    let left = names.map(|name| run.join(name).exists());
    fs::remove_dir_all(&run)?;
    assert_eq!(left, [true, false, true, true]);
    Ok(())
}
