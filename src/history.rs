//! Battery level history per device, kept in `history.tsv`, and the time left on
//! the current charge estimated from it.
//!
//! A sample is stored only when the level or the charge state changes. Each line is
//! `time<TAB>percent<TAB>state<TAB>exact<TAB>device id`, with the time in Unix seconds.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::devices::{Battery, ChargeState};
use crate::log;

/// Samples older than this are dropped.
const RETENTION: u64 = 30 * 24 * 3600;
/// A change counts as exact when the previous level was seen at most this long ago,
/// so its time is known to within one poll (the longest interval is 15 minutes).
const EXACT_WINDOW: u64 = 20 * 60;
/// Some devices derive the level from the voltage, which wobbles by a point or two.
/// A larger rise means the device was charged.
const JITTER: u8 = 5;
/// The estimate needs at least this much observed discharge.
const MIN_SPAN: u64 = 3600;
const MIN_DROP: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    /// Unix seconds.
    pub time: u64,
    pub percent: u8,
    pub charging: ChargeState,
    /// Whether the level changed at `time`, rather than at some point since the
    /// device was last seen.
    pub exact: bool,
}

pub struct History {
    path: PathBuf,
    tracks: HashMap<String, Vec<Sample>>,
    /// When each device last answered while this process has been running.
    last_seen: HashMap<String, u64>,
}

impl History {
    /// Loads the history and drops samples past the retention period.
    pub fn load(path: PathBuf) -> Self {
        let mut tracks: HashMap<String, Vec<Sample>> = HashMap::new();
        let cutoff = now().saturating_sub(RETENTION);
        if let Ok(text) = fs::read_to_string(&path) {
            for (id, sample) in text.lines().filter_map(parse_line) {
                if sample.time >= cutoff {
                    tracks.entry(id.to_owned()).or_default().push(sample);
                }
            }
        }
        for samples in tracks.values_mut() {
            samples.sort_by_key(|s| s.time);
        }
        let history = Self {
            path,
            tracks,
            last_seen: HashMap::new(),
        };
        history.rewrite();
        history
    }

    /// Records a battery reading from a device that just answered.
    pub fn record(&mut self, id: &str, battery: Battery) {
        let time = now();
        let exact = self
            .last_seen
            .insert(id.to_owned(), time)
            .is_some_and(|seen| time.saturating_sub(seen) <= EXACT_WINDOW);
        let samples = self.tracks.entry(id.to_owned()).or_default();
        if samples
            .last()
            .is_some_and(|s| s.percent == battery.percent && s.charging == battery.charging)
        {
            return;
        }
        let sample = Sample {
            time,
            percent: battery.percent,
            charging: battery.charging,
            exact,
        };
        samples.push(sample);
        let expired = samples
            .iter()
            .take_while(|s| s.time < time.saturating_sub(RETENTION))
            .count();
        samples.drain(..expired);
        self.append(id, &sample);
    }

    /// Estimated time until the device runs flat, if it is discharging and enough
    /// of the current charge has been observed.
    pub fn time_left(&self, id: &str) -> Option<Duration> {
        time_left(self.tracks.get(id)?).map(Duration::from_secs)
    }

    /// Samples since `since`, led by the last one before it, which gives the level
    /// at `since`.
    pub fn recent(&self, id: &str, since: u64) -> Vec<Sample> {
        let Some(samples) = self.tracks.get(id) else {
            return Vec::new();
        };
        let first = samples.partition_point(|s| s.time < since);
        samples[first.saturating_sub(1)..].to_vec()
    }

    fn append(&self, id: &str, sample: &Sample) {
        let result = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut file| file.write_all(format_line(id, sample).as_bytes()));
        if let Err(e) = result {
            log!("cannot write {}: {e}", self.path.display());
        }
    }

    /// Writes the file again without the expired samples.
    fn rewrite(&self) {
        let mut text = String::new();
        for (id, samples) in &self.tracks {
            for sample in samples {
                text.push_str(&format_line(id, sample));
            }
        }
        if let Err(e) = fs::write(&self.path, text) {
            log!("cannot write {}: {e}", self.path.display());
        }
    }
}

/// Unix seconds.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn is_charging(state: ChargeState) -> bool {
    matches!(state, ChargeState::Charging | ChargeState::Full)
}

/// Seconds left on the current charge, from the discharge rate since it began.
///
/// Only changes whose time is known count: a drop to a new low seen while the device
/// was being polled, or the moment it came off the charger. Time while the computer
/// was off or the device asleep is included, so the estimate reflects how the device
/// is actually used.
fn time_left(samples: &[Sample]) -> Option<u64> {
    let last = samples.last()?;
    if is_charging(last.charging) {
        return None;
    }
    // The current discharge starts after the last charging sample or jump up.
    let mut start = samples.len() - 1;
    while start > 0 {
        let (prev, cur) = (&samples[start - 1], &samples[start]);
        if is_charging(prev.charging) || cur.percent > prev.percent.saturating_add(JITTER) {
            break;
        }
        start -= 1;
    }
    let run = &samples[start..];
    let unplugged = start > 0 && is_charging(samples[start - 1].charging) && run[0].exact;
    let mut anchors = Vec::new();
    if unplugged {
        anchors.push(run[0]);
    }
    let mut low = run[0].percent;
    for sample in &run[1..] {
        if sample.percent < low {
            low = sample.percent;
            if sample.exact {
                anchors.push(*sample);
            }
        }
    }
    let (first, latest) = (anchors.first()?, anchors.last()?);
    let span = latest.time - first.time;
    let drop = first.percent - latest.percent;
    if span < MIN_SPAN || drop < MIN_DROP {
        return None;
    }
    Some(u64::from(low) * span / u64::from(drop))
}

