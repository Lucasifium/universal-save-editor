//! The highest values games allow, for fields whose save format has no say in it (`data/limits.tsv`):
//! a JSON save takes any number, but the game stops counting coins at 9,999.

use serde_json::Value;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

/// A pointer, where a `*` step stands for any key and `=?name=value` for the entry whose field
/// `name` holds that text, and the most the game allows there.
type Limit = (&'static str, i64);

fn all() -> &'static HashMap<&'static str, Vec<Limit>> {
    static ALL: OnceLock<HashMap<&'static str, Vec<Limit>>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: HashMap<&'static str, Vec<Limit>> = HashMap::new();
        for (screen, at, most) in lines() {
            if let Ok(most) = most.parse() {
                all.entry(screen).or_default().push((at, most));
            }
        }
        all
    })
}

fn lines() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    include_str!("../../data/limits.tsv").lines().map(str::trim_end).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| {
        let mut cells = l.split('\t');
        Some((cells.next()?, cells.next()?, cells.next()?))
    })
}

thread_local!(static NOW: Cell<&'static [Limit]> = const { Cell::new(&[]) });

/// Runs `f`, which draws `screen`, with that screen's limits in place.
pub fn with<R>(screen: &str, f: impl FnOnce() -> R) -> R {
    let before = NOW.replace(all().get(screen).map_or(&[], Vec::as_slice));
    let r = f();
    NOW.set(before);
    r
}

/// The most the game allows at `p` on the screen being drawn. The first line that fits counts.
pub fn at(p: &str, root: &Value) -> Option<i64> {
    NOW.get().iter().find(|(at, _)| super::simple::picks::fits(at, p, root)).map(|l| l.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_names_a_screen_a_pointer_and_a_number() {
        let screens = crate::sample_check::all_screens();
        for l in include_str!("../../data/limits.tsv").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            let c: Vec<&str> = l.trim_end_matches('\r').split('\t').collect();
            assert_eq!(c.len(), 3, "{l:?}: screen, pointer and limit, with a tab between them");
            assert!(screens.contains(c[0]), "{l:?}: no screen is called {:?}", c[0]);
            assert!(c[1].starts_with('/') && !c[1].ends_with('/'), "{l:?}: the pointer");
            assert!(c[2].parse::<i64>().is_ok_and(|n| n > 0), "{l:?}: the limit");
        }
        let mut seen = std::collections::HashSet::new();
        for (screen, at, _) in lines() {
            assert!(seen.insert((screen, at)), "{screen} {at} is listed twice");
        }
    }

    #[test]
    fn limits_apply_to_their_own_screen_only() {
        let (&screen, limits) = all().iter().next().unwrap();
        let (at_, most) = limits[0];
        with(screen, || assert_eq!(at(at_, &Value::Null), Some(most)));
        assert_eq!(at(at_, &Value::Null), None);
    }
}
