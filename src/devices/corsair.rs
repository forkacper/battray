//! Corsair wireless headsets, mice and keyboards, over their receiver or USB cable.
//!
//! Protocol notes come from the HeadsetControl, ckb-next, OpenLinkHub and OpenRGB projects
//! and the Linux `hid-corsair-void` driver. Only read requests are sent: nothing switches
//! a device to software mode, which would take its lighting away from iCUE. Byte offsets
//! below count the report ID, which Windows always puts first, also when it is 0.
//!
//! - Void, Void Pro, Void Elite and HS70 headsets answer report 0xC9 0x64 with a status
//!   report 0x64.
//! - Newer headsets (Virtuoso, HS80, Void V2) and mice and keyboards on a Slipstream
//!   receiver speak Bragi: a "get property" request for the battery level (0–1000) and
//!   the battery status, sent to the device itself or to the one behind its receiver.
//! - The first Dark Core and the K63 Wireless answer a feature report 0x0E 0x50.

use std::collections::HashMap;
use std::io;
use std::thread;
use std::time::Duration;

use super::{Battery, ChargeState, DeviceKind, Provider, Reading};
use crate::hid::{Device, DeviceInfo};
use crate::log;

const VENDOR_CORSAIR: u16 = 0x1B1C;
/// Replies from a wireless device come over the air, through the receiver.
const TIMEOUT: Duration = Duration::from_millis(500);

const VOID_REQUEST: [u8; 2] = [0xC9, 0x64];
const VOID_REPORT: u8 = 0x64;
/// Connection byte of a Void status report: headset on air, or on its USB cable.
const VOID_CONNECTED: u8 = 177;
const VOID_WIRED: u8 = 16;

const BRAGI_GET: u8 = 0x02;
const BRAGI_BATTERY_LEVEL: u8 = 0x0F;
const BRAGI_BATTERY_STATUS: u8 = 0x10;
/// Bragi address of the device itself, and of the one behind a receiver.
const BRAGI_SELF: u8 = 0x08;
const BRAGI_CHILD: u8 = 0x09;

const NXP_BATTERY: [u8; 3] = [0x00, 0x0E, 0x50];
const NXP_RETRIES: u32 = 5;
const NXP_WAIT: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Protocol {
    Void,
    /// Bragi headset, always addressed through its receiver.
    BragiHeadset,
    /// Bragi mouse or keyboard, `wireless` when this is its receiver.
    Bragi {
        wireless: bool,
    },
    Nxp,
}

struct Model {
    pid: u16,
    name: &'static str,
    kind: DeviceKind,
    protocol: Protocol,
}

const fn model(pid: u16, name: &'static str, kind: DeviceKind, protocol: Protocol) -> Model {
    Model {
        pid,
        name,
        kind,
        protocol,
    }
}

const HEADSET: DeviceKind = DeviceKind::Headset;
const MOUSE: DeviceKind = DeviceKind::Mouse;
const KEYBOARD: DeviceKind = DeviceKind::Keyboard;
const OTHER: DeviceKind = DeviceKind::Other;
const RECEIVER: Protocol = Protocol::Bragi { wireless: true };
const CABLE: Protocol = Protocol::Bragi { wireless: false };

