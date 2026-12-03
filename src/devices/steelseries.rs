//! SteelSeries wireless headsets, mice and keyboards, over their dongle, base station or
//! USB cable. Over Bluetooth, Windows reports them itself.
//!
//! Protocol notes come from the HeadsetControl project (headsets), rivalcfg (mice) and
//! SteelSeries-OpenGG (keyboards). Every family is a request written as an output report
//! and a reply read as an input report. Byte offsets below count the report ID, which
//! Windows always puts first, also when it is 0.

use std::collections::HashMap;
use std::io;
use std::time::Duration;

use super::{Battery, ChargeState, DeviceKind, Provider, Reading};
use crate::hid::{Device, DeviceInfo};
use crate::log;

const VENDOR_STEELSERIES: u16 = 0x1038;
/// Replies from a wireless device come over the air, through the dongle.
const TIMEOUT: Duration = Duration::from_millis(1000);

/// How a device family is asked for its battery and how it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Protocol {
    /// Arctis 1, 7X and 7P: report 0x06, command 0x12.
    Arctis1,
    /// Arctis 7 and Arctis Pro Wireless 2019: report 0x06, command 0x18.
    Arctis7,
    /// Arctis 7+: status command 0xB0, level in steps of 0–4.
    Arctis7Plus,
    /// Arctis Nova 7 family on older firmware: status command 0xB0, level in steps of 0–4.
    Nova7Steps,
    /// Arctis Nova 7 family on newer firmware: status command 0xB0, level in percent.
    Nova7Percent,
    /// Arctis Nova 5 and Nova 3P/3X Wireless: status command 0xB0, level in percent.
    Nova5,
    /// Arctis Nova Pro Wireless base station: report 0x06, level in steps of 0–8.
    NovaPro,
    /// Arctis Nova Pro Omni GameHub: report 0x01, level in percent.
    NovaProOmni,
    /// Aerox and Prime mice and Apex Pro wireless keyboards, `wireless` on their dongle.
    Aerox { wireless: bool },
    /// Rival 3 Wireless and Rival 650 Wireless.
    Rival,
}

/// Which HID collection of a device takes the requests.
#[derive(Debug, Clone, Copy)]
enum Target {
    Usage(u16, u16),
    /// The vendor defined collection on USB interface `mi_XX`.
    Interface(u8),
}

struct Model {
    pid: u16,
    name: &'static str,
    kind: DeviceKind,
    protocol: Protocol,
    target: Target,
}

const LEGACY: Target = Target::Usage(0xFF43, 0x0202);
const NOVA: Target = Target::Usage(0xFFC0, 0x0001);

const fn headset(pid: u16, name: &'static str, protocol: Protocol, target: Target) -> Model {
    Model {
        pid,
        name,
        kind: DeviceKind::Headset,
        protocol,
        target,
    }
}

const fn mouse(pid: u16, name: &'static str, protocol: Protocol, interface: u8) -> Model {
    Model {
        pid,
        name,
        kind: DeviceKind::Mouse,
        protocol,
        target: Target::Interface(interface),
    }
}

const fn keyboard(pid: u16, name: &'static str, wireless: bool) -> Model {
    Model {
        pid,
        name,
        kind: DeviceKind::Keyboard,
        protocol: Protocol::Aerox { wireless },
        target: NOVA,
    }
}

const DONGLE: Protocol = Protocol::Aerox { wireless: true };
const CABLE: Protocol = Protocol::Aerox { wireless: false };

