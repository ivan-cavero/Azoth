use crate::control::{self, Owner};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fmt::Write as _,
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
        Foundation::{
            ERROR_MORE_DATA, ERROR_NO_MORE_FILES, HANDLE, HWND, LPARAM, RECT, WAIT_OBJECT_0,
            WAIT_TIMEOUT, WPARAM,
        },
        Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
        System::Services::{
            CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW,
            OpenSCManagerW, SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_ENUMERATE_SERVICE,
            SERVICE_ACTIVE, SERVICE_DRIVER, SERVICE_WIN32,
        },
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Threading::{
                BELOW_NORMAL_PRIORITY_CLASS, CREATE_DEFAULT_ERROR_MODE, CREATE_SUSPENDED,
                CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
                EXTENDED_STARTUPINFO_PRESENT, GetCurrentThreadId, GetProcessTimes,
                InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
                ResumeThread, STARTF_USESHOWWINDOW, STARTUPINFOEXW, STARTUPINFOW, SetPriorityClass,
                TerminateProcess, UpdateProcThreadAttribute, WaitForInputIdle, WaitForSingleObject,
            },
        },
        UI::WindowsAndMessaging::{
            GetClientRect, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
            SW_SHOWNOACTIVATE, WINSTA_ALL_ACCESS, WINSTA_WRITEATTRIBUTES, WM_CLOSE,
        },
    },
    core::{PCWSTR, PWSTR},
};

pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// One of the clients this manager can run, named A to D.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Slot(char);
pub(crate) const SLOTS: [Slot; 4] = [Slot('A'), Slot('B'), Slot('C'), Slot('D')];
impl Slot {
    pub(crate) fn file(self) -> char {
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
pub(crate) const HASH: &str = "97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C";

pub(crate) fn repo() -> PathBuf {
    // Tests point this at a scratch folder with services of their own.
    let path = std::env::var_os("EFM_REPO").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    );
    std::path::absolute(&path).unwrap_or(path)
}
const LOCATION_HELP: &str = "the private client's location is not set: write \
    {\"root\": \"<folder>\", \"source\": \"<Steam New World folder>\"} to \
    .azoth/private-install.json, or set AZOTH_PRIVATE_ROOT";

/// `.azoth/private-install.json`.
#[derive(Default, Deserialize)]
struct Install {
    root: Option<PathBuf>,
    source: Option<PathBuf>,
}

fn install() -> Result<Install> {
    let pointer = repo().join(".azoth/private-install.json");
    if !pointer.try_exists()? {
        return Ok(Install::default());
    }
    Ok(serde_json::from_slice(&fs::read(&pointer)?)
        .map_err(|e| format!("{}: {e}", pointer.display()))?)
}

/// The environment wins over the pointer file, and blank means not set.
/// A relative folder is relative to the repository.
fn choose(env: Option<OsString>, pointer: Option<PathBuf>) -> Option<PathBuf> {
    [env.map(PathBuf::from), pointer]
        .into_iter()
        .flatten()
        .find(|path| !path.to_string_lossy().trim().is_empty())
        .map(|path| repo().join(path))
}

/// The private client's folder.
pub(crate) fn private_root() -> Result<PathBuf> {
    let root = choose(std::env::var_os("AZOTH_PRIVATE_ROOT"), install()?.root);
    Ok(root.ok_or(LOCATION_HELP)?)
}

/// The official install, which is only read.
pub(crate) fn source() -> Result<PathBuf> {
    let source = choose(std::env::var_os("AZOTH_GAME_INSTALL"), install()?.source);
    Ok(source.ok_or(
        "the official install is not set: add \"source\" to .azoth/private-install.json, \
         or set AZOTH_GAME_INSTALL",
    )?)
}

pub(crate) fn exe() -> Result<PathBuf> {
    let root = private_root()?;
    let expected = root.join("runtime/Bin64/NewWorld.exe");
    let path = expected
        .canonicalize()
        .map_err(|_| format!("no runtime/Bin64/NewWorld.exe under {}", root.display()))?;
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
fn a_folder_comes_from_the_environment_or_the_pointer() {
    let pointer = || Some(PathBuf::from("D:/from-pointer"));
    let env = choose(Some("D:/from-env".into()), pointer());
    assert_eq!(env.as_deref(), Some(Path::new("D:/from-env")));
    let file = choose(Some("  ".into()), pointer());
    assert_eq!(file.as_deref(), Some(Path::new("D:/from-pointer")));
    assert_eq!(choose(Some("rel".into()), None), Some(repo().join("rel")));
    assert_eq!(choose(None, Some(PathBuf::new())), None);
}
#[test]
fn easy_anti_cheat_can_be_looked_for() {
    // Either it is absent or it is named: never "Windows did not answer".
    if let Err(e) = no_anti_cheat() {
        assert!(e.to_string().contains("is running"), "{e}");
    }
}
#[test]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
fn game_path_is_ordinary_and_resolves_to_same_file() -> Result<()> {
    let original = std::env::current_exe()?.canonicalize()?;
    let path = launch_path(&original)?;
    assert!(!path.starts_with(r"\\?\"));
    assert_eq!(path.canonicalize()?, original);
    Ok(())
}
/// SHA-256 as uppercase hex.
pub(crate) fn digest(data: &[u8]) -> Result<String> {
    let mut hash = [0; 32];
    // SAFETY: CNG accepts these slices and the predefined SHA-256 provider on Windows 11.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash).ok()? }
    let mut digest = String::with_capacity(hash.len() * 2);
    for byte in hash {
        write!(digest, "{byte:02X}")?;
    }
    Ok(digest)
}
fn check(path: &Path) -> Result<fs::File> {
    let mut file = fs::OpenOptions::new().read(true).share_mode(1).open(path)?;
    let mut data = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut data)?;
    if digest(&data)? != HASH {
        return Err("Unrecognized private build".into());
    }
    check_assets(path.parent().ok_or("Missing Bin64")?)?;
    Ok(file)
}
/// SHA-256 as uppercase hex, the form the launcher records.
pub(crate) fn sha256(path: &Path) -> Result<String> {
    digest(&fs::read(path)?)
}

pub(crate) fn doctor() -> Result<String> {
    let path = exe()?;
    check(&path)?;
    let path = launch_path(&path)?;
    Ok(format!("Build 1.460 verified · {}", path.display()))
}

pub(crate) fn sessions() -> PathBuf {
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
    unsafe {
        GetProcessTimes(
            handle,
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )?;
    }
    Ok(Identity {
        desktop: 0,
        manual: false,
        pid,
        created: u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime),
    })
}
/// Every process: PID and executable name.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn processes() -> Result<Vec<(u32, String)>> {
    let mut all = Vec::new();
    // SAFETY: snapshot is owned until enumeration finishes; entry size is initialized.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let _owner = OwnedHandle::from_raw_handle(snapshot.0);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        Process32FirstW(snapshot, &raw mut entry)?;
        loop {
            let name = entry
                .szExeFile
                .split(|v| *v == 0)
                .next()
                .unwrap_or_default();
            all.push((entry.th32ProcessID, String::from_utf16_lossy(name)));
            if let Err(e) = Process32NextW(snapshot, &raw mut entry) {
                if e.code() == ERROR_NO_MORE_FILES.to_hresult() {
                    return Ok(all);
                }
                return Err(e.into());
            }
        }
    }
}

/// The executable of an open process.
fn image(handle: HANDLE) -> Result<PathBuf> {
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    // SAFETY: the caller keeps the handle open and the output is a sized buffer.
    unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut len,
        )?;
    }
    Ok(PathBuf::from(String::from_utf16(&path[..len as usize])?).canonicalize()?)
}

/// The executable of the process `pid`, or `None` when it ended or is not ours to read.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "the handle is wrapped in its owner where it is opened"
)]
pub(crate) fn image_of(pid: u32) -> Option<PathBuf> {
    // SAFETY: the handle is owned by the guard until the query ends.
    let (handle, _owner) = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        (handle, OwnedHandle::from_raw_handle(handle.0))
    };
    image(handle).ok()
}

