//! Light and dark colours for the settings window, following the Windows app mode
//! (Settings > Personalisation > Colours).

use std::ptr;

use windows_sys::Win32::Foundation::{COLORREF, ERROR_SUCCESS, HWND};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    COLOR_GRAYTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::core::w;

use crate::icon::{self, Rgb};

/// Colours of the settings window, as COLORREF (0x00BBGGRR).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub background: COLORREF,
    /// Background of the list, the chart and edit boxes.
    pub field: COLORREF,
    pub text: COLORREF,
    pub muted: COLORREF,
    pub grid: COLORREF,
}

impl Palette {
    /// The palette for the current Windows app mode.
    pub fn current() -> Self {
        if apps_use_dark_mode() {
            Self {
                dark: true,
                background: 0x0020_2020,
                field: 0x002B_2B2B,
                text: 0x00F0_F0F0,
                muted: 0x009A_9A9A,
                grid: 0x0040_4040,
            }
        } else {
            // SAFETY: plain colour queries.
            unsafe {
                let window = GetSysColor(COLOR_WINDOW);
                Self {
                    dark: false,
                    background: window,
                    field: window,
                    text: GetSysColor(COLOR_WINDOWTEXT),
                    muted: GetSysColor(COLOR_GRAYTEXT),
                    grid: 0x00E0_E0E0,
                }
            }
        }
    }

    /// A battery status colour, darkened on a light background and lightened on a
    /// dark one so it stays readable.
    pub fn level(&self, rgb: Rgb) -> COLORREF {
        let rgb = match (rgb, self.dark) {
            (icon::GREEN, false) => 0x1A8F3C,
            (icon::AMBER, false) => 0xB86E00,
            (icon::RED, false) => 0xD01F1F,
            (icon::BLUE, false) => 0x0A6ED1,
            (icon::GREEN, true) => 0x4CC76A,
            (icon::AMBER, true) => 0xF0A732,
            (icon::RED, true) => 0xFF6B6B,
            (icon::BLUE, true) => 0x4FA8FF,
            (_, false) => 0x808080,
            (_, true) => 0x9A9A9A,
        };
        ((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF)
    }
}

/// Whether Windows apps are set to dark mode. Older Windows without the setting is light.
fn apps_use_dark_mode() -> bool {
    let mut value: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: strings are static and null-terminated; `value` and `size` describe a
    // writable DWORD.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    status == ERROR_SUCCESS && value == 0
}

/// Gives a window the dark or light title bar.
pub fn set_title_bar(hwnd: HWND, dark: bool) {
    let value = i32::from(dark);
    // SAFETY: `value` is a BOOL that lives for the call; older Windows rejects the
    // attribute and keeps the light title bar.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const value).cast(),
            size_of::<i32>() as u32,
        )
    };
}

/// Lets menus follow the app mode. Windows has no public API for this, so this calls
/// uxtheme's SetPreferredAppMode (ordinal 135) with AllowDark, which every Windows
/// version that has the ordinal accepts. Without it, menus stay light.
pub fn allow_dark_menus() {
    const ALLOW_DARK: i32 = 1;
    // SAFETY: uxtheme.dll is a system library; the module stays loaded for the process.
    let uxtheme = unsafe { LoadLibraryW(w!("uxtheme.dll")) };
    if uxtheme.is_null() {
        return;
    }
    // SAFETY: an ordinal in place of a name is allowed by GetProcAddress.
    let Some(proc) = (unsafe { GetProcAddress(uxtheme, 135 as _) }) else {
        return;
    };
    // SAFETY: ordinal 135 takes one 32-bit integer and returns one.
    unsafe {
        let set_preferred_app_mode = std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            unsafe extern "system" fn(i32) -> i32,
        >(proc);
        set_preferred_app_mode(ALLOW_DARK);
    }
}