#[rustfmt::skip]
const MODELS: &[Model] = &[
    headset(0x12B3, "Arctis 1 Wireless", Protocol::Arctis1, LEGACY),
    headset(0x12B6, "Arctis 1 Wireless", Protocol::Arctis1, LEGACY),
    headset(0x12D7, "Arctis 7X", Protocol::Arctis1, LEGACY),
    headset(0x12D5, "Arctis 7P", Protocol::Arctis1, LEGACY),
    headset(0x1260, "Arctis 7", Protocol::Arctis7, LEGACY),
    headset(0x12AD, "Arctis 7", Protocol::Arctis7, LEGACY),
    headset(0x1252, "Arctis Pro Wireless", Protocol::Arctis7, LEGACY),
    headset(0x220E, "Arctis 7+", Protocol::Arctis7Plus, NOVA),
    headset(0x2212, "Arctis 7P+", Protocol::Arctis7Plus, NOVA),
    headset(0x2216, "Arctis 7X+", Protocol::Arctis7Plus, NOVA),
    headset(0x2236, "Arctis 7+", Protocol::Arctis7Plus, NOVA),
    headset(0x2202, "Arctis Nova 7", Protocol::Nova7Steps, NOVA),
    headset(0x2206, "Arctis Nova 7X", Protocol::Nova7Steps, NOVA),
    headset(0x220A, "Arctis Nova 7P", Protocol::Nova7Steps, NOVA),
    headset(0x223A, "Arctis Nova 7", Protocol::Nova7Steps, NOVA),
    headset(0x227A, "Arctis Nova 7", Protocol::Nova7Steps, NOVA),
    headset(0x22A4, "Arctis Nova 7", Protocol::Nova7Steps, NOVA),
    headset(0x22A1, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x227E, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x2258, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x229E, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x22AD, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x22A9, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x22A5, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x22A7, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x2298, "Arctis Nova 7", Protocol::Nova7Percent, NOVA),
    headset(0x2232, "Arctis Nova 5", Protocol::Nova5, NOVA),
    headset(0x2253, "Arctis Nova 5X", Protocol::Nova5, NOVA),
    headset(0x2269, "Arctis Nova 3P Wireless", Protocol::Nova5, NOVA),
    headset(0x226D, "Arctis Nova 3X Wireless", Protocol::Nova5, NOVA),
    headset(0x12E0, "Arctis Nova Pro Wireless", Protocol::NovaPro, NOVA),
    headset(0x12E5, "Arctis Nova Pro Wireless", Protocol::NovaPro, NOVA),
    headset(0x2290, "Arctis Nova Pro Omni", Protocol::NovaProOmni, NOVA),
    mouse(0x1838, "Aerox 3 Wireless", DONGLE, 3),
    mouse(0x183A, "Aerox 3 Wireless", CABLE, 3),
    mouse(0x1878, "Aerox 3 Wireless", DONGLE, 3),
    mouse(0x187A, "Aerox 3 Wireless", CABLE, 3),
    mouse(0x1852, "Aerox 5 Wireless", DONGLE, 3),
    mouse(0x1854, "Aerox 5 Wireless", CABLE, 3),
    mouse(0x185C, "Aerox 5 Wireless", DONGLE, 3),
    mouse(0x185E, "Aerox 5 Wireless", CABLE, 3),
    mouse(0x1860, "Aerox 5 Wireless", DONGLE, 3),
    mouse(0x1862, "Aerox 5 Wireless", CABLE, 3),
    mouse(0x1858, "Aerox 9 Wireless", DONGLE, 3),
    mouse(0x185A, "Aerox 9 Wireless", CABLE, 3),
    mouse(0x1874, "Aerox 9 Wireless", DONGLE, 3),
    mouse(0x1876, "Aerox 9 Wireless", CABLE, 3),
    mouse(0x1840, "Prime Wireless", DONGLE, 3),
    mouse(0x1842, "Prime Wireless", CABLE, 3),
    mouse(0x1848, "Prime Mini Wireless", DONGLE, 3),
    mouse(0x184A, "Prime Mini Wireless", CABLE, 3),
    mouse(0x1830, "Rival 3 Wireless", Protocol::Rival, 3),
    mouse(0x1872, "Rival 3 Wireless", Protocol::Rival, 3),
    mouse(0x1726, "Rival 650 Wireless", Protocol::Rival, 0),
    mouse(0x172B, "Rival 650 Wireless", Protocol::Rival, 0),
    keyboard(0x1624, "Apex Pro Mini Wireless", true),
    keyboard(0x1644, "Apex Pro TKL Wireless", true),
    keyboard(0x1646, "Apex Pro TKL Wireless", false),
];

