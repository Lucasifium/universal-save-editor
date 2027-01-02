//! Play time, written the same way for every game ("15 h 17 min"), whatever unit a save counts it in.

use crate::i18n::{tr, trf};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

/// The captions a play time goes by when its unit follows in brackets ("Play time (seconds)").
const NAMES: [&str; 11] =
    ["Play time", "Playtime", "Playing time", "Time played", "Game time", "Time in game", "Time in the game", "Time logged in", "Time in runs", "Run time", "Time alive"];

/// Captions that name their unit in words.
const WORDED: [(&str, f64); 12] = [
    ("Play time hours", 3600.0),
    ("Play time minutes", 60.0),
    ("Play time seconds", 1.0),
    ("Hours played", 3600.0),
    ("Hours used", 3600.0),
    ("Minutes played", 60.0),
    ("Seconds played", 1.0),
    ("Seconds alive", 1.0),
    ("Seconds survived", 1.0),
    ("Playing time: hours", 3600.0),
    ("Playing time: minutes", 60.0),
    ("Playing time: seconds", 1.0),
];

/// The seconds in one unit of the value captioned `label` (in English), when that is a play time.
pub fn unit(label: &str) -> Option<f64> {
    if let Some((_, secs)) = WORDED.iter().find(|(l, _)| *l == label) {
        return Some(*secs);
    }
    let (name, unit) = label.split_once(" (")?;
    if !NAMES.contains(&name) {
        return None;
    }
    Some(match unit.strip_suffix(')')? {
        "s" | "seconds" => 1.0,
        "minutes" => 60.0,
        "hours" => 3600.0,
        "milliseconds" => 1e-3,
        "microseconds" => 1e-6,
        // .NET counts time in steps of 100 nanoseconds.
        "ticks" => 1e-7,
        "1/60 s" | "frames, 60 a second" | "frames, 60 per second" => 1.0 / 60.0,
        "frames, 30 a second" | "frames, 30 per second" => 1.0 / 30.0,
        _ => return None,
    })
}

/// The caption a play time is shown under, without the unit the save counts in.
/// A time named after something else, such as a level, keeps its name.
pub fn caption(label: &str) -> &str {
    if ["Time alive", "Seconds alive", "Seconds survived"].iter().any(|n| label.starts_with(n)) {
        crate::i18n::tx("Time alive")
    } else if label.starts_with("Time in runs") || label.starts_with("Run time") {
        crate::i18n::tx("Time in runs")
    } else if unit(label).is_some() || NAMES.contains(&label) {
        "Play time"
    } else {
        label
    }
}

/// "15 h 17 min", and "12 min" below an hour.
pub fn text(secs: f64) -> String {
    let mins = minutes(secs);
    if mins < 60 { trf("{0} min", &[&mins]) } else { trf("{0} h {1} min", &[&(mins / 60), &(mins % 60)]) }
}

/// "15 h 17 min played", for the line under a header's title.
pub fn played(secs: f64) -> String {
    trf("{0} played", &[&text(secs)])
}

/// A time a reader or a game wrote out ("15:17:04") in the usual form; other text stays.
pub fn rewrite(time: &str) -> String {
    parse(time).map_or_else(|| time.to_string(), text)
}

/// `line` without its play time, where its parts are joined with a middle dot.
pub fn left_out(line: &str) -> String {
    let (before, after) = tr("{0} played").split_once("{0}").unwrap_or_default();
    // The words of a time without its numbers: "h  min" or "min".
    let bare = |s: &str| s.replace(|c: char| c.is_ascii_digit(), "");
    let times = [bare(&text(0.0)), bare(&text(3600.0))];
    let is_time = |p: &str| {
        let time = p.trim().strip_prefix(before).and_then(|r| r.strip_suffix(after));
        time.is_some_and(|t| t.contains(|c: char| c.is_ascii_digit()) && times.contains(&bare(t)))
    };
    line.split("  \u{00B7}  ").filter(|p| !is_time(p)).collect::<Vec<_>>().join("  \u{00B7}  ")
}

/// The whole minutes in `secs`. A time kept in hours can land a little under the minute it stands
/// for.
fn minutes(secs: f64) -> u64 {
    ((secs + 0.5) / 60.0).floor().max(0.0) as u64
}

/// Whether a save can really have been played for this long.
fn likely(secs: f64) -> bool {
    (0.0..1e9).contains(&secs)
}

/// The seconds in a time a reader or a game wrote out: "15:17" (hours and minutes), "15:17:04",
/// "15h 17m" or "0h12m09s", with days in front where it has them.
fn parse(text: &str) -> Option<f64> {
    let t = text.trim();
    let whole = |s: &str| s.trim().parse::<u32>().ok().map(f64::from);
    if t.contains(':') {
        let parts = t.split(':').map(whole).collect::<Option<Vec<f64>>>()?;
        return match parts[..] {
            [h, m] => Some(h * 3600.0 + m * 60.0),
            [h, m, s] => Some(h * 3600.0 + m * 60.0 + s),
            _ => None,
        };
    }
    let (mut secs, mut digits, mut any) = (0.0, String::new(), false);
    for c in t.chars() {
        let unit = match c {
            '0'..='9' => {
                digits.push(c);
                continue;
            }
            ' ' => continue,
            'd' => 86_400.0,
            'h' => 3600.0,
            'm' => 60.0,
            's' => 1.0,
            _ => return None,
        };
        secs += whole(&std::mem::take(&mut digits))? * unit;
        any = true;
    }
    (any && digits.is_empty()).then_some(secs)
}

