//! Device support. Every vendor protocol lives in its own module and implements [`Provider`].
//!
//! To add a device family: create a module, implement [`Provider`] for it and
//! register it in [`providers`].

mod bluetooth;
mod corsair;
mod hid_battery;
mod hyperx;
mod keychron;
mod logitech;
mod playstation;
mod razer;
mod steelseries;
mod xinput;

use std::path::Path;

use crate::hid::DeviceInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Mouse,
    Keyboard,
    Gamepad,
    Headset,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeState {
    Discharging,
    Charging,
    Full,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// 0–100. Some devices only report coarse steps, so this can be an estimate.
    pub percent: u8,
    pub charging: ChargeState,
}

/// One device as seen during a poll.
#[derive(Debug, Clone)]
pub struct Reading {
    /// Stable identifier, used to remember settings and the last known level.
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    /// `None` when the device is known (e.g. paired to a receiver) but did not answer,
    /// typically because it is asleep or switched off.
    pub battery: Option<Battery>,
}

/// A device family that knows how to find its devices and read their battery.
pub trait Provider: Send {
    /// Short name used in logs and diagnostics.
    fn name(&self) -> &'static str;

    /// Appends a reading for every supported device currently present.
    /// `hid` is the HID collection list enumerated once per poll for all providers.
    fn poll(&mut self, hid: &[DeviceInfo], out: &mut Vec<Reading>);
}

/// All built-in providers, in display order. `state_dir` is where providers may keep
/// small files that must survive a restart.
pub fn providers(state_dir: &Path) -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(logitech::Logitech::default()),
        Box::new(razer::Razer::default()),
        Box::new(steelseries::SteelSeries::default()),
        Box::new(corsair::Corsair::default()),
        Box::new(hyperx::HyperX::default()),
        Box::new(keychron::Keychron::new(state_dir.join("keychron.tsv"))),
        Box::new(playstation::PlayStation::default()),
        Box::new(xinput::XInput),
        Box::new(bluetooth::Bluetooth),
        Box::new(hid_battery::HidBattery::default()),
    ]
}