fn anti_cheat_absent() -> Result<()> {
    let running =
        |(_, name): &(u32, String)| name.to_ascii_lowercase().starts_with("easyanticheat");
    if processes()?.iter().any(running) {
        return Err("Easy Anti-Cheat is running. Close the retail game first".into());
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
/// Held while a client is launched and while the services change, so neither happens under the
/// other.
pub(crate) fn exclusive() -> Result<fs::File> {
    fs::create_dir_all(sessions())?;
    let lock = fs::File::create(sessions().join("manager.lock"))?;
    lock.lock()?;
    Ok(lock)
}

pub(crate) fn start(slot: Slot, owner: Owner) -> Result<String> {
    let base = sessions();
    let _lock = exclusive()?;
    if pid(slot).is_ok() {
        return Err(format!("Client {slot} is already running").into());
    }
    let gateway = crate::services::report()?
        .services
        .into_iter()
        .find(|status| status.service == crate::services::Service::Gateway);
    if !gateway.is_some_and(|status| status.answers) {
        return Err(
            "gateway_down: the gateway is not running on port 8080; run `efm services start` first"
                .into(),
        );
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
    let turns = crate::turn::Turns::new(repo().join(".azoth/gateway/mock_discovery/next-logins"));
    let turn = turns.announce(slot)?;
    let id = match if owner == Owner::Manual {
        desktop::launch_manual(&path, &temp, record)
    } else {
        desktop::launch(slot, &path, &temp, record)
    } {
        Ok(id) => id,
        Err(error) => {
            crate::turn::Turns::withdraw(&turn);
            return Err(error);
        }
    };
    if let Err(error) = control::log(slot, &format!("Launched, PID {}", id.pid)) {
        crate::turn::Turns::withdraw(&turn);
        let _ = close(slot);
        return Err(error);
    }
    if let Err(error) = turns.wait_claimed(slot, &turn) {
        let closing = match close(slot) {
            Ok(_) => "the launched client was closed".to_owned(),
            Err(close_error) => format!("closing the launched client failed: {close_error}"),
        };
        return Err(format!("{error}; {closing}").into());
    }
    Ok(format!("Client {slot} launched, PID {}", id.pid))
}

pub(crate) fn game_log(slot: Slot) -> PathBuf {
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
pub(crate) fn runs() -> Result<Vec<(Slot, u64, PathBuf)>> {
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
pub(crate) fn last_run(slot: Slot) -> Result<PathBuf> {
    Ok(run_dir(slot, &last_identity(slot)?))
}

/// The live process of `slot`, checked against PID reuse and its executable path.
/// Holding the returned handle keeps the PID from being reused.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn process(slot: Slot) -> Result<(Identity, HANDLE, OwnedHandle)> {
    let id = last_identity(slot)?;
    let expired = || format!("Client {slot} is not running");
    // SAFETY: the handle is owned by the returned guard and outputs are sized buffers.
    unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        let handle = OpenProcess(access, false, id.pid).map_err(|_| expired())?;
        let owner = OwnedHandle::from_raw_handle(handle.0);
        if WaitForSingleObject(handle, 0) != WAIT_TIMEOUT
            || identity(handle, id.pid)?.created != id.created
            || image(handle).map_err(|_| expired())? != exe()?
        {
            return Err(expired().into());
        }
        Ok((id, handle, owner))
    }
}
/// The creation time of the process `pid`, when it is still running.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "each handle is wrapped in its owner where it is opened"
)]
pub(crate) fn running_since(pid: u32) -> Option<u64> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    // SAFETY: the handle is owned by the guard until both queries end.
    let (handle, _owner) = unsafe {
        let handle = OpenProcess(access, false, pid).ok()?;
        (handle, OwnedHandle::from_raw_handle(handle.0))
    };
    // SAFETY: a zero wait on the open handle only reads its state.
    if unsafe { WaitForSingleObject(handle, 0) } != WAIT_TIMEOUT {
        return None;
    }
    Some(identity(handle, pid).ok()?.created)
}

/// For attaching to a client: refuses unless Easy Anti-Cheat is known to be absent, as a
/// process and as a running service or driver.
pub(crate) fn no_anti_cheat() -> Result<()> {
    anti_cheat_absent()
        .and_then(|()| anti_cheat_services_absent())
        .map_err(|e| {
            format!("Not starting a probe: Easy Anti-Cheat must be confirmed absent. {e}").into()
        })
}