/// What a value captioned `label` shows as, when it is a time the save or its reader wrote out.
fn written(label: &str, v: &Value) -> Option<f64> {
    (NAMES.contains(&label)).then(|| parse(v.as_str()?)).flatten()
}

/// How one place in the save holds a play time.
#[derive(Clone, Debug, PartialEq)]
pub enum Time {
    /// A count, with the seconds in one of it.
    Count(f64),
    /// Text that reads as this many seconds.
    Text(f64),
    /// Whole hours, with the minutes at another place.
    Clock(String),
}

/// What the value at `p`, captioned `label`, is when it is a play time.
pub fn at(root: &Value, label: &str, p: &str) -> Option<Time> {
    let v = root.pointer(p)?;
    if let Some(secs) = written(label, v) {
        return Some(Time::Text(secs));
    }
    // A list of levels names each time after its level; the save's own name for it has the unit.
    let per = unit(label).or_else(|| unit(&p.rsplit('/').next()?.replace("~1", "/")))?;
    let n = v.as_f64()?;
    if per == 3600.0 && !v.is_f64() {
        if let Some(m) = beside(root, p, "minutes") {
            return Some(Time::Clock(m));
        }
    }
    likely(n * per).then_some(Time::Count(per))
}

/// Where the save keeps the minutes or seconds that go with the whole hours at `p`.
fn beside(root: &Value, p: &str, unit: &str) -> Option<String> {
    let (dir, key) = p.rsplit_once('/')?;
    let (from, to) = if key.contains("Hours") { ("Hours", format!("{}{}", unit[..1].to_uppercase(), &unit[1..])) } else { ("hours", unit.to_string()) };
    let other = format!("{dir}/{}", key.replace(from, &to));
    let part = root.pointer(&other).filter(|_| key.contains(from))?;
    part.as_u64().filter(|n| *n < 60).map(|_| other)
}

/// The minutes and seconds shown with the hours at `p`, which get no row of their own.
pub fn parts(root: &Value, label: &str, p: &str) -> Vec<String> {
    match at(root, label, p) {
        Some(Time::Clock(m)) => std::iter::once(m).chain(beside(root, p, "seconds")).collect(),
        _ => vec![],
    }
}

thread_local! {
    /// The play times of the editor being drawn, by their place in the save.
    static TIMES: RefCell<HashMap<String, Time>> = RefCell::default();
}

/// Forgets the play times of the editor drawn before.
pub fn clear() {
    TIMES.with(|t| t.borrow_mut().clear());
}

/// Notes what stands at `p` by its caption, and returns the caption to show.
pub fn note<'a>(root: &Value, label: &'a str, p: &str) -> Option<&'a str> {
    let time = at(root, label, p)?;
    TIMES.with(|t| t.borrow_mut().insert(p.to_string(), time));
    Some(caption(label))
}

/// Notes that the number at `p` counts units of `per` seconds of play.
pub fn note_count(root: &Value, p: &str, per: f64) {
    if root.pointer(p).and_then(Value::as_f64).is_some_and(|n| likely(n * per)) {
        TIMES.with(|t| t.borrow_mut().insert(p.to_string(), Time::Count(per)));
    }
}

pub fn noted(p: &str) -> Option<Time> {
    TIMES.with(|t| t.borrow().get(p).cloned())
}

/// The words around the hours and the minutes in this language: before, between and after.
pub fn words() -> [String; 3] {
    let pattern = tr("{0} h {1} min");
    let (before, rest) = pattern.split_once("{0}").unwrap_or(("", pattern));
    let (between, after) = rest.split_once("{1}").unwrap_or((rest, ""));
    [before, between, after].map(|s| s.trim().to_string())
}

/// A time a save counts only in whole hours.
pub fn hours_only(v: &Value, per: f64) -> bool {
    per == 3600.0 && !v.is_f64()
}

/// The time `v` stands for, written out.
pub fn shown(time: &Time, root: &Value, v: &Value) -> Option<String> {
    Some(match time {
        Time::Text(secs) => text(*secs),
        Time::Count(per) if hours_only(v, *per) => trf("{0} h", &[&v.as_i64()?]),
        Time::Count(per) => text(v.as_f64()? * per),
        Time::Clock(m) => text(v.as_f64()? * 3600.0 + root.pointer(m)?.as_f64()? * 60.0),
    })
}

/// The hours and the minutes of `v`, which counts units of `per` seconds.
pub fn split(v: f64, per: f64) -> (i64, i64) {
    let mins = minutes(v * per) as i64;
    (mins / 60, mins % 60)
}

