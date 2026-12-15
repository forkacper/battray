# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.12.0] - 2026-12-15

### Added

- An option to show the device type (mouse, keyboard, headset or gamepad) as a small
  symbol above the percentage in the tray icon.

## [0.11.0] - 2026-12-08

### Added

- `devices.json` in the data folder, rewritten after every refresh, and `battray --json`,
  which prints it, for widgets and scripts.

## [0.10.0] - 2026-12-07

### Added

- battray and its installer speak Polish, German, French and Spanish besides English,
  following the Windows display language.

## [0.9.0] - 2026-12-06

### Added

- The history chart shows the forecast as a dashed line towards empty, up to 3 days
  ahead.

## [0.8.0] - 2026-12-04

### Added

- Dark mode: the settings window, the history chart and the tray menu follow the
  Windows app mode and switch along with it.

## [0.7.0] - 2026-12-03

### Added

- Time left on the current charge, estimated from how fast the device has been
  draining since it was last charged, in the window and the tray tooltip. The battery
  history is kept for 30 days in `%APPDATA%\battray\history.tsv`.
- A chart of the last 7 days of battery level for the device selected in the window.
- The installer asks whether battray may check GitHub for new versions.
- `battray.exe` carries its product name and version in the file properties.

## [0.6.0] - 2026-12-03

### Added

- SteelSeries wireless headsets (Arctis 1, 7, 7+, Nova 3P, 5, 7 and Nova Pro Wireless),
  Aerox, Prime and Rival mice and Apex Pro Wireless keyboards, without SteelSeries GG.
- Corsair wireless headsets (Void, HS70, HS80, Virtuoso, Void V2) and Slipstream mice and
  keyboards, without iCUE. battray only reads the battery, so iCUE keeps the lighting.
- HyperX wireless headsets (Cloud II, Cloud III, Cloud III S, Alpha, Alpha 2, Stinger 2
  and 3, Flight S, MIX 2) and Pulsefire Haste, Haste 2 and Dart mice, without NGENUITY.

## [0.5.1] - 2026-11-30

### Fixed

- battray no longer needs the Visual C++ Redistributable: on a Windows without it,
  it exited at once with a missing VCRUNTIME140.dll.

## [0.5.0] - 2026-11-30

### Added

- `battray-setup.exe`, an installer that needs no administrator rights, adds battray
  to the Start menu and to the list of installed apps, and removes it cleanly.
- Update check: once a day battray asks GitHub for a new version and shows a
  notification. An installed battray updates itself with one click; the portable
  `battray.exe` opens the download page. **Check for updates** turns it off.

## [0.4.3] - 2026-11-27

### Added

- Razer wireless mice and keyboards on their HyperSpeed dongle or USB cable, without
  Synapse.

## [0.4.2] - 2026-11-27

### Added

- Logitech G headsets on their USB dongle: older models such as the G733, G935 and
  G PRO X Wireless over HID++, and newer ones such as the PRO X 2 LIGHTSPEED and G522
  over Logitech's centurion protocol.

## [0.4.1] - 2026-11-24

### Added

- `battray --version` prints the version and exits, for scripts and package managers.

## [0.4.0] - 2026-11-24

### Added

- Settings window with the device list and all settings, including the low battery
  threshold. It opens when battray is started by hand or the tray icon is clicked,
  and closing or minimising it keeps battray running in the tray.
- Starting battray while it is already running opens the window of the running one.

### Changed

- Clicking the tray icon opens the settings window; right-click shows the menu.
- Start with Windows starts battray in the tray, without the window. Existing
  autostart entries are updated on the next start.

## [0.3.1] - 2026-11-24

### Added

- Application icon for `battray.exe`.
- Scoop manifest: `scoop bucket add battray https://github.com/forkacper/battray`.

### Changed

- Release notes are taken from this changelog.
- README rewritten with features, install steps and an FAQ.

## [0.3.0] - 2026-11-24

### Added

- DualShock 4 next to DualSense, over USB, Bluetooth and the Sony wireless adapter.
- Xbox controllers and other XInput gamepads.
- Any HID device that reports the standard Battery Strength usage.
- The Keychron firmware patch is built for every wireless Keychron keyboard on the
  shared wireless code (181 of 184 variants; three do not build in Keychron's own
  tree), released as `keychron-battray-firmware.zip`.
- Issue templates for device reports and bugs.

### Changed

- Keychron keyboards are remembered across restarts, so one that is asleep at
  start-up still shows up.
- The firmware moved from `firmware/keychron-k3-max` to `firmware/keychron`.

### Fixed

- Keychron keyboards no longer show up as "Keychron Link" when a query goes
  unanswered, and a silent query is retried once with a longer timeout.

## [0.2.0] - 2026-11-24

### Added

- Battery levels of Bluetooth devices, as reported by Windows.
- Keychron K3 Max battery over the 2.4 GHz dongle, with a firmware patch for all
  six K3 Max variants.
- Releases now include the K3 Max firmware files next to `battray.exe`.

## [0.1.0] - 2026-11-24

### Added

- Tray app with one icon for the lowest battery, one icon per device, or a single
  selected device.
- Logitech HID++ 2.0 devices on Lightspeed, Unifying and Bolt receivers or USB.
- Sony DualSense and DualSense Edge over Bluetooth and USB.
- Refresh interval, low battery alerts, start with Windows and a diagnostics report.

[Unreleased]: https://github.com/forkacper/battray/compare/v0.12.0...HEAD
[0.12.0]: https://github.com/forkacper/battray/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/forkacper/battray/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/forkacper/battray/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/forkacper/battray/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/forkacper/battray/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/forkacper/battray/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/forkacper/battray/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/forkacper/battray/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/forkacper/battray/compare/v0.4.3...v0.5.0
[0.4.3]: https://github.com/forkacper/battray/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/forkacper/battray/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/forkacper/battray/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/forkacper/battray/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/forkacper/battray/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/forkacper/battray/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/forkacper/battray/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/forkacper/battray/releases/tag/v0.1.0