#[rustfmt::skip]
const MODELS: &[Model] = &[
    model(0x0A14, "Void Pro Wireless", HEADSET, Protocol::Void),
    model(0x0A16, "Void Pro Wireless", HEADSET, Protocol::Void),
    model(0x0A17, "Void Pro Wireless", HEADSET, Protocol::Void),
    model(0x0A1A, "Void Pro Wireless", HEADSET, Protocol::Void),
    model(0x0A1D, "Void Pro Wireless", HEADSET, Protocol::Void),
    model(0x0A0C, "Void Wireless", HEADSET, Protocol::Void),
    model(0x1B23, "Void Wireless", HEADSET, Protocol::Void),
    model(0x1B27, "Void Wireless", HEADSET, Protocol::Void),
    model(0x1B29, "Void Wireless", HEADSET, Protocol::Void),
    model(0x1B2A, "Void Wireless", HEADSET, Protocol::Void),
    model(0x0A2B, "Void Wireless", HEADSET, Protocol::Void),
    model(0x0A51, "Void Elite Wireless", HEADSET, Protocol::Void),
    model(0x0A55, "Void Elite Wireless", HEADSET, Protocol::Void),
    model(0x0A75, "Void Elite Wireless", HEADSET, Protocol::Void),
    model(0x0A38, "HS70 Wireless", HEADSET, Protocol::Void),
    model(0x0A4F, "HS70 Pro Wireless", HEADSET, Protocol::Void),
    model(0x0A42, "Virtuoso Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x0A44, "Virtuoso Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x0A3E, "Virtuoso SE Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x0A40, "Virtuoso SE Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x0A64, "Virtuoso XT", HEADSET, Protocol::BragiHeadset),
    model(0x0A6B, "HS80 RGB Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x0A73, "HS80 RGB Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x0A97, "HS80 MAX Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x2A0F, "HS80 MAX Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x2A0C, "HS80 MAX Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x2A08, "Void V2 Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x2A05, "Void V2 Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x2A12, "Void V2 Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x2A02, "Virtuoso MAX Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x2A03, "Virtuoso MAX Wireless", HEADSET, Protocol::BragiHeadset),
    model(0x1BA6, "Slipstream receiver", OTHER, RECEIVER),
    model(0x1B65, "Harpoon RGB Wireless", MOUSE, RECEIVER),
    model(0x1B66, "Ironclaw RGB Wireless", MOUSE, RECEIVER),
    model(0x1B81, "Dark Core RGB Pro", MOUSE, RECEIVER),
    model(0x1B7F, "Dark Core RGB Pro SE", MOUSE, RECEIVER),
    model(0x1BDC, "Slipstream receiver", OTHER, RECEIVER),
    model(0x2B00, "Slipstream receiver", OTHER, RECEIVER),
    model(0x1B62, "K57 RGB Wireless", KEYBOARD, RECEIVER),
    model(0x2B07, "K65 Plus Wireless", KEYBOARD, RECEIVER),
    model(0x1B4C, "Ironclaw RGB Wireless", MOUSE, CABLE),
    model(0x2B32, "Ironclaw RGB Wireless SE", MOUSE, CABLE),
    model(0x1B80, "Dark Core RGB Pro", MOUSE, CABLE),
    model(0x1B7E, "Dark Core RGB Pro SE", MOUSE, CABLE),
    model(0x1B5E, "Harpoon RGB Wireless", MOUSE, CABLE),
    model(0x2B2E, "Harpoon RGB Wireless V2", MOUSE, CABLE),
    model(0x1BB5, "M65 RGB Ultra Wireless", MOUSE, CABLE),
    model(0x1BD6, "M65 RGB Ultra Wireless", MOUSE, CABLE),
    model(0x1BF1, "M75 Wireless", MOUSE, CABLE),
    model(0x2B08, "M75 Wireless", MOUSE, CABLE),
    model(0x1BF2, "M75 Air Wireless", MOUSE, CABLE),
    model(0x1BFB, "M55 Wireless", MOUSE, CABLE),
    model(0x1B98, "Sabre RGB Pro Wireless", MOUSE, CABLE),
    model(0x1BDB, "Scimitar Elite Wireless", MOUSE, CABLE),
    model(0x1BB2, "Darkstar Wireless", MOUSE, CABLE),
    model(0x1BB8, "Nightsabre Wireless", MOUSE, CABLE),
    model(0x1BB6, "K70 Pro Mini Wireless", KEYBOARD, CABLE),
    model(0x1BD3, "K70 Pro Mini Wireless", KEYBOARD, CABLE),
    model(0x2B02, "K70 Core TKL Wireless", KEYBOARD, CABLE),
    model(0x1BAB, "K100 Air Wireless", KEYBOARD, CABLE),
    model(0x2B04, "MAKR 75 Wireless", KEYBOARD, CABLE),
    model(0x1B35, "Dark Core RGB", MOUSE, Protocol::Nxp),
    model(0x1B64, "Dark Core RGB", MOUSE, Protocol::Nxp),
    model(0x1B4B, "Dark Core RGB SE", MOUSE, Protocol::Nxp),
    model(0x1B51, "Dark Core RGB SE", MOUSE, Protocol::Nxp),
    model(0x1B45, "K63 Wireless", KEYBOARD, Protocol::Nxp),
    model(0x1B8C, "K63 Wireless", KEYBOARD, Protocol::Nxp),
    model(0x1B50, "K63 Wireless", KEYBOARD, Protocol::Nxp),
    model(0x1B8F, "K63 Wireless", KEYBOARD, Protocol::Nxp),
];

impl Protocol {
    /// Whether `info` is the collection that takes this protocol's requests.
    fn accepts(self, info: &DeviceInfo) -> bool {
        match self {
            Self::Void => {
                info.usage_page == 0xFFC5
                    && info.usage == 0x0001
                    && usize::from(info.output_len) >= VOID_REQUEST.len()
            }
            Self::BragiHeadset => {
                info.usage_page == 0xFF42 && info.usage == 0x0001 && info.output_len >= 4
            }
            Self::Bragi { .. } => info.usage_page == 0xFF42 && info.output_len >= 4,
            Self::Nxp => info.usage_page >= 0xFF00 && usize::from(info.feature_len) >= 7,
        }
    }

    /// Asks for the battery. `Ok(None)` means no reply; `Ok(Some(None))` a reply without a
    /// level, typically because the device is switched off or asleep.
    fn read(self, info: &DeviceInfo) -> io::Result<Option<Option<Battery>>> {
        let device = Device::open(info)?;
        match self {
            Self::Void => device.exchange(&VOID_REQUEST, TIMEOUT, parse_void),
            Self::BragiHeadset => Bragi::headset(&device, info).battery(),
            Self::Bragi { wireless } => {
                let target = if wireless { BRAGI_CHILD } else { BRAGI_SELF };
                Bragi::peripheral(&device, target).battery()
            }
            Self::Nxp => read_nxp(&device),
        }
    }
}

/// `[0x64, _, level | mic up << 7, connection, status]`.
fn parse_void(r: &[u8]) -> Option<Option<Battery>> {
    let &[VOID_REPORT, _, level, connection, status, ..] = r else {
        return None;
    };
    if status == 0 || !matches!(connection, VOID_CONNECTED | VOID_WIRED) {
        return Some(None);
    }
    let charging = match status {
        4 => ChargeState::Full,
        5 => ChargeState::Charging,
        _ => ChargeState::Discharging,
    };
    let percent = if charging == ChargeState::Full {
        100
    } else {
        // Reads high while charging; the kernel driver clamps it too.
        (level & 0x7F).min(100)
    };
    Some(Some(Battery { percent, charging }))
}

/// A Bragi conversation with one device.
struct Bragi<'a> {
    device: &'a Device,
    /// Bytes before the property ID in a request.
    prefix: Vec<u8>,
    target: u8,
    headset: bool,
}

