//! Update check: a background thread that asks GitHub for the latest release once a
//! day, and on request downloads its installer, checks it against the published
//! SHA-256 and runs it silently. The installer closes battray, replaces it and starts
//! it again.
//!
//! Only an installation made by `battray-setup.exe` updates itself. A portable or
//! Scoop copy is told about the new version and pointed at the release page.

use std::ffi::c_void;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_REDIRECTS,
    WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
};
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL};

use crate::config;
use crate::log;
use crate::util::wide;

pub const RELEASES_URL: &str = "https://github.com/forkacper/battray/releases";
/// AppId of the installer, see `installer/battray.iss`.
const INSTALLER_APP_ID: &str = "{EF60DE34-F800-4ADF-AC8C-51A27893E9FF}";
const SETUP_NAME: &str = "battray-setup.exe";
/// Arguments for a silent update; `/launch=1` makes the installer start battray again.
const SETUP_ARGS: &str = "/SILENT /SUPPRESSMSGBOXES /NORESTART /launch=1";

/// The first check waits a little, so it does not slow down starting with Windows.
const FIRST_CHECK: Duration = Duration::from_secs(30);
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Larger downloads are refused; the installer is well under 1 MB.
const MAX_DOWNLOAD: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    UpToDate,
    Available(String),
    Downloading(String),
    /// The download or the installer failed; the update can be tried again.
    Failed(String),
    /// The installer is running and is about to close battray.
    Installing,
}

pub enum Command {
    SetEnabled(bool),
    Install,
}

pub type Shared = Arc<Mutex<Status>>;

/// Where the thread reports status changes: a window and the message it understands.
#[derive(Clone, Copy)]
pub struct Notify {
    /// The window handle as an integer, since raw pointers are not `Send`.
    pub hwnd: usize,
    pub msg: u32,
}

pub fn spawn(notify: Notify, shared: Shared, enabled: bool) -> Sender<Command> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("update".to_owned())
        .spawn(move || run(&rx, notify, &shared, enabled))
        .expect("spawning the update thread only fails when the OS is out of resources");
    tx
}

fn run(rx: &Receiver<Command>, notify: Notify, shared: &Shared, mut enabled: bool) {
    let mut next_check = Instant::now() + FIRST_CHECK;
    loop {
        let received = if enabled {
            rx.recv_timeout(next_check.saturating_duration_since(Instant::now()))
        } else {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match received {
            Err(RecvTimeoutError::Timeout) => {
                check(notify, shared);
                next_check = Instant::now() + CHECK_INTERVAL;
            }
            Ok(Command::SetEnabled(on)) => {
                if on && !enabled {
                    next_check = Instant::now();
                }
                enabled = on;
            }
            Ok(Command::Install) => install(notify, shared),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn set_status(notify: Notify, shared: &Shared, status: Status) {
    *shared.lock().unwrap_or_else(PoisonError::into_inner) = status;
    // SAFETY: PostMessageW is thread-safe and tolerates a window that no longer exists.
    unsafe { PostMessageW(notify.hwnd as _, notify.msg, 0, 0) };
}

fn status(shared: &Shared) -> Status {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn check(notify: Notify, shared: &Shared) {
    let latest = match latest_version() {
        Ok(v) => v,
        Err(e) => {
            log!("update check failed: {e}");
            return;
        }
    };
    let newer = is_newer(&latest, env!("CARGO_PKG_VERSION"));
    log!("update check: latest release is {latest}");
    // A download in progress or a failed one keeps its status until the user acts.
    if matches!(status(shared), Status::UpToDate | Status::Available(_)) {
        let status = if newer {
            Status::Available(latest)
        } else {
            Status::UpToDate
        };
        set_status(notify, shared, status);
    }
}

fn install(notify: Notify, shared: &Shared) {
    let (Status::Available(version) | Status::Failed(version)) = status(shared) else {
        return;
    };
    set_status(notify, shared, Status::Downloading(version.clone()));
    let result = download_setup(&version).and_then(|path| {
        log!("update: running {}", path.display());
        run_setup(&path)
    });
    match result {
        Ok(()) => set_status(notify, shared, Status::Installing),
        Err(e) => {
            log!("update to {version} failed: {e}");
            set_status(notify, shared, Status::Failed(version));
        }
    }
}

/// The version of the latest release, from the redirect of `/releases/latest` to
/// `/releases/tag/vX.Y.Z`. This needs no JSON parsing and no API rate limit.
fn latest_version() -> io::Result<String> {
    let response = get(&format!("{RELEASES_URL}/latest"), false)?;
    let location = response
        .location
        .filter(|_| (300..400).contains(&response.status))
        .ok_or_else(|| http_error(response.status))?;
    let tag = location.rsplit('/').next().unwrap_or_default();
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if parse_version(version).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unexpected release location {location}"),
        ));
    }
    Ok(version.to_owned())
}

/// Downloads the installer of `version` and its `.sha256` file, and saves the
/// installer in the temp directory once the hash matches.
fn download_setup(version: &str) -> io::Result<PathBuf> {
    let url = format!("{RELEASES_URL}/download/v{version}/{SETUP_NAME}");
    let checksum = get(&format!("{url}.sha256"), true)?.ok_body()?;
    let expected = String::from_utf8_lossy(&checksum)
        .split_whitespace()
        .next()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let setup = get(&url, true)?.ok_body()?;
    let actual = hex(&sha256(&setup)?);
    if actual != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("installer hash {actual} does not match the published {expected}"),
        ));
    }
    let path = std::env::temp_dir().join(format!("battray-setup-{version}.exe"));
    std::fs::write(&path, setup)?;
    Ok(path)
}