/// "under an hour", "about 5 hours", "about 3 days".
pub fn describe(left: Duration) -> String {
    let hours = left.as_secs() / 3600;
    match hours {
        0 => "under an hour".to_owned(),
        1 => "about an hour".to_owned(),
        h if h < 48 => format!("about {h} hours"),
        h if h < 24 * 60 => format!("about {} days", (h + 12) / 24),
        _ => "over 2 months".to_owned(),
    }
}

fn format_line(id: &str, s: &Sample) -> String {
    let state = match s.charging {
        ChargeState::Discharging => 'd',
        ChargeState::Charging => 'c',
        ChargeState::Full => 'f',
        ChargeState::Unknown => 'u',
    };
    format!(
        "{}\t{}\t{state}\t{}\t{id}\n",
        s.time,
        s.percent,
        u8::from(s.exact)
    )
}

fn parse_line(line: &str) -> Option<(&str, Sample)> {
    let mut fields = line.splitn(5, '\t');
    let time = fields.next()?.parse().ok()?;
    let percent = fields.next()?.parse::<u8>().ok().filter(|&p| p <= 100)?;
    let charging = match fields.next()? {
        "d" => ChargeState::Discharging,
        "c" => ChargeState::Charging,
        "f" => ChargeState::Full,
        "u" => ChargeState::Unknown,
        _ => return None,
    };
    let exact = fields.next()? == "1";
    let id = fields.next().filter(|id| !id.is_empty())?;
    Some((
        id,
        Sample {
            time,
            percent,
            charging,
            exact,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3600;

    fn s(hours: u64, percent: u8, charging: ChargeState, exact: bool) -> Sample {
        Sample {
            time: 1_000_000 + hours * HOUR,
            percent,
            charging,
            exact,
        }
    }

    fn d(hours: u64, percent: u8) -> Sample {
        s(hours, percent, ChargeState::Discharging, true)
    }

    #[test]
    fn line_round_trip() {
        let sample = s(1, 42, ChargeState::Charging, true);
        let line = format_line(r"logitech:USB\VID_046D:1", &sample);
        let (id, parsed) = parse_line(line.trim_end()).expect("valid line");
        assert_eq!(id, r"logitech:USB\VID_046D:1");
        assert_eq!(parsed, sample);
        assert!(parse_line("12\t101\td\t1\tx").is_none());
        assert!(parse_line("12\t50\tz\t1\tx").is_none());
        assert!(parse_line("12\t50\td\t1\t").is_none());
    }

    #[test]
    fn rate_from_new_lows() {
        // 10 points in 10 hours, so 60 points last 60 hours.
        let samples = [d(0, 80), d(5, 75), d(10, 70), d(15, 65), d(20, 60)];
        assert_eq!(time_left(&samples), Some(60 * HOUR));
    }

    #[test]
    fn first_sample_is_not_an_anchor() {
        // The level may have been 80 for long before battray saw it.
        let samples = [d(0, 80), d(10, 70)];
        assert_eq!(time_left(&samples), None);
    }

    #[test]
    fn unplugging_is_an_anchor() {
        let samples = [s(0, 100, ChargeState::Full, true), d(1, 100), d(11, 90)];
        assert_eq!(time_left(&samples), Some(90 * HOUR));
    }

    #[test]
    fn changes_after_a_gap_are_not_anchors() {
        let samples = [
            d(0, 90),
            d(1, 89),
            s(30, 70, ChargeState::Discharging, false),
            d(31, 69),
        ];
        // Anchors at 89 (hour 1) and 69 (hour 31): 20 points in 30 hours.
        assert_eq!(time_left(&samples), Some(69 * 30 * HOUR / 20));
    }

    #[test]
    fn wobble_does_not_restart_the_discharge() {
        let samples = [d(0, 80), d(2, 78), d(3, 79), d(6, 76), d(7, 77)];
        // Anchors at 78 and 76 over 4 hours; the current low is 76.
        assert_eq!(time_left(&samples), Some(76 * 4 * HOUR / 2));
    }

    #[test]
    fn charging_restarts_the_discharge() {
        let samples = [
            d(0, 50),
            d(10, 40),
            d(20, 30),
            s(21, 30, ChargeState::Charging, true),
            s(23, 100, ChargeState::Full, true),
            d(24, 100),
            d(24, 99),
        ];
        assert_eq!(time_left(&samples), None);
        let jumped = [d(0, 50), d(10, 40), d(20, 30), d(30, 90), d(31, 89)];
        assert_eq!(time_left(&jumped), None);
    }

    #[test]
    fn no_estimate_while_charging_or_too_early() {
        let charging = [d(0, 80), d(10, 70), s(11, 70, ChargeState::Charging, true)];
        assert_eq!(time_left(&charging), None);
        let short = [d(0, 80), d(0, 79), d(0, 78)];
        assert_eq!(time_left(&short), None);
        assert_eq!(time_left(&[]), None);
    }

    #[test]
    fn descriptions() {
        let h = |n| Duration::from_secs(n * HOUR);
        assert_eq!(describe(Duration::from_secs(1800)), "under an hour");
        assert_eq!(describe(h(1)), "about an hour");
        assert_eq!(describe(h(30)), "about 30 hours");
        assert_eq!(describe(h(60)), "about 3 days");
        assert_eq!(describe(h(24 * 61)), "over 2 months");
    }
}