impl<'a> Bragi<'a> {
    /// Headsets put report ID 0x02 before the address. Some collections declare no report
    /// IDs, and then Windows wants a 0 in front.
    fn headset(device: &'a Device, info: &DeviceInfo) -> Self {
        let mut prefix = Vec::new();
        if info.output_len > 64 {
            prefix.push(0x00);
        }
        prefix.extend([0x02, BRAGI_CHILD, BRAGI_GET]);
        Self {
            device,
            prefix,
            target: BRAGI_CHILD,
            headset: true,
        }
    }

    fn peripheral(device: &'a Device, target: u8) -> Self {
        Self {
            device,
            prefix: vec![0x00, target, BRAGI_GET],
            target,
            headset: false,
        }
    }

    fn battery(&self) -> io::Result<Option<Option<Battery>>> {
        let Some(level) = self.get(BRAGI_BATTERY_LEVEL)? else {
            return Ok(None);
        };
        let Some(percent) = level.and_then(percent_from_level) else {
            return Ok(Some(None));
        };
        let charging = match self.get(BRAGI_BATTERY_STATUS)? {
            Some(Some(status)) => charge_state(status),
            _ => ChargeState::Unknown,
        };
        Ok(Some(Some(Battery { percent, charging })))
    }

    /// `Ok(None)` means no reply; `Ok(Some(None))` an error status.
    fn get(&self, property: u8) -> io::Result<Option<Option<u16>>> {
        let mut request = self.prefix.clone();
        request.push(property);
        self.device.exchange(&request, TIMEOUT, |r| {
            parse_bragi(r, self.headset, self.target)
        })
    }
}