fn run_setup(path: &Path) -> io::Result<()> {
    let verb = wide("open");
    let file = wide(&path.to_string_lossy());
    let args = wide(SETUP_ARGS);
    // SAFETY: all strings are null-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW reports success with a value above 32.
    if result as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Whether this executable is the one `battray-setup.exe` installed, so it may be
/// replaced by a newer installer.
pub fn is_installed() -> bool {
    let key =
        format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{INSTALLER_APP_ID}_is1");
    let (Some(location), Some(exe)) = (
        config::read_user_string(&key, "InstallLocation"),
        config::exe_path(),
    ) else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    same_dir(&location, &dir.to_string_lossy())
}

fn same_dir(a: &str, b: &str) -> bool {
    a.trim_end_matches('\\')
        .eq_ignore_ascii_case(b.trim_end_matches('\\'))
}

/// `[major, minor, patch]` of a plain `X.Y.Z` version.
fn parse_version(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().ok());
    let parsed = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(parsed)
}

fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

fn sha256(data: &[u8]) -> io::Result<[u8; 32]> {
    let mut hash = [0u8; 32];
    let len =
        u32::try_from(data.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: the SHA-256 pseudo-handle needs no setup; `data` and `hash` are valid for
    // the stated lengths.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            ptr::null(),
            0,
            data.as_ptr(),
            len,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    if status == 0 {
        Ok(hash)
    } else {
        Err(io::Error::other(format!("BCryptHash failed: {status:#X}")))
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

struct Response {
    status: u32,
    location: Option<String>,
    body: Vec<u8>,
}

impl Response {
    fn ok_body(self) -> io::Result<Vec<u8>> {
        if self.status == 200 {
            Ok(self.body)
        } else {
            Err(http_error(self.status))
        }
    }
}

fn http_error(status: u32) -> io::Error {
    io::Error::other(format!("unexpected HTTP status {status}"))
}

/// A WinHTTP handle, closed on drop.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> io::Result<Self> {
        if raw.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by WinHTTP and is closed only here.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check_ok(ok: i32) -> io::Result<()> {
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// An HTTPS GET of `url`. Without `follow_redirects` a redirect is returned as is,
/// with its `Location`.
fn get(url: &str, follow_redirects: bool) -> io::Result<Response> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let agent = wide(concat!("battray/", env!("CARGO_PKG_VERSION")));
    let host = wide(host);
    let path = wide(if path.is_empty() { "/" } else { path });
    let verb = wide("GET");

    // SAFETY: all strings are null-terminated and outlive the calls; every handle is
    // checked before use and closed by `Handle`.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ))?;
        check_ok(WinHttpSetTimeouts(
            session.0, 10_000, 10_000, 10_000, 30_000,
        ))?;
        let connection = Handle::new(WinHttpConnect(
            session.0,
            host.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            verb.as_ptr(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if !follow_redirects {
            let feature = WINHTTP_DISABLE_REDIRECTS;
            check_ok(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&raw const feature).cast(),
                size_of_val(&feature) as u32,
            ))?;
        }
        check_ok(WinHttpSendRequest(
            request.0,
            ptr::null(),
            0,
            ptr::null(),
            0,
            0,
            0,
        ))?;
        check_ok(WinHttpReceiveResponse(request.0, ptr::null_mut()))?;

        let mut status = 0u32;
        let mut size = size_of_val(&status) as u32;
        check_ok(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&raw mut status).cast(),
            &mut size,
            ptr::null_mut(),
        ))?;

        let mut buf = [0u16; 2048];
        let mut size = size_of_val(&buf) as u32;
        let location = (WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_LOCATION,
            ptr::null(),
            buf.as_mut_ptr().cast(),
            &mut size,
            ptr::null_mut(),
        ) != 0)
            .then(|| String::from_utf16_lossy(&buf[..size as usize / 2]));

        let mut body = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            check_ok(WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > MAX_DOWNLOAD {
                return Err(io::Error::other("download too large"));
            }
        }
        Ok(Response {
            status,
            location,
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.5.0", "0.4.3"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.4.3", "0.4.3"));
        assert!(!is_newer("0.4.2", "0.4.3"));
        assert!(!is_newer("0.5", "0.4.3"));
        assert!(!is_newer("0.5.0-beta", "0.4.3"));
    }

    #[test]
    fn hashes_with_sha256() {
        assert_eq!(
            hex(&sha256(b"abc").expect("BCrypt is available")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn compares_install_dirs() {
        assert!(same_dir(
            r"C:\Users\a\AppData\Local\Programs\battray\",
            r"c:\users\a\appdata\local\programs\battray"
        ));
        assert!(!same_dir(
            r"C:\Programs\battray\",
            r"C:\scoop\apps\battray\current"
        ));
    }
}
