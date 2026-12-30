//! Serpent's Gaze saves (`profile_<n>.sav`): a header, then how often each thing was found, as a
//! count of tags with a number each, and at the end the run in progress. Layout and the names of
//! the tags follow Serpent's Eyes (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::size_at;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Serpent's Gaze save";
const FORMAT: &[u8] = b"/Script/NinjaGarden.NG_SaveFormat";
/// Beginnings of the tags and the group each is shown in. Quest steps and shortcuts stay out.
const GROUPS: [(&str, &str); 10] = [
    ("Class.", "Aspects"),
    ("Weapon.", "Weapons"),
    ("Item.", "Seeds"),
    ("Blessing.", "Blessings"),
    ("Mushroom.", "Callings"),
    ("Utility.", "Relics"),
    ("Curse.", "Curses"),
    ("Prayer.", "Prayers"),
    ("KillsFor.", "Boss kills while blessed"),
    ("Kill.", "Bosses defeated"),
];
const GODS: [(&str, &str); 5] = [("Dream", "The Dream Thing"), ("Heretic", "The Heretic"), ("Matriarch", "The Weeping Matriarch"), ("Reflection", "The Reflection"), ("Tree", "Magnolia")];

fn name(tag: &str) -> Option<&'static str> {
    crate::packed_text!("fmt/data/serpents_gaze.txt").lines().filter_map(|l| l.split_once('|')).find(|(t, _)| *t == tag).map(|(_, n)| n)
}

/// A text of Unreal Engine: its length with the closing zero, then the bytes.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let n = size_at(d, at)?;
    let end = (at + 4).checked_add(n).filter(|_| (1..=4096).contains(&n))?;
    let t = d.get(at + 4..end)?.strip_suffix(b"\0")?;
    Some((std::str::from_utf8(t).ok()?, end))
}

/// The tags with the place of each number.
fn records(d: &[u8]) -> Option<Vec<(&str, usize)>> {
    let (_, build) = text(d, 18)?;
    let (format, mut at) = text(d, build + 1)?;
    if !format.as_bytes().starts_with(FORMAT) {
        return None;
    }
    let count = size_at(d, at)?;
    at += 4;
    let mut out = vec![];
    for _ in 0..count {
        let (tag, value) = text(d, at)?;
        at = value + 4;
        d.get(value..at)?;
        out.push((tag, value));
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    records(d).is_some_and(|r| !r.is_empty())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let records = records(d).ok_or("not a Serpent's Gaze save")?;
    let mut b = Builder::new(d);
    let mut seen = vec![];
    // The highest in public saves.
    for (label, tag) in [("Started", "Progression.Meta.Run.Started"), ("Won", "Progression.Meta.Run.Victory")] {
        if let Some((_, at)) = records.iter().find(|(t, _)| *t == tag) {
            b.ranged(&["Runs", label], *at, Kind::I32, 0, 44);
        }
    }
    for (tag, at) in records {
        let Some(tag) = tag.strip_prefix("Progression.") else { continue };
        let Some((start, group)) = GROUPS.iter().find(|(s, _)| tag.starts_with(s)) else { continue };
        let short = &tag[start.len()..];
        let shown = name(tag).or_else(|| GODS.iter().find(|(g, _)| *g == short && matches!(*start, "Prayer." | "KillsFor.")).map(|g| g.1)).unwrap_or(short);
        let key = unique(&mut seen, &format!("{group}/{shown}"));
        b.ranged(&[group, &key[group.len() + 1..]], at, Kind::I32, 0, 53);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let put = |d: &mut Vec<u8>, t: &str| {
            d.extend((t.len() as u32 + 1).to_le_bytes());
            d.extend(t.as_bytes());
            d.push(0);
        };
        let mut d = vec![10, 2, 0, 0, 0xF5, 3, 0, 0, 5, 0, 6, 0, 1, 0, 0, 0, 0, 0];
        put(&mut d, "++Game+live");
        d.push(0);
        put(&mut d, "/Script/NinjaGarden.NG_SaveFormat_4");
        let tags = [("Class.Newborn", 4u32), ("Weapon.Daggers", 1), ("Blessing.AttackSpeed", 3), ("Prayer.Dream", 19), ("Kill.Vali", 15), ("Item.NewOne", 1), ("Quest.Druid.Part.0", 1), ("Meta.Run.Started", 44)];
        d.extend((tags.len() as u32).to_le_bytes());
        for (t, n) in tags {
            put(&mut d, &format!("Progression.{t}"));
            d.extend(n.to_le_bytes());
        }
        d.extend([0; 40]);
        d
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Aspects"]["Aspect of the Feeble"], &doc.view["Prayers"]["The Dream Thing"], &doc.view["Runs"]["Started"]), (&json!(4), &json!(19), &json!(44)));
        assert_eq!((&doc.view["Seeds"]["NewOne"], &doc.view["Bosses defeated"]["Vali"]), (&json!(1), &json!(15)));
        assert!(doc.view.get("Quest").is_none());
        doc.set("/Blessings/Reflective Grace", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out.len(), parse(&out).unwrap().view), (d.len(), doc.view.clone()));
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in 0..d.len() {
            let _ = parse(&d[..at]);
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