impl Protocol {
    fn request(self) -> &'static [u8] {
        match self {
            Self::Arctis1 => &[0x06, 0x12],
            Self::Arctis7 => &[0x06, 0x18],
            Self::Arctis7Plus | Self::Nova7Steps | Self::Nova7Percent | Self::Nova5 => {
                &[0x00, 0xB0]
            }
            Self::NovaPro => &[0x06, 0xB0],
            Self::NovaProOmni => &[0x01, 0xB0],
            Self::Aerox { wireless: true } => &[0x00, 0xD2],
            Self::Aerox { wireless: false } => &[0x00, 0x92],
            Self::Rival => &[0x00, 0xAA, 0x01],
        }
    }

    /// Whether `report` is the reply to [`Self::request`]. All but the Rival echo it.
    fn is_reply(self, report: &[u8]) -> bool {
        match self {
            Self::Rival => report.len() >= 4 && report[0] == 0x00,
            _ => report.starts_with(self.request()),
        }
    }

    /// `None` means the device is not connected to its dongle or sent no usable level.
    fn parse(self, r: &[u8]) -> Option<Battery> {
        let at = |i: usize| r.get(i).copied();
        let charging = |on: bool| {
            if on {
                ChargeState::Charging
            } else {
                ChargeState::Discharging
            }
        };
        match self {
            Self::Arctis1 => {
                if at(2)? == 0x01 {
                    return None;
                }
                percent(at(3)?, 100).map(|p| battery(p, ChargeState::Unknown))
            }
            Self::Arctis7 => percent(at(2)?, 100).map(|p| battery(p, ChargeState::Unknown)),
            Self::Arctis7Plus => {
                if at(2)? == 0x01 {
                    return None;
                }
                let charge = charging(at(4)? == 0x01);
                percent(at(3)?, 4).map(|p| battery(p, charge))
            }
            Self::Nova7Steps | Self::Nova7Percent => {
                let status = at(4)?;
                if status == 0x00 {
                    return None;
                }
                let max = if self == Self::Nova7Steps { 4 } else { 100 };
                percent(at(3)?, max).map(|p| battery(p, charging(matches!(status, 0x01 | 0x02))))
            }
            Self::Nova5 => {
                if at(2)? == 0x02 {
                    return None;
                }
                let charge = charging(at(5)? == 0x01);
                percent(at(4)?, 100).map(|p| battery(p, charge))
            }
            Self::NovaPro | Self::NovaProOmni => {
                let status = at(15)?;
                if status == 0x01 {
                    return None;
                }
                let max = if self == Self::NovaPro { 8 } else { 100 };
                percent(at(6)?, max).map(|p| battery(p, charging(status == 0x02)))
            }
            Self::Aerox { .. } => {
                let state = at(2)?;
                let step = state & 0x7F;
                if !(1..=21).contains(&step) {
                    return None;
                }
                Some(battery((step - 1) * 5, charging(state & 0x80 != 0)))
            }
            Self::Rival => {
                let charge = charging(at(3)? != 0);
                percent(at(1)?, 100).map(|p| battery(p, charge))
            }
        }
    }
}

/// Scales `level` out of `max` to percent, rejecting values out of range.
fn percent(level: u8, max: u8) -> Option<u8> {
    (level <= max).then(|| u8::try_from(u16::from(level) * 100 / u16::from(max)).unwrap_or(100))
}

fn battery(percent: u8, charging: ChargeState) -> Battery {
    Battery { percent, charging }
}

#[derive(Default)]
pub struct SteelSeries {
    /// The collection that answered last time, keyed by product ID, tried first.
    answered: HashMap<u16, String>,
}

impl Provider for SteelSeries {
    fn name(&self) -> &'static str {
        "steelseries"
    }

    fn poll(&mut self, hid: &[DeviceInfo], out: &mut Vec<Reading>) {
        let mut pids: Vec<u16> = hid
            .iter()
            .filter(|i| i.vendor_id == VENDOR_STEELSERIES)
            .map(|i| i.product_id)
            .collect();
        pids.sort_unstable();
        pids.dedup();
        self.answered.retain(|pid, _| pids.contains(pid));

        for pid in pids {
            let Some(model) = MODELS.iter().find(|m| m.pid == pid) else {
                continue;
            };
            let request_len = model.protocol.request().len();
            let mut candidates: Vec<&DeviceInfo> = hid
                .iter()
                .filter(|i| {
                    i.vendor_id == VENDOR_STEELSERIES
                        && i.product_id == pid
                        && usize::from(i.output_len) >= request_len
                        && matches_target(i, model.target)
                })
                .collect();
            let Some(&first) = candidates.first() else {
                continue;
            };
            if let Some(path) = self.answered.get(&pid) {
                candidates.sort_by_key(|i| i.path != *path);
            }

            let mut battery = None;
            for info in candidates {
                match read_battery(info, model.protocol) {
                    Ok(Some(b)) => {
                        battery = b;
                        if self.answered.insert(pid, info.path.clone()).is_none() {
                            log!("steelseries: found {pid:04X} on {}", info.path);
                        }
                        break;
                    }
                    Ok(None) => {}
                    Err(e) => log!("steelseries: battery read on {} failed: {e}", info.path),
                }
            }

            let id = if first.parent.is_empty() {
                &first.path
            } else {
                &first.parent
            };
            out.push(Reading {
                id: format!("steelseries:{id}"),
                name: display_name(&first.product, model.name),
                kind: model.kind,
                battery,
            });
        }
    }
}

fn matches_target(info: &DeviceInfo, target: Target) -> bool {
    match target {
        Target::Usage(page, usage) => info.usage_page == page && info.usage == usage,
        Target::Interface(n) => {
            info.usage_page >= 0xFF00
                && info
                    .path
                    .to_ascii_lowercase()
                    .contains(&format!("&mi_{n:02x}"))
        }
    }
}