/// Returns the value of a reply, `None` inside for an error status. Headsets answer
/// `[0x01, source, 0x02, status, value…]`, with a 0 in front when the collection declares
/// no report IDs; mice and keyboards `[0x00, address, 0x02, status, value…]`.
fn parse_bragi(report: &[u8], headset: bool, target: u8) -> Option<Option<u16>> {
    let (status, lo, hi) = if headset {
        let r = match report {
            [0x00, 0x01, ..] => &report[1..],
            _ => report,
        };
        match *r {
            [0x01, _, BRAGI_GET, status, lo, hi, ..] => (status, lo, hi),
            _ => return None,
        }
    } else {
        match *report {
            [0x00, address, BRAGI_GET, status, lo, hi, ..] if address == target => (status, lo, hi),
            _ => return None,
        }
    };
    Some((status == 0).then(|| u16::from_le_bytes([lo, hi])))
}

/// The level comes as 0–1000. 0 is what a receiver answers for a device that is asleep.
fn percent_from_level(level: u16) -> Option<u8> {
    match level {
        1..=1000 => u8::try_from(level.div_ceil(10)).ok(),
        _ => None,
    }
}

fn charge_state(status: u16) -> ChargeState {
    match status {
        1 => ChargeState::Charging,
        3 => ChargeState::Full,
        _ => ChargeState::Discharging,
    }
}

/// Feature report 0x0E 0x50, answered with `[0, 0x0E, 0x50, _, _, level 0–4, status]`.
fn read_nxp(device: &Device) -> io::Result<Option<Option<Battery>>> {
    device.set_feature(&NXP_BATTERY)?;
    for _ in 0..NXP_RETRIES {
        let reply = device.get_feature(0)?;
        if let Some(battery) = parse_nxp(&reply) {
            return Ok(Some(battery));
        }
        thread::sleep(NXP_WAIT);
    }
    Ok(None)
}

fn parse_nxp(r: &[u8]) -> Option<Option<Battery>> {
    let &[0x00, 0x0E, 0x50, _, _, level, status, ..] = r else {
        return None;
    };
    if level > 4 {
        return Some(None);
    }
    let charging = match status {
        1 => ChargeState::Discharging,
        2 => ChargeState::Charging,
        3 => ChargeState::Full,
        _ => ChargeState::Unknown,
    };
    Some(Some(Battery {
        percent: level * 25,
        charging,
    }))
}

#[derive(Default)]
pub struct Corsair {
    /// The collection that answered last time, keyed by product ID, tried first.
    answered: HashMap<u16, String>,
}

impl Provider for Corsair {
    fn name(&self) -> &'static str {
        "corsair"
    }

    fn poll(&mut self, hid: &[DeviceInfo], out: &mut Vec<Reading>) {
        let mut pids: Vec<u16> = hid
            .iter()
            .filter(|i| i.vendor_id == VENDOR_CORSAIR)
            .map(|i| i.product_id)
            .collect();
        pids.sort_unstable();
        pids.dedup();
        self.answered.retain(|pid, _| pids.contains(pid));

        for pid in pids {
            let Some(model) = MODELS.iter().find(|m| m.pid == pid) else {
                continue;
            };
            let mut candidates: Vec<&DeviceInfo> = hid
                .iter()
                .filter(|i| {
                    i.vendor_id == VENDOR_CORSAIR
                        && i.product_id == pid
                        && model.protocol.accepts(i)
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
                match model.protocol.read(info) {
                    Ok(Some(b)) => {
                        battery = b;
                        if self.answered.insert(pid, info.path.clone()).is_none() {
                            log!("corsair: found {pid:04X} on {}", info.path);
                        }
                        break;
                    }
                    Ok(None) => {}
                    Err(e) => log!("corsair: battery read on {} failed: {e}", info.path),
                }
            }

            let id = if first.parent.is_empty() {
                &first.path
            } else {
                &first.parent
            };
            out.push(Reading {
                id: format!("corsair:{id}"),
                name: display_name(&first.product, model.name),
                kind: model.kind,
                battery,
            });
        }
    }
}