/// `v` with `more` minutes added. The seconds the save keeps beyond the minute stay.
pub fn plus(v: &Value, per: f64, more: i64) -> Value {
    let by = more as f64 * 60.0 / per;
    match (v.as_i64(), v.as_f64()) {
        (Some(n), _) => Value::from(n.saturating_add(by.round() as i64).max(0)),
        (None, Some(n)) => Value::from((n + by).max(0.0)),
        _ => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_unit_reads_the_same() {
        crate::i18n::set(Some("en"));
        for (label, v) in [
            ("Play time (seconds)", json!(55_020)),
            ("Play time (minutes)", json!(917)),
            ("Play time (hours)", json!(55_020.0 / 3600.0)),
            ("Hours played", json!(55_020.0 / 3600.0)),
            ("Play time (milliseconds)", json!(55_020_000)),
            ("Play time (ticks)", json!(550_200_000_000_i64)),
            ("Play time (frames, 60 a second)", json!(3_301_200)),
            ("Playtime (1/60 s)", json!(3_301_200)),
        ] {
            assert_eq!(text(v.as_f64().unwrap() * unit(label).unwrap()), "15 h 17 min", "{label}");
        }
        for written in ["15:17", "15:17:04", "15h 17m", "0d 15h 17m", "15h17m09s"] {
            assert_eq!(text(parse(written).unwrap()), "15 h 17 min", "{written}");
        }
        assert_eq!(text(725.0), "12 min");
        assert_eq!(text(7380.0), "2 h 3 min");
    }

    #[test]
    fn the_line_under_a_title_can_do_without_the_time() {
        crate::i18n::set(Some("en"));
        let dot = "  \u{00B7}  ";
        assert_eq!(left_out(&format!("Day 3{dot}{}{dot}Hard", played(7380.0))), format!("Day 3{dot}Hard"));
        assert_eq!(left_out(&format!("Day 3{dot}{}", played(600.0))), "Day 3");
        assert_eq!(left_out("Never played"), "Never played");
    }

    #[test]
    fn other_counts_are_left_alone() {
        for label in ["Times played", "Games played", "Days played", "Best time (seconds)", "Play time", "Time", "Fastest victory (seconds)"] {
            assert_eq!(unit(label), None, "{label}");
        }
        // No unit known for the number, or not a time at all.
        assert_eq!(at(&json!({"t": 55_020}), "Play time", "/t"), None);
        assert_eq!(at(&json!({"t": "unknown"}), "Play time", "/t"), None);
        assert_eq!(at(&json!({"t": -5}), "Play time (seconds)", "/t"), None);
        assert_eq!(at(&json!({"t": 1e12}), "Play time (seconds)", "/t"), None);
    }

    #[test]
    fn a_time_named_after_its_level_keeps_that_name() {
        let root = json!({"Witchyworld": {"Playtime (seconds)": 725}, "Play time hours": 15, "Play time minutes": 17});
        assert_eq!(at(&root, "Witchyworld", "/Witchyworld/Playtime (seconds)"), Some(Time::Count(1.0)));
        assert_eq!(caption("Witchyworld"), "Witchyworld");
        assert_eq!(at(&root, "Play time hours", "/Play time hours"), Some(Time::Clock("/Play time minutes".into())));
        assert_eq!(caption("Play time hours"), "Play time");
    }

    #[test]
    fn a_changed_hour_or_minute_keeps_the_rest() {
        let secs = json!(55_037);
        assert_eq!(split(55_037.0, 1.0), (15, 17));
        assert_eq!(plus(&secs, 1.0, 60), json!(58_637));
        assert_eq!(plus(&secs, 1.0, -17), json!(54_017));
        assert_eq!(plus(&secs, 1.0, -10_000), json!(0));
        assert_eq!(plus(&json!(100), 60.0, 5), json!(105));
        assert_eq!(plus(&json!(7_200_000), 1e-3, 1), json!(7_260_000));
        assert!((plus(&json!(1.5), 3600.0, 30).as_f64().unwrap() - 2.0).abs() < 1e-9);
        // The hour and the minute read back as they were typed, also from hours and frames.
        for per in [3600.0, 60.0, 1.0, 1.0 / 60.0, 1.0 / 30.0, 1e-3] {
            for mins in 0..3000_i64 {
                let v = plus(&json!(0.0), per, mins);
                assert_eq!(split(v.as_f64().unwrap(), per), (mins / 60, mins % 60), "{mins} minutes at {per}");
            }
        }
    }

    #[test]
    fn hours_and_minutes_kept_apart_are_one_time() {
        let root = json!({"Hours played": 15, "Minutes played": 17, "Playing time: hours": 1, "Playing time: minutes": 2, "Playing time: seconds": 3});
        assert_eq!(at(&root, "Hours played", "/Hours played"), Some(Time::Clock("/Minutes played".into())));
        assert_eq!(parts(&root, "Playing time: hours", "/Playing time: hours"), ["/Playing time: minutes", "/Playing time: seconds"]);
        assert_eq!(at(&json!({"Hours played": 15}), "Hours played", "/Hours played"), Some(Time::Count(3600.0)));
    }
}