/// Asks for the battery. `Ok(None)` means no reply; `Ok(Some(None))` a reply without a
/// level, typically because the device is switched off or out of range of its dongle.
fn read_battery(info: &DeviceInfo, protocol: Protocol) -> io::Result<Option<Option<Battery>>> {
    Device::open(info)?.exchange(protocol.request(), TIMEOUT, |r| {
        protocol.is_reply(r).then(|| protocol.parse(r))
    })
}

/// The product name the device reports, without the brand, or `fallback`.
fn display_name(product: &str, fallback: &str) -> String {
    let name = product.trim();
    let name = name.strip_prefix("SteelSeries").unwrap_or(name).trim();
    let name = if name.is_empty() { fallback } else { name };
    format!("SteelSeries {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(bytes: &[u8]) -> Vec<u8> {
        let mut r = bytes.to_vec();
        r.resize(64, 0);
        r
    }

    #[test]
    fn every_model_is_listed_once() {
        for (i, m) in MODELS.iter().enumerate() {
            assert!(
                MODELS[i + 1..].iter().all(|o| o.pid != m.pid),
                "{:04X}",
                m.pid
            );
        }
    }

    #[test]
    fn arctis_1_level_and_offline() {
        let p = Protocol::Arctis1;
        assert_eq!(
            p.parse(&report(&[0x06, 0x12, 0x00, 80])).map(|b| b.percent),
            Some(80)
        );
        assert_eq!(p.parse(&report(&[0x06, 0x12, 0x01, 80])), None);
        assert!(!p.is_reply(&report(&[0x06, 0x18])));
    }

    #[test]
    fn nova_7_scales_by_firmware() {
        let r = report(&[0x00, 0xB0, 0x00, 3, 0x01]);
        assert!(Protocol::Nova7Steps.is_reply(&r));
        assert_eq!(
            Protocol::Nova7Steps.parse(&r),
            Some(battery(75, ChargeState::Charging))
        );
        let r = report(&[0x00, 0xB0, 0x00, 63, 0x03]);
        assert_eq!(
            Protocol::Nova7Percent.parse(&r),
            Some(battery(63, ChargeState::Discharging))
        );
        assert_eq!(Protocol::Nova7Steps.parse(&r), None);
        assert_eq!(
            Protocol::Nova7Percent.parse(&report(&[0x00, 0xB0, 0x00, 63, 0x00])),
            None
        );
    }

    #[test]
    fn nova_5_offline() {
        let p = Protocol::Nova5;
        assert_eq!(
            p.parse(&report(&[0x00, 0xB0, 0x00, 0x00, 42, 0x01])),
            Some(battery(42, ChargeState::Charging))
        );
        assert_eq!(p.parse(&report(&[0x00, 0xB0, 0x02, 0x00, 42])), None);
    }

    #[test]
    fn nova_pro_status_byte() {
        let mut r = report(&[0x06, 0xB0, 0, 0, 0, 0, 6]);
        r[15] = 0x08;
        assert_eq!(
            Protocol::NovaPro.parse(&r),
            Some(battery(75, ChargeState::Discharging))
        );
        r[15] = 0x02;
        assert_eq!(
            Protocol::NovaPro.parse(&r).map(|b| b.charging),
            Some(ChargeState::Charging)
        );
        r[15] = 0x01;
        assert_eq!(Protocol::NovaPro.parse(&r), None);
        assert!(!Protocol::NovaProOmni.is_reply(&r));
    }

    #[test]
    fn aerox_steps_and_charging() {
        let p = Protocol::Aerox { wireless: true };
        assert!(p.is_reply(&report(&[0x00, 0xD2, 0x15])));
        assert!(!p.is_reply(&report(&[0x00, 0x92, 0x15])));
        assert_eq!(
            p.parse(&report(&[0x00, 0xD2, 0x15])),
            Some(battery(100, ChargeState::Discharging))
        );
        assert_eq!(
            p.parse(&report(&[0x00, 0xD2, 0x80 | 0x0B])),
            Some(battery(50, ChargeState::Charging))
        );
        // A switched off mouse reports 0x7F.
        assert_eq!(p.parse(&report(&[0x00, 0xD2, 0x7F])), None);
        assert_eq!(p.parse(&report(&[0x00, 0xD2, 0x00])), None);
    }

    #[test]
    fn rival_level() {
        let p = Protocol::Rival;
        assert_eq!(
            p.parse(&report(&[0x00, 55, 0x00, 0x01])),
            Some(battery(55, ChargeState::Charging))
        );
        assert_eq!(p.parse(&report(&[0x00, 0xFF, 0x00, 0x00])), None);
    }

    #[test]
    fn names() {
        assert_eq!(
            display_name("SteelSeries Arctis Nova 7", "x"),
            "SteelSeries Arctis Nova 7"
        );
        assert_eq!(
            display_name("", "Aerox 3 Wireless"),
            "SteelSeries Aerox 3 Wireless"
        );
    }
}