fn anti_cheat_services_absent() -> Result<()> {
    struct Manager(SC_HANDLE);
    impl Drop for Manager {
        fn drop(&mut self) {
            // SAFETY: opened below and closed only here.
            let _ = unsafe { CloseServiceHandle(self.0) };
        }
    }
    // SAFETY: the local machine's database, opened only to list it.
    let manager = Manager(unsafe {
        OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ENUMERATE_SERVICE)?
    });
    let list = |buffer: Option<&mut [u8]>, needed: &mut u32, count: &mut u32| {
        // SAFETY: the manager is open and every output is a live local.
        unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32 | SERVICE_DRIVER,
                SERVICE_ACTIVE,
                buffer,
                needed,
                count,
                None,
                PCWSTR::null(),
            )
        }
    };
    let (mut needed, mut count) = (0, 0);
    match list(None, &mut needed, &mut count) {
        Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() => {}
        other => return Err(format!("Windows did not list its services: {other:?}").into()),
    }
    // Room for services that start between the two calls, aligned for the records.
    let mut words = vec![0u64; needed as usize / 8 + 8192];
    // SAFETY: the same allocation seen as bytes, for the length it has.
    let bytes =
        unsafe { std::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), words.len() * 8) };
    list(Some(bytes), &mut needed, &mut count)?;
    // SAFETY: Windows wrote `count` records at the start of the aligned buffer.
    let services = unsafe {
        std::slice::from_raw_parts(
            words.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
            count as usize,
        )
    };
    for service in services {
        // SAFETY: the name is terminated and lives in `words`.
        let name = unsafe { service.lpServiceName.to_string()? };
        if name.to_ascii_lowercase().starts_with("easyanticheat") {
            return Err(format!("The service {name} is running").into());
        }
    }
    Ok(())
}

pub(crate) fn pid(slot: Slot) -> Result<u32> {
    Ok(process(slot)?.0.pid)
}
/// PID, launch time in Unix milliseconds, and run folder of a live client.
pub(crate) fn running(slot: Slot) -> Result<(u32, u64, PathBuf)> {
    let (id, _, _owner) = process(slot)?;
    Ok((id.pid, unix_ms(id.created), run_dir(slot, &id)))
}
/// Windows counts 100 ns steps since 1601.
pub(crate) fn unix_ms(filetime: u64) -> u64 {
    (filetime / 10_000).saturating_sub(11_644_473_600_000)
}
pub(crate) fn window<T>(
    slot: Slot,
    action: impl FnOnce(HWND, PathBuf, u32) -> Result<T>,
) -> Result<T> {
    let (id, _, _owner) = process(slot)?;
    desktop::window(&id, slot, |hwnd| action(hwnd, run_dir(slot, &id), id.pid))
}

