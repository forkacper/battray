//! HyperX wireless headsets and mice, over their dongle or USB cable. HyperX belongs to HP
//! now, so newer devices carry HP's vendor ID and older ones Kingston's.
//!
//! Protocol notes come from the HeadsetControl, HyperHeadset and HyperBatteryMonitor
//! projects and from protocol write-ups of the Pulsefire mice. Every family is a request
//! written as an output report and a reply read as an input report that echoes it. Byte
//! offsets below count the report ID, which Windows always puts first, also when it is 0.

use std::collections::HashMap;
use std::io;
use std::time::Duration;

use super::{Battery, ChargeState, DeviceKind, Provider, Reading};
use crate::hid::{Device, DeviceInfo};
use crate::log;

const VENDOR_HP: u16 = 0x03F0;
const VENDOR_KINGSTON: u16 = 0x0951;
/// Replies from a wireless device come over the air, through the dongle.
const TIMEOUT: Duration = Duration::from_millis(1000);

/// Request header of the Kingston Cloud II Wireless and Cloud Flight S.
const KINGSTON_HEADER: [u8; 15] = [
    0x06, 0x00, 0x02, 0x00, 0x9A, 0x00, 0x00, 0x68, 0x4A, 0x8E, 0x0A, 0x00, 0x00, 0x00, 0xBB,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Protocol {
    /// Cloud II Wireless and Cloud Stinger 2 Wireless with HP's vendor ID: `06 FF BB cmd`.
    CloudII,
    /// Cloud II Wireless with Kingston's vendor ID and Cloud Flight S: a long header.
    Kingston,
    /// Cloud Alpha Wireless: `21 BB cmd`.
    Alpha,
    /// Cloud III Wireless and Cloud II Core Wireless: `66 cmd`.
    CloudIII,
    /// Cloud III S Wireless, Cloud Stinger 3 Wireless and Cloud MIX 2: `0C 02 03 01 00 sel`,
    /// with the value meaning "connected" and whether the charge state can be asked for.
    Selector { connected: u8, charging: bool },
    /// NGENUITY devices such as the Pulsefire Haste 2 and Cloud Alpha 2 Wireless: `50 02`.
    Universal,
    /// Pulsefire Dart and the first Pulsefire Haste Wireless: `51`, without a report ID.
    Pulsefire,
}

/// Which HID collection of a device takes the requests.
#[derive(Debug, Clone, Copy)]
enum Target {
    Usage(u16, u16),
    /// Any vendor defined collection on USB interface `mi_XX`.
    Interface(u8),
}

struct Model {
    vid: u16,
    pid: u16,
    name: &'static str,
    kind: DeviceKind,
    protocol: Protocol,
    target: Target,
}

const fn model(
    vid: u16,
    pid: u16,
    name: &'static str,
    kind: DeviceKind,
    protocol: Protocol,
    target: Target,
) -> Model {
    Model {
        vid,
        pid,
        name,
        kind,
        protocol,
        target,
    }
}

const HP: u16 = VENDOR_HP;
const KINGSTON: u16 = VENDOR_KINGSTON;
const HEADSET: DeviceKind = DeviceKind::Headset;
const MOUSE: DeviceKind = DeviceKind::Mouse;
const CLOUD_II: Target = Target::Usage(0xFF90, 0x0303);
const MI_2: Target = Target::Interface(2);
const MI_3: Target = Target::Interface(3);
const MI_5: Target = Target::Interface(5);
const CLOUD_II_P: Protocol = Protocol::CloudII;
const KINGSTON_P: Protocol = Protocol::Kingston;
const ALPHA: Protocol = Protocol::Alpha;
const CLOUD_III: Protocol = Protocol::CloudIII;
const UNIVERSAL: Protocol = Protocol::Universal;
const PULSEFIRE: Protocol = Protocol::Pulsefire;
const SELECTOR: Target = Target::Usage(0x01C0, 0x0001);
const CLOUD_III_S: Protocol = Protocol::Selector {
    connected: 2,
    charging: true,
};
const STINGER_3: Protocol = Protocol::Selector {
    connected: 2,
    charging: false,
};
const MIX_2: Protocol = Protocol::Selector {
    connected: 1,
    charging: false,
};

#[rustfmt::skip]
const MODELS: &[Model] = &[
    model(HP, 0x0696, "Cloud II Wireless", HEADSET, CLOUD_II_P, CLOUD_II),
    model(HP, 0x018B, "Cloud II Wireless", HEADSET, CLOUD_II_P, CLOUD_II),
    model(HP, 0x0D93, "Cloud Stinger 2 Wireless", HEADSET, CLOUD_II_P, MI_3),
    model(KINGSTON, 0x1718, "Cloud II Wireless", HEADSET, KINGSTON_P, MI_3),
    model(KINGSTON, 0x16EA, "Cloud Flight S", HEADSET, KINGSTON_P, MI_5),
    model(KINGSTON, 0x16EB, "Cloud Flight S", HEADSET, KINGSTON_P, MI_5),
    model(HP, 0x098D, "Cloud Alpha Wireless", HEADSET, ALPHA, MI_3),
    model(HP, 0x05B7, "Cloud III Wireless", HEADSET, CLOUD_III, MI_3),
    model(HP, 0x0C9D, "Cloud III Wireless", HEADSET, CLOUD_III, MI_3),
    model(HP, 0x0FCC, "Cloud III Wireless", HEADSET, CLOUD_III, MI_3),
    model(HP, 0x069F, "Cloud II Core Wireless", HEADSET, CLOUD_III, MI_3),
    model(HP, 0x0995, "Cloud II Core Wireless", HEADSET, CLOUD_III, MI_3),
    model(HP, 0x06BE, "Cloud III S Wireless", HEADSET, CLOUD_III_S, SELECTOR),
    model(HP, 0x02CC, "Cloud III S Wireless", HEADSET, CLOUD_III_S, SELECTOR),
    model(HP, 0x01C6, "Cloud Stinger 3 Wireless", HEADSET, STINGER_3, SELECTOR),
    model(HP, 0x03C6, "Cloud Stinger 3 Wireless", HEADSET, STINGER_3, SELECTOR),
    model(HP, 0x0DC5, "Cloud Stinger 3 Wireless", HEADSET, STINGER_3, SELECTOR),
    model(HP, 0x0FAE, "Cloud MIX 2", HEADSET, MIX_2, SELECTOR),
    model(HP, 0x08BE, "Cloud Alpha 2 Wireless", HEADSET, UNIVERSAL, MI_2),
    model(HP, 0x0F98, "Pulsefire Haste 2 Wireless", MOUSE, UNIVERSAL, MI_2),
    model(HP, 0x0AB5, "Pulsefire Haste 2 Core Wireless", MOUSE, UNIVERSAL, MI_2),
    model(HP, 0x0DA0, "Pulsefire Haste 2 Mini", MOUSE, UNIVERSAL, MI_2),
    model(KINGSTON, 0x16E1, "Pulsefire Dart", MOUSE, PULSEFIRE, MI_2),
    model(HP, 0x068E, "Pulsefire Dart", MOUSE, PULSEFIRE, MI_2),
    model(HP, 0x028E, "Pulsefire Haste Wireless", MOUSE, PULSEFIRE, MI_2),
    model(HP, 0x048E, "Pulsefire Haste Wireless", MOUSE, PULSEFIRE, MI_2),
];

/// Asks for the battery. `Ok(None)` means no reply; `Ok(Some(None))` a reply without a
/// level, typically because the device is switched off or out of range of its dongle.
type Answer = io::Result<Option<Option<Battery>>>;

/// Sends `request` and returns the first reply that starts with `echo`, if any.
fn ask(device: &Device, request: &[u8], echo: &[u8]) -> io::Result<Option<Vec<u8>>> {
    device.exchange(request, TIMEOUT, |r| {
        r.starts_with(echo).then(|| r.to_vec())
    })
}

/// Byte `i` of a reply that may be shorter than expected.
fn at(r: &[u8], i: usize) -> u8 {
    r.get(i).copied().unwrap_or(0xFF)
}

impl Protocol {
    fn read(self, device: &Device) -> Answer {
        match self {
            Self::CloudII => read_cloud_ii(device),
            Self::Kingston => read_kingston(device),
            Self::Alpha => read_alpha(device),
            Self::CloudIII => read_cloud_iii(device),
            Self::Selector {
                connected,
                charging,
            } => read_selector(device, connected, charging),
            Self::Universal => {
                let reply = ask(device, &[0x50, 0x02], &[0x51, 0x02])?;
                Ok(reply.map(|r| parse_universal(&r)))
            }
            Self::Pulsefire => device.exchange(&[0x00, 0x51], TIMEOUT, parse_pulsefire),
        }
    }
}

fn read_cloud_ii(device: &Device) -> Answer {
    let Some(level) = ask(device, &[0x06, 0xFF, 0xBB, 0x02], &[0x06, 0xFF, 0xBB, 0x02])? else {
        return Ok(None);
    };
    let charging = ask(device, &[0x06, 0xFF, 0xBB, 0x03], &[0x06, 0xFF, 0xBB, 0x03])?
        .map_or(ChargeState::Unknown, |r| charge_state(at(&r, 4)));
    Ok(Some(battery(at(&level, 7), charging)))
}

fn read_kingston(device: &Device) -> Answer {
    let ask_cmd = |cmd: u8| {
        // Both HeadsetControl and HyperHeadset read input report 6 first; its result
        // does not matter.
        let _ = device.get_input(0x06);
        let mut request = KINGSTON_HEADER.to_vec();
        request.push(cmd);
        ask(device, &request, &[0x0B, 0x00, 0xBB, cmd])
    };
    let Some(link) = ask_cmd(0x01)? else {
        return Ok(None);
    };
    if !matches!(at(&link, 4), 1 | 4) {
        return Ok(Some(None));
    }
    let Some(level) = ask_cmd(0x02)? else {
        return Ok(None);
    };
    let charging = ask_cmd(0x03)?.map_or(ChargeState::Unknown, |r| charge_state(at(&r, 4)));
    Ok(Some(battery(at(&level, 7), charging)))
}

fn read_alpha(device: &Device) -> Answer {
    let Some(link) = ask(device, &[0x21, 0xBB, 0x03], &[0x21, 0xBB, 0x03])? else {
        return Ok(None);
    };
    if at(&link, 3) == 0x01 {
        return Ok(Some(None));
    }
    let Some(level) = ask(device, &[0x21, 0xBB, 0x0B], &[0x21, 0xBB, 0x0B])? else {
        return Ok(None);
    };
    let charging =
        ask(device, &[0x21, 0xBB, 0x0C], &[0x21, 0xBB, 0x0C])?.map_or(ChargeState::Unknown, |r| {
            if at(&r, 3) == 0x01 {
                ChargeState::Charging
            } else {
                ChargeState::Discharging
            }
        });
    Ok(Some(battery(at(&level, 3), charging)))
}

fn read_cloud_iii(device: &Device) -> Answer {
    let Some(link) = ask(device, &[0x66, 0x82], &[0x66, 0x82])? else {
        return Ok(None);
    };
    if at(&link, 2) != 0x01 {
        return Ok(Some(None));
    }
    let Some(level) = ask(device, &[0x66, 0x89], &[0x66, 0x89])? else {
        return Ok(None);
    };
    // A voltage of 0 marks a headset that is powering off.
    if at(&level, 2) == 0 && at(&level, 3) == 0 {
        return Ok(Some(None));
    }
    let charging = ask(device, &[0x66, 0x8A], &[0x66, 0x8A])?
        .map_or(ChargeState::Unknown, |r| charge_state(at(&r, 2)));
    Ok(Some(battery(at(&level, 4), charging)))
}

fn read_selector(device: &Device, connected: u8, with_charging: bool) -> Answer {
    let query = |selector: u8| -> io::Result<Option<u8>> {
        let request = [0x0C, 0x02, 0x03, 0x01, 0x00, selector];
        Ok(ask(device, &request, &request)?.map(|r| at(&r, 6)))
    };
    let Some(link) = query(0x02)? else {
        return Ok(None);
    };
    if link != connected {
        return Ok(Some(None));
    }
    let Some(level) = query(0x06)? else {
        return Ok(None);
    };
    let charging = if with_charging {
        query(0x48)?.map_or(ChargeState::Unknown, charge_state)
    } else {
        ChargeState::Unknown
    };
    Ok(Some(battery(level, charging)))
}

/// `[0x51, 0x02, percent, charge state, …]`.
fn parse_universal(r: &[u8]) -> Option<Battery> {
    battery(at(r, 2), charge_state(at(r, 3)))
}

/// `[0x00, 0x51, 0x00, 0x00, model, percent, cable, …]`, where `model` is 0x03 for the
/// Dart and 0x09 for the Haste. Other replies carry no level, e.g. while the mouse sleeps.
fn parse_pulsefire(report: &[u8]) -> Option<Option<Battery>> {
    let r = match report {
        [0x00, 0x51, ..] => &report[1..],
        _ => report,
    };
    if r.first() != Some(&0x51) {
        return None;
    }
    let &[0x51, 0x00, 0x00, 0x03 | 0x09, percent, cable, ..] = r else {
        return Some(None);
    };
    Some(match (percent, cable) {
        (_, 2) => Some(Battery {
            percent: 100,
            charging: ChargeState::Full,
        }),
        (0 | 0xFF, _) => None,
        _ => battery(percent, charge_state(cable)),
    })
}

/// The charge state byte most families share: 0 on battery, 1 charging, 2 full.
fn charge_state(value: u8) -> ChargeState {
    match value {
        0 => ChargeState::Discharging,
        1 => ChargeState::Charging,
        2 => ChargeState::Full,
        _ => ChargeState::Unknown,
    }
}

/// A battery from a percent byte, or `None` when it is out of range.
fn battery(percent: u8, charging: ChargeState) -> Option<Battery> {
    (percent <= 100).then_some(Battery { percent, charging })
}

#[derive(Default)]
pub struct HyperX {
    /// The collection that answered last time, keyed by vendor and product ID, tried first.
    answered: HashMap<(u16, u16), String>,
}

impl Provider for HyperX {
    fn name(&self) -> &'static str {
        "hyperx"
    }

    fn poll(&mut self, hid: &[DeviceInfo], out: &mut Vec<Reading>) {
        let mut ids: Vec<(u16, u16)> = hid
            .iter()
            .filter(|i| matches!(i.vendor_id, VENDOR_HP | VENDOR_KINGSTON))
            .map(|i| (i.vendor_id, i.product_id))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        self.answered.retain(|id, _| ids.contains(id));

        for (vid, pid) in ids {
            let Some(model) = MODELS.iter().find(|m| m.vid == vid && m.pid == pid) else {
                continue;
            };
            let mut candidates: Vec<&DeviceInfo> = hid
                .iter()
                .filter(|i| {
                    i.vendor_id == vid
                        && i.product_id == pid
                        && i.output_len >= 2
                        && matches_target(i, model.target)
                })
                .collect();
            let Some(&first) = candidates.first() else {
                continue;
            };
            if let Some(path) = self.answered.get(&(vid, pid)) {
                candidates.sort_by_key(|i| i.path != *path);
            }

            let mut battery = None;
            for info in candidates {
                let answer = Device::open(info).and_then(|d| model.protocol.read(&d));
                match answer {
                    Ok(Some(b)) => {
                        battery = b;
                        if self
                            .answered
                            .insert((vid, pid), info.path.clone())
                            .is_none()
                        {
                            log!("hyperx: found {vid:04X}:{pid:04X} on {}", info.path);
                        }
                        break;
                    }
                    Ok(None) => {}
                    Err(e) => log!("hyperx: battery read on {} failed: {e}", info.path),
                }
            }

            let id = if first.parent.is_empty() {
                &first.path
            } else {
                &first.parent
            };
            out.push(Reading {
                id: format!("hyperx:{id}"),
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

/// The product name the device reports, without the brand, or `fallback`.
fn display_name(product: &str, fallback: &str) -> String {
    let name = product.trim();
    let name = name.strip_prefix("HyperX").unwrap_or(name);
    let name = name.strip_prefix("HP, Inc").unwrap_or(name).trim();
    let name = if name.is_empty() { fallback } else { name };
    format!("HyperX {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_is_listed_once() {
        for (i, m) in MODELS.iter().enumerate() {
            assert!(
                MODELS[i + 1..]
                    .iter()
                    .all(|o| (o.vid, o.pid) != (m.vid, m.pid)),
                "{:04X}:{:04X}",
                m.vid,
                m.pid
            );
        }
    }

    #[test]
    fn universal_reply() {
        assert_eq!(
            parse_universal(&[0x51, 0x02, 87, 1, 0, 0]),
            Some(Battery {
                percent: 87,
                charging: ChargeState::Charging
            })
        );
        assert_eq!(parse_universal(&[0x51, 0x02, 0xFF, 0xFF]), None);
    }

    #[test]
    fn pulsefire_replies() {
        let dart = [0x00, 0x51, 0x00, 0x00, 0x03, 64, 0x00, 0x00];
        assert_eq!(
            parse_pulsefire(&dart),
            Some(Some(Battery {
                percent: 64,
                charging: ChargeState::Discharging
            }))
        );
        // The same without the report ID byte.
        assert_eq!(parse_pulsefire(&dart[1..]), parse_pulsefire(&dart));
        let full = [0x00, 0x51, 0x00, 0x00, 0x09, 0xFF, 0x02];
        assert_eq!(
            parse_pulsefire(&full).flatten().map(|b| b.charging),
            Some(ChargeState::Full)
        );
        let asleep = [0x00, 0x51, 0x00, 0x02, 0xEC, 0x05, 0x00];
        assert_eq!(parse_pulsefire(&asleep), Some(None));
        assert_eq!(parse_pulsefire(&[0x00, 0xFF, 0x03]), None);
    }

    #[test]
    fn names() {
        assert_eq!(
            display_name("HyperX Cloud III Wireless", "x"),
            "HyperX Cloud III Wireless"
        );
        assert_eq!(display_name("", "Pulsefire Dart"), "HyperX Pulsefire Dart");
    }
}
