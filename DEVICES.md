# Supported devices

| Device | Connection | How battray reads it | Tested |
|---|---|---|---|
| Logitech PRO X SUPERLIGHT 2 | Lightspeed receiver | HID++ 2.0, feature 0x1004 | Yes |
| Other Logitech HID++ 2.0 devices | Lightspeed, Unifying or Bolt receiver, USB cable | HID++ 2.0, features 0x1004, 0x1000 or 0x1001 | No |
| Logitech G headsets (G533, G633, G635, G733, G933, G935, G PRO and PRO X Wireless and more) | USB dongle | HID++ 2.0, feature 0x1F20 battery voltage | No |
| Logitech centurion headsets (PRO X 2 LIGHTSPEED, PRO X 3 LIGHTSPEED, G522 and more) | USB dongle | Battery feature 0x0104 through the dongle's bridge | No |
| Razer wireless mice (DeathAdder, Viper, Basilisk, Naga, Cobra, Pro Click and more) and keyboards (BlackWidow, DeathStalker and more) | HyperSpeed dongle, USB cable | Razer control protocol, battery command 0x07 0x80 | No |
| SteelSeries Arctis 1 Wireless, Arctis 7X, 7P, Arctis 7 and Arctis Pro Wireless | 2.4 GHz dongle | Status request 0x06 0x12 or 0x06 0x18 | No |
| SteelSeries Arctis 7+, Arctis Nova 7, Nova 5, Nova 3P/3X Wireless | 2.4 GHz dongle | Status request 0xB0 | No |
| SteelSeries Arctis Nova Pro Wireless, Nova Pro Omni | Base station | Status request 0xB0 | No |
| SteelSeries Aerox 3/5/9 Wireless, Prime Wireless, Prime Mini Wireless, Rival 3 Wireless, Rival 650 Wireless | 2.4 GHz dongle, USB cable | Battery request 0x92/0xD2 or 0xAA, as rivalcfg | No |
| SteelSeries Apex Pro Mini Wireless, Apex Pro TKL Wireless | 2.4 GHz dongle, USB cable | Battery request 0x92/0xD2 | No |
| Corsair Void, Void Pro, Void Elite Wireless, HS70 Wireless | USB dongle | Status report 0x64 | No |
| Corsair Virtuoso, Virtuoso SE/XT/MAX, HS80 RGB/MAX Wireless, Void V2 Wireless | USB receiver | Bragi battery properties | No |
| Corsair Slipstream mice and keyboards (Dark Core RGB Pro, Harpoon, Ironclaw, M55, M65, M75, Sabre, Scimitar, K57, K65 Plus, K70 Pro Mini, K70 Core TKL, K100 Air and more) | Slipstream receiver, USB cable | Bragi battery properties, read only | No |
| Corsair Dark Core RGB (first model), K63 Wireless | USB receiver, USB cable | Feature report 0x0E 0x50, in steps of 25 % | No |
| HyperX Cloud II Wireless, Cloud Stinger 2 Wireless, Cloud Flight S | USB dongle | HyperX status requests | No |
| HyperX Cloud Alpha Wireless, Cloud III Wireless, Cloud II Core Wireless | USB dongle | HyperX status requests | No |
| HyperX Cloud III S Wireless, Cloud Stinger 3 Wireless, Cloud MIX 2 | USB dongle | HyperX status requests | No |
| HyperX Cloud Alpha 2 Wireless, Pulsefire Haste 2 Wireless, Haste 2 Core, Haste 2 Mini | USB dongle | NGENUITY battery request | No |
| HyperX Pulsefire Dart, Pulsefire Haste Wireless | USB dongle, USB cable | Pulsefire battery request | No |
| Sony DualSense, DualSense Edge, DualShock 4 | Bluetooth, USB, Sony wireless adapter | Status byte of the input report | No |
| Xbox controllers and other XInput gamepads | Xbox Wireless Adapter, Bluetooth | XInput, coarse level (empty, low, medium, full) | No |
| Keychron K3 Max | 2.4 GHz dongle, Bluetooth, USB cable | Raw HID query, needs the [firmware patch](firmware/keychron) | Yes |
| Other wireless Keychron keyboards (K Max, Q Max, V Max, HE series, J5, R3, R5, R6) | 2.4 GHz dongle, Bluetooth, USB cable | Raw HID query, needs the [firmware patch](firmware/keychron) | No |
| Bluetooth devices that report their battery to Windows | Bluetooth | Battery level stored by Windows, as shown in Settings | No |
| HID devices that report the standard Battery Strength usage | Any | HID usage page 0x06, usage 0x20, feature or input report | No |

Untested devices should work, but have not been confirmed on real hardware yet.
If your device works or does not, [open a device report](https://github.com/forkacper/battray/issues/new?template=device-report.yml)
with the diagnostics report from the tray menu (Save diagnostics report).

## Not supported

- Keychron K15 Max encoder variants and K2 Max JIS White: Keychron's own firmware
  source for them does not build, so there is no patched firmware yet.

- Keychron keyboards on stock firmware over the 2.4 GHz dongle: the stock firmware
  does not report the battery to the computer. Over Bluetooth they are covered by
  the Bluetooth row above.

- SteelSeries Arctis 9, Arctis Pro Wireless (first model), Arctis GameBuds and Aerox 3
  Wireless Gen 2: their protocol is not documented well enough yet.

- Corsair HS55 Wireless and HS75 XB, and Slipstream receivers of the newer kind
  (product IDs 2B1B and 2B42): no documented battery protocol yet.

- HyperX Cloud Flight, Cloud Flight 2, Cloud Stinger Core Wireless and Cloud Core
  Wireless DTS: they report only a battery voltage, or conflicting values. Over
  Bluetooth, the Bluetooth row above covers HyperX devices.

- Razer headsets on their 2.4 GHz dongle, unless the dongle speaks the same control
  protocol as Razer mice. Over Bluetooth they are covered by the Bluetooth row above.