/// Blocks while the user plays on the client's own desktop. Leaving frees the client for the
/// agents, unless the user chose to keep it.
pub(crate) fn take_over(slot: Slot, limit: Option<std::time::Duration>) -> Result<()> {
    let (id, handle, _owner) = process(slot)?;
    if id.manual {
        return Err("This client is already on your desktop".into());
    }
    control::set(slot, Owner::Human)?;
    if let Some(probe) = control::probe(slot) {
        let note = format!("Probe {} stays attached (PID {})", probe.label, probe.pid);
        control::log(slot, &note)?;
        eprintln!("{note}");
    }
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

/// How long to wait for a real client exit before skipping the worldd close order.
const EXIT_CONFIRM_LIMIT_MS: u32 = 10_000;

#[derive(Debug, PartialEq, Eq)]
enum SessionClose {
    /// The client was still running at the deadline: worldd must keep its session.
    NotExited,
    /// Worldd removed the exact generation after the process exit was confirmed.
    Closed,
    /// Worldd rejected the generation (stale, duplicate, foreign or ambiguous).
    Rejected(String),
    /// The worldd control channel was unavailable or gave no valid answer.
    Unconfirmed,
}

fn wait_for_exit(handle: HANDLE, timeout_ms: u32) -> bool {
    // SAFETY: this is the open PROCESS_SYNCHRONIZE handle of the verified client process.
    unsafe { WaitForSingleObject(handle, timeout_ms) == WAIT_OBJECT_0 }
}

fn finish_close(
    handle: HANDLE,
    session: crate::world_control::Session,
    timeout_ms: u32,
    close: impl FnOnce(crate::world_control::Session) -> Option<crate::world_control::CloseOutcome>,
) -> SessionClose {
    if !wait_for_exit(handle, timeout_ms) {
        return SessionClose::NotExited;
    }
    match close(session) {
        Some(crate::world_control::CloseOutcome::Closed) => SessionClose::Closed,
        Some(crate::world_control::CloseOutcome::Rejected(reason)) => {
            SessionClose::Rejected(reason)
        }
        None => SessionClose::Unconfirmed,
    }
}

#[test]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
fn world_close_is_sent_only_after_confirmed_process_exit() -> Result<()> {
    use std::os::windows::io::AsRawHandle;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let name = crate::world_control::test_name("exit-confirmed");
    let server = crate::world_control::spawn_reply_server(&name, |request| {
        let fields: Vec<&str> = request.split(' ').collect();
        assert_eq!(&fields[..4], ["close", fields[1], "55", "7"]);
        format!("close {} closed 7", fields[1])
    });
    // A real child process that exits after about a second, not a real game client.
    let mut child = Command::new("cmd")
        .args(["/C", "ping -n 2 127.0.0.1 > nul"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    let outcome = finish_close(
        HANDLE(child.as_raw_handle()),
        crate::world_control::Session {
            instance: 55,
            generation: 7,
        },
        10_000,
        |session| crate::world_control::close_session_at(&name, session),
    );
    let waited = started.elapsed();
    let _ = child.wait();
    server.join().expect("fake worldd");
    assert_eq!(outcome, SessionClose::Closed);
    assert!(
        waited >= Duration::from_millis(200),
        "close was not delayed for the real exit: {waited:?}"
    );
    Ok(())
}

#[test]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
fn world_close_is_skipped_without_confirmed_exit() -> Result<()> {
    use std::os::windows::io::AsRawHandle;
    use std::process::{Command, Stdio};

    let mut child = Command::new("cmd")
        .args(["/C", "ping -n 5 127.0.0.1 > nul"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let mut sent = false;
    let outcome = finish_close(
        HANDLE(child.as_raw_handle()),
        crate::world_control::Session {
            instance: 55,
            generation: 7,
        },
        50,
        |_| {
            sent = true;
            None
        },
    );
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(outcome, SessionClose::NotExited);
    assert!(
        !sent,
        "close order must not be sent before real process exit"
    );
    Ok(())
}

pub(crate) fn close(slot: Slot) -> Result<String> {
    // Ending the game under an attached agent can crash it, and ending the probe can too.
    if let Some(probe) = control::probe(slot) {
        return Err(control::probe_running(slot, &probe).into());
    }
    let (id, handle, _owner) = process(slot)?;
    // Associate the worldd session with this exact live process and its current game port
    // before asking the client to close; generation revalidation follows after real exit.
    let session = crate::ports::game_exclusive(id.pid)
        .ok()
        .flatten()
        .and_then(|port| {
            // SAFETY: `handle` is the verified process handle held for the whole close.
            let alive = unsafe { WaitForSingleObject(handle, 0) == WAIT_TIMEOUT };
            let same_port = crate::ports::game_exclusive(id.pid).ok().flatten() == Some(port);
            (alive && same_port)
                .then(|| crate::world_control::session_for_port(port))
                .flatten()
        });
    desktop::window(&id, slot, |hwnd| {
        // SAFETY: process(slot) verified this process image and creation time; handle stays open.
        unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))? }
        Ok(())
    })?;
    control::log(slot, "Close requested")?;
    if let Some(session) = session {
        let outcome = finish_close(
            handle,
            session,
            EXIT_CONFIRM_LIMIT_MS,
            crate::world_control::close_session,
        );
        let event = match outcome {
            SessionClose::Closed => format!(
                "Client exited; world session generation={} closed",
                session.generation
            ),
            SessionClose::Rejected(reason) => {
                format!("Client exited; world session close rejected: {reason}")
            }
            SessionClose::Unconfirmed => {
                String::from("Client exited; world session close not confirmed; timeout fallback")
            }
            SessionClose::NotExited => {
                String::from("Client exit not confirmed; world session close skipped")
            }
        };
        control::log(slot, &event)?;
    }
    Ok(format!("Closing client {slot}"))
}

/// Closes the client, waits until it is gone and launches it again for the same user.
pub(crate) fn restart(slot: Slot) -> Result<String> {
    let (id, handle, _owner) = process(slot)?;
    close(slot)?;
    // SAFETY: the handle stays open until this function returns.
    if unsafe { WaitForSingleObject(handle, 60_000) } != WAIT_OBJECT_0 {
        return Err(format!("Client {slot} did not close within a minute").into());
    }
    let owner = if id.manual { Owner::Manual } else { Owner::Ai };
    start(slot, owner)
}

pub(crate) use desktop::home;
#[path = "desktop.rs"]
mod desktop;

#[test]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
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
