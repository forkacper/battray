//! battray: a lightweight Windows tray app that shows the battery level of
//! wireless peripherals (mice, keyboards, gamepads).

#![windows_subsystem = "windows"]

#[cfg(not(windows))]
compile_error!("battray only supports Windows");

mod config;
mod devices;
mod devnode;
mod hid;
mod history;
mod icon;
mod json;
mod logger;
mod text;
mod theme;
mod tray;
mod update;
mod util;
mod window;
mod worker;

use std::io::Write as _;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

const INSTANCE_MUTEX: &str = "Local\\battray-single-instance";

fn main() {
    if std::env::args().skip(1).any(|a| a == "--version") {
        print_version();
        return;
    }
    if std::env::args().skip(1).any(|a| a == "--json") {
        print_json();
        return;
    }
    let in_tray = std::env::args().skip(1).any(|a| a == config::TRAY_FLAG);
    let name = util::wide(INSTANCE_MUTEX);
    // SAFETY: `name` is null-terminated. The mutex handle is intentionally kept open
    // for the lifetime of the process.
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    // SAFETY: reads the calling thread's last error code right after CreateMutexW.
    if !mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !in_tray {
            tray::activate_running_instance();
        }
        return;
    }
    // SAFETY: called once at start-up, before any window exists. Crisp icons at any scale.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    theme::allow_dark_menus();

    let data_dir = config::data_dir();
    logger::init(&data_dir.join("battray.log"));
    log!("battray {} starting", env!("CARGO_PKG_VERSION"));
    let cfg = config::Config::load(&data_dir.join("config.ini"));
    std::process::exit(tray::run(cfg, data_dir, !in_tray));
}

/// Prints the version to the console that started battray, if any, and returns, so
/// scripts and package managers can check the installed version.
fn print_version() {
    // SAFETY: attaching to the parent's console has no preconditions; it fails
    // harmlessly when there is none or output is already redirected.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    // Without a console the write fails, and there is nobody to tell.
    let _ = writeln!(std::io::stdout(), "battray {}", env!("CARGO_PKG_VERSION"));
}

/// Prints the devices as JSON. A running battray already keeps `devices.json` up to
/// date, so that is printed as is; otherwise the devices are polled once.
fn print_json() {
    // SAFETY: as in `print_version`.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let data_dir = config::data_dir();
    let name = util::wide(INSTANCE_MUTEX);
    // SAFETY: `name` is null-terminated; the handle is closed right away.
    let running = unsafe {
        let mutex = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        !mutex.is_null() && CloseHandle(mutex) != 0
    };
    let saved = running
        .then(|| std::fs::read_to_string(data_dir.join("devices.json")).ok())
        .flatten();
    let text = saved.unwrap_or_else(|| json::render(&worker::poll_once(&data_dir), history::now()));
    // Without a console or pipe the write fails, and there is nobody to tell.
    let _ = write!(std::io::stdout(), "{text}");
}
