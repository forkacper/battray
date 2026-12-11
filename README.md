<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.png">
    <img src="docs/logo-light.png" height="72" alt="battray">
  </picture>
</h1>

[![Latest release](https://img.shields.io/github/v/release/forkacper/battray)](https://github.com/forkacper/battray/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/forkacper/battray/total)](https://github.com/forkacper/battray/releases)
[![Build](https://github.com/forkacper/battray/actions/workflows/build.yml/badge.svg)](https://github.com/forkacper/battray/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

**Battery level of your wireless mouse, keyboard and controller in the Windows tray.**
battray is a tiny, open source battery monitor for wireless peripherals: Logitech
mice, keyboards and headsets, Razer mice and keyboards, SteelSeries, Corsair and HyperX
headsets and mice, Keychron keyboards, PlayStation DualSense and DualShock 4, Xbox
controllers and Bluetooth devices, all in one place, without G HUB, Synapse, GG, iCUE,
NGENUITY, Steam or any other vendor software.

<img src="docs/tray.png" width="600" alt="battray tray icons: keyboard at 38 %, mouse at 54 %, controller at 71 % and charging">

## Features

- **Super lightweight**: native Win32 in Rust, a single exe of about 260 KB, a few MB
  of RAM, idle between polls. No runtime, no background services, and the installer
  is optional.
- **One app for every brand**: shows all your wireless devices together, over
  2.4 GHz receivers, Bluetooth and USB.
- **Your choice of tray display**: one icon with the lowest battery, one icon per
  device, or a single device you pick, optionally with a mouse, keyboard, headset or
  gamepad symbol above the percentage.
- **Small settings window**: all devices and settings in one place. Closing it keeps
  battray running in the tray.
- **Colour-coded levels**: green, amber and red, blue while charging.
- **In your language**: English, Polish, German, French and Spanish, following the
  Windows display language, in the app and the installer.
- **Light and dark**: the window, the chart and the tray menu follow the Windows app
  mode and switch along with it.
- **Time left and history**: battray learns how fast each device drains, shows how
  long the current charge will last, and charts the last 7 days in the window.
- **Low battery alerts**, adjustable refresh interval and start with Windows.
- **Private**: no telemetry, no account. The only network access is a daily check
  for a new version on GitHub, which can be turned off in the installer or in the app.

## Supported devices

| Family | Connection |
|---|---|
| Logitech HID++ 2.0 mice and keyboards (G PRO X SUPERLIGHT, G502, MX Master and more) | Lightspeed, Unifying or Bolt receiver, USB |
| Logitech G headsets (G733, G935, G PRO X Wireless, PRO X 2 LIGHTSPEED, G522 and more) | USB dongle |
| Razer mice and keyboards (DeathAdder, Viper, Basilisk, BlackWidow and more) | HyperSpeed dongle, USB |
| SteelSeries headsets (Arctis 1, 7, 7+, Nova 3P/5/7, Nova Pro Wireless), Aerox, Prime and Rival mice, Apex Pro Wireless keyboards | 2.4 GHz dongle or base station, USB |
| Corsair headsets (Void, HS70, HS80, Virtuoso, Void V2), Slipstream mice and keyboards (Dark Core, M65, M75, Harpoon, K57, K70 and more) | Wireless receiver, USB |
| HyperX headsets (Cloud II, Cloud III, Cloud III S, Alpha, Alpha 2, Stinger 2 and 3, Flight S, MIX 2) and Pulsefire Haste, Haste 2 and Dart mice | USB dongle, USB |
| Sony DualSense, DualSense Edge, DualShock 4 | Bluetooth, USB, Sony wireless adapter |
| Xbox controllers and other XInput gamepads | Xbox Wireless Adapter, Bluetooth |
| Keychron wireless keyboards (K Max, Q Max, V Max and more) | 2.4 GHz dongle, Bluetooth, USB, with a [firmware patch](firmware/keychron) |
| Bluetooth headsets, mice, keyboards and other devices that report their battery to Windows | Bluetooth |
| Any HID device with the standard Battery Strength report | Any |

See [DEVICES.md](DEVICES.md) for details and which devices are confirmed on real hardware.

## Install

1. Download `battray-setup.exe` from the [latest release](https://github.com/forkacper/battray/releases/latest)
   and run it. It installs battray for your user only, without administrator rights.
2. battray starts. A small window lists your devices and settings, and the battery
   level shows up in the tray. Close the window and battray keeps running there.
3. Optionally enable **Start with Windows**. battray then starts straight in the tray.

Click the tray icon to open the window again, or right-click it for a quick menu.

battray checks GitHub for a new version once a day. When one is out, it tells you
in a notification; click it, or **Update** in the window or the tray menu, and
battray installs the update and starts again. Turn off **Check for updates** to
stop the check.

Prefer no installer? Download `battray.exe` instead and run it from anywhere. It
tells you about new versions too, but you replace the file yourself.

Or with [Scoop](https://scoop.sh):

```
scoop bucket add battray https://github.com/forkacper/battray
scoop install battray
```

Requires Windows 10 or 11. Settings, logs and the battery history are kept in
`%APPDATA%\battray`.

## JSON for widgets and scripts

battray writes the device list to `%APPDATA%\battray\devices.json` after every
refresh, for Rainmeter skins, OBS overlays, Home Assistant agents or your own scripts.
`battray --json` prints the same document: from the running battray if there is one,
otherwise after polling the devices once.

```json
{
  "version": "0.11.0",
  "updated": 1764835200,
  "devices": [
    {
      "id": "logitech:...",
      "name": "PRO X SUPERLIGHT 2",
      "kind": "mouse",
      "level": 54,
      "state": "discharging",
      "fresh": true,
      "time_left_minutes": 4320
    }
  ]
}
```

`updated` is in Unix seconds. `kind` is `mouse`, `keyboard`, `gamepad`, `headset` or
`other`, and `state` is `discharging`, `charging`, `full` or `unknown`. `fresh` is false
when the device did not answer the last poll, for example while asleep, and `level` is
then the last known one. `level`, `state` and `time_left_minutes` are `null` when
unknown.

In PowerShell: `battray --json | ConvertFrom-Json`.

## Device not working?

If your device is missing or shows a wrong level:

1. Wake it up (move the mouse, press a key, turn the headset on) and wait for the
   next refresh.
2. Choose *Save diagnostics report* in the tray menu or *Save diagnostics* in the
   window. battray saves `diagnostics.txt` in `%APPDATA%\battray` and opens it. It
   lists your HID devices, with no personal data beyond device names.
3. [Open a device report](https://github.com/forkacper/battray/issues/new?template=device-report.yml)
   with the brand and model, how it is connected, and the diagnostics report.
   Lines about the device from `%APPDATA%\battray\battray.log` help too.

Reports are also welcome when an untested device works, so it can be marked as
tested in [DEVICES.md](DEVICES.md).

## FAQ

**How do I check my Logitech mouse battery without G HUB?**
Run battray. It talks to Logitech devices directly over HID++, the protocol G HUB
uses, so G HUB can be uninstalled or closed. It also works with G HUB running.

**How do I check my Razer mouse battery without Synapse?**
Run battray. It asks the mouse or keyboard over its HyperSpeed dongle or cable with
the same commands Synapse uses, so Synapse is not needed.

**How do I see the DualSense or DualShock 4 battery on Windows?**
Windows does not show it, but battray does, over Bluetooth or USB, without Steam or
DS4Windows.

**Why doesn't my Keychron keyboard show its battery on the 2.4 GHz dongle?**
Keychron's stock firmware does not send the battery level over the dongle. Flash the
patched firmware from the release (`keychron-battray-firmware.zip`), see
[firmware/keychron](firmware/keychron). Over Bluetooth it works with stock firmware.

**Windows SmartScreen warns about the exe.**
The exe is not code signed yet. Choose *More info* and *Run anyway*, or build it
yourself with `cargo build --release`.

## Privacy

battray does not transfer any information to other networked systems, except for a
check for a new version: once a day it asks the GitHub API for the latest release of
battray, which GitHub sees like any web request (see the
[GitHub privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)).
The check can be turned off in the installer and with **Check for updates** in the app.
Nothing else leaves your computer: no telemetry, no account, no device data.

## Contributing

Contributions are welcome, especially support for new devices. Each device family is
one provider in `src/devices/`. Open an issue or a pull request, and add your change
to the Unreleased section of the [changelog](CHANGELOG.md).

## License

[MIT](LICENSE), except `firmware/`, which is GPL-2.0-or-later like the QMK code it patches.