/// The product name the device reports, without the brand, or `fallback`.
fn display_name(product: &str, fallback: &str) -> String {
    let name = product.trim();
    let name = name.strip_prefix("CORSAIR").unwrap_or(name);
    let name = name.strip_prefix("Corsair").unwrap_or(name).trim();
    let name = if name.is_empty() { fallback } else { name };
    format!("Corsair {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn void_status() {
        assert_eq!(
            parse_void(&[0x64, 0, 0x80 | 60, VOID_CONNECTED, 1]),
            Some(Some(Battery {
                percent: 60,
                charging: ChargeState::Discharging
            }))
        );
        assert_eq!(
            parse_void(&[0x64, 0, 90, VOID_WIRED, 5]).map(|b| b.map(|b| b.charging)),
            Some(Some(ChargeState::Charging))
        );
        assert_eq!(parse_void(&[0x64, 0, 60, 51, 1]), Some(None));
        assert_eq!(parse_void(&[0x64, 0, 60, VOID_CONNECTED, 0]), Some(None));
        assert_eq!(parse_void(&[0x65, 0, 60, VOID_CONNECTED, 1]), None);
    }

    #[test]
    fn bragi_levels() {
        assert_eq!(percent_from_level(1000), Some(100));
        assert_eq!(percent_from_level(940), Some(94));
        assert_eq!(percent_from_level(1), Some(1));
        assert_eq!(percent_from_level(0), None);
        assert_eq!(percent_from_level(1001), None);
    }

    #[test]
    fn bragi_replies() {
        // 0x03AC = 940, from a HeadsetControl capture.
        let headset = [0x01, 0x01, 0x02, 0x00, 0xAC, 0x03, 0x00];
        assert_eq!(parse_bragi(&headset, true, BRAGI_CHILD), Some(Some(940)));
        let unnumbered = [0x00, 0x01, 0x01, 0x02, 0x00, 0xAC, 0x03];
        assert_eq!(parse_bragi(&unnumbered, true, BRAGI_CHILD), Some(Some(940)));
        let mouse = [0x00, BRAGI_CHILD, 0x02, 0x00, 0xE8, 0x03, 0x00];
        assert_eq!(parse_bragi(&mouse, false, BRAGI_CHILD), Some(Some(1000)));
        assert_eq!(parse_bragi(&mouse, false, BRAGI_SELF), None);
        let unsupported = [0x00, BRAGI_CHILD, 0x02, 0x05, 0x00, 0x00, 0x00];
        assert_eq!(parse_bragi(&unsupported, false, BRAGI_CHILD), Some(None));
    }

    #[test]
    fn nxp_steps() {
        let mut r = vec![0x00, 0x0E, 0x50, 0, 0, 3, 2];
        r.resize(64, 0);
        assert_eq!(
            parse_nxp(&r),
            Some(Some(Battery {
                percent: 75,
                charging: ChargeState::Charging
            }))
        );
        r[1] = 0x0F;
        assert_eq!(parse_nxp(&r), None);
    }

    #[test]
    fn names() {
        assert_eq!(
            display_name("CORSAIR HS80 RGB Wireless", "x"),
            "Corsair HS80 RGB Wireless"
        );
        assert_eq!(display_name(" ", "K63 Wireless"), "Corsair K63 Wireless");
    }
}
