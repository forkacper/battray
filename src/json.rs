//! The device list as JSON for widgets and scripts: `devices.json` in the data folder,
//! written after every poll, and the output of `battray --json`.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use crate::devices::{ChargeState, DeviceKind};
use crate::worker::DeviceState;

/// The JSON document for `devices`, polled at `updated` (Unix seconds).
pub fn render(devices: &[DeviceState], updated: u64) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "{{\n  \"version\": \"{}\",\n  \"updated\": {updated},\n  \"devices\": [",
        env!("CARGO_PKG_VERSION")
    );
    for (i, d) in devices.iter().enumerate() {
        let kind = match d.kind {
            DeviceKind::Mouse => "mouse",
            DeviceKind::Keyboard => "keyboard",
            DeviceKind::Gamepad => "gamepad",
            DeviceKind::Headset => "headset",
            DeviceKind::Other => "other",
        };
        let (level, state) = match d.battery {
            Some(b) => {
                let state = match b.charging {
                    ChargeState::Discharging => "discharging",
                    ChargeState::Charging => "charging",
                    ChargeState::Full => "full",
                    ChargeState::Unknown => "unknown",
                };
                (b.percent.to_string(), format!("\"{state}\""))
            }
            None => ("null".to_owned(), "null".to_owned()),
        };
        let minutes = d.time_left.map_or_else(
            || "null".to_owned(),
            |left| (left.as_secs() / 60).to_string(),
        );
        let _ = write!(
            out,
            "{}\n    {{\n      \"id\": {},\n      \"name\": {},\n      \"kind\": \"{kind}\",\n      \"level\": {level},\n      \"state\": {state},\n      \"fresh\": {},\n      \"time_left_minutes\": {minutes}\n    }}",
            if i == 0 { "" } else { "," },
            string(&d.id),
            string(&d.name),
            d.fresh
        );
    }
    out.push_str(if devices.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    out
}

/// Writes the document through a temporary file, so readers never see half of it.
pub fn save(path: &Path, devices: &[DeviceState], updated: u64) -> io::Result<()> {
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, render(devices, updated))?;
    fs::rename(&temp, path)
}

/// A JSON string literal.
fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::devices::Battery;

    fn device(battery: Option<Battery>, time_left: Option<Duration>) -> DeviceState {
        DeviceState {
            id: r"logitech:USB\VID_046D:1".to_owned(),
            name: "PRO \"X\" 2".to_owned(),
            kind: DeviceKind::Mouse,
            battery,
            fresh: battery.is_some(),
            time_left,
            history: Vec::new(),
        }
    }

    #[test]
    fn renders_devices() {
        let battery = Battery {
            percent: 54,
            charging: ChargeState::Discharging,
        };
        let devices = [
            device(Some(battery), Some(Duration::from_secs(3 * 3600 + 59))),
            device(None, None),
        ];
        let json = render(&devices, 1_764_800_000);
        assert!(json.contains("\"updated\": 1764800000,"));
        assert!(json.contains(r#""id": "logitech:USB\\VID_046D:1","#));
        assert!(json.contains(r#""name": "PRO \"X\" 2","#));
        assert!(json.contains("\"level\": 54,\n      \"state\": \"discharging\","));
        assert!(json.contains("\"time_left_minutes\": 180\n"));
        assert!(json.contains("\"level\": null,\n      \"state\": null,"));
        assert!(json.contains("\"fresh\": false,"));
        assert!(json.ends_with("    }\n  ]\n}\n"));
    }

    #[test]
    fn renders_an_empty_list() {
        assert!(render(&[], 0).ends_with("\"devices\": []\n}\n"));
    }

    #[test]
    fn escapes_control_characters() {
        assert_eq!(string("a\u{1}b\tc"), r#""a\u0001b\tc""#);
    }
}
