//! The Alters, `<code>-ACT2-day-34-v-6.sav`: a head for the list of saves (its size first), the
//! head of the save, the size of what follows, and packed Unreal pieces. Unpacked it is a row of
//! objects, each with its class, its name and Unreal properties. A resource is a
//! `P9ResourceContainer` with two numbers after its properties, what is stored and what is set
//! aside for production. A kind of item is a `P9ItemStack` with a `Count`, and the item itself
//! comes right after it.
//!
//! The head holds two sizes that count to the end of the file: the one right before the packed
//! pieces, and one four bytes after where the first number of the file points, ahead of the
//! version of the save and a one. It also repeats the stored amounts for the list of saves, each
//! after the path of its picture (`T_Resource_icon_Metals`).

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_pieces;
use super::ue_tags::{tags, text};
use crate::tree::TreeDoc;
use memchr::memmem;

pub const KIND: &str = "The Alters save";

const CLASS: &[u8] = b"/Script/SaveSystem.ElbSaveMeta\0";
const PIECE: &[u8] = b"\xC1\x83\x2A\x9E\x22\x22\x22\x22";
const CONTAINER: &[u8] = b"\x27\0\0\0/Script/P9Playable.P9ResourceContainer\0";
const STACK: &[u8] = b"\x1F\0\0\0/Script/P9Playable.P9ItemStack\0";
const RESOURCE: &str = "BP_Resource_";
const ITEM: &str = "BP_Item_";
/// What each of the two numbers of a resource starts with: its size, and two marks.
const NUMBER: &[u8] = b"\x04\0\0\0\x09\0\x09\0";
/// What the name of a resource's picture starts with in the head.
const ICON: &[u8] = b"T_Resource_icon_";
/// The pictures of the list of saves, and the resource each one stands for.
const ICONS: [(&str, &str); 10] = [
    ("Metals", "Metals"),
    ("Rapidium", "Rapidium"),
    ("Minerals", "Minerals"),
    ("Mush", "Mush"),
    ("ALX", "ALX"),
    ("Feast", "Feast"),
    ("Contaminated", "EnrichedMetals"),
    ("Polimer_icon", "Polymers"),
    ("FoodIcon", "CookedMeal"),
    ("Vegetables", "RawFood"),
];
/// The last days unpack to 9 MB.
const MOST: usize = 1 << 28;

pub fn looks(d: &[u8]) -> bool {
    memmem::find(&d[..d.len().min(200)], CLASS).is_some()
}

/// Where the packed pieces start; the size of all of them is right before.
fn start(d: &[u8]) -> Option<usize> {
    let head = u32_at(d, 0)? as usize;
    let at = memmem::find(d.get(head..)?, PIECE)? + head;
    (u32_at(d, at.checked_sub(4)?)? as usize == d.len() - at).then_some(at)
}

/// Where the other size that counts to the end of the file is.
fn second_size(d: &[u8], at: usize) -> Option<usize> {
    let size = (u32_at(d, 0)? as usize).checked_add(4)?;
    let version = u32_at(d, size.checked_add(4)?)?;
    (size + 12 <= at && (1..=64).contains(&version) && u32_at(d, size + 8) == Some(1)).then_some(size)
}

/// Writes the new amounts into the list-of-saves figures that agreed with the old ones.
fn list_figures(head: &mut [u8], before: &[u8], after: &[u8]) {
    let new = containers(after);
    for (name, at) in containers(before) {
        let Some(&(_, to)) = new.iter().find(|c| c.0 == name) else { continue };
        let (Some(old), Some(now)) = (before.get(at..at + 4), after.get(to..to + 4)) else { continue };
        let Some(&(icon, _)) = ICONS.iter().find(|i| i.1 == name) else { continue };
        if old == now {
            continue;
        }
        let path = [ICON, icon.as_bytes(), b"."].concat();
        let spots: Vec<usize> = memmem::find_iter(head, &path).collect();
        for p in spots {
            let Some(end) = head[p..].iter().position(|&c| c == 0) else { continue };
            let value = p + end + 1 + NUMBER.len();
            if head.get(p + end + 1..value) == Some(NUMBER) && head.get(value..value + 4) == Some(old) {
                head[value..value + 4].copy_from_slice(now);
            }
        }
    }
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let again = || {
        let at = start(outer)?;
        let second = second_size(outer, at)?;
        let z = ue_pieces::pack(inner).ok()?;
        let mut out = [&outer[..at], &z].concat();
        list_figures(&mut out[..at], &ue_pieces::unpack(&outer[at..], MOST)?, inner);
        for size in [at - 4, second] {
            let to_end = u32::try_from(out.len() - size - 4).ok()?;
            out[size..size + 4].copy_from_slice(&to_end.to_le_bytes());
        }
        Some(out)
    };
    again().unwrap_or_default()
}

/// Each resource's class and where its stored amount is.
fn containers(d: &[u8]) -> Vec<(&str, usize)> {
    let mut out = vec![];
    for p in memmem::find_iter(d, CONTAINER) {
        let Some(name) = text_before(d, p).and_then(|t| class(t, RESOURCE)) else { continue };
        // The name of the object, a number, the size of the rest, no properties, a number.
        let Some((_, rest)) = text(d, p + CONTAINER.len()) else { continue };
        // The newer engine writes one more byte, a zero, ahead of the properties.
        let skip = if matches!(text(d, rest + 8), Some(("None", _))) { 8 } else { 9 };
        let Some(("None", end)) = text(d, rest + skip) else { continue };
        let [stored, held] = [end + 4, end + 16];
        // Energy is counted by the base itself.
        if name == "EnergyDumy" || [stored, held].iter().any(|n| d.get(*n..n + 8) != Some(NUMBER)) {
            continue;
        }
        out.push((name, stored + 8));
    }
    out
}

/// The class at the end of an asset's path: `/Game/A/BP_Item_Hook.BP_Item_Hook_C` is "Hook" for
/// `BP_Item_`.
fn class<'a>(path: &'a str, start: &str) -> Option<&'a str> {
    path.rsplit('.').next()?.strip_prefix(start)?.strip_suffix("_C")
}

/// "RadiationFilter" is "Radiation filter".
fn words(id: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in id.chars() {
        if c == '_' {
            out.push(' ');
        } else if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
        before = c;
    }
    out
}

/// The text that ends right before `at`: its size stands in front of it.
fn text_before(d: &[u8], at: usize) -> Option<&str> {
    let from = memmem::rfind(&d[at.checked_sub(400)?..at], b"/Game/")? + at - 400;
    text(d, from.checked_sub(4)?).map(|(t, _)| t)
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The resources were not found in this save";
    let at = start(file).ok_or(bad)?;
    second_size(file, at).ok_or(bad)?;
    let d = ue_pieces::unpack(&file[at..], MOST).ok_or(bad)?;
    if u32_at(&d, 0).map(|n| n as usize) != d.len().checked_sub(4) {
        return Err(bad.into());
    }
    let mut b = Builder::new(&d);
    for (name, at) in containers(&d) {
        b.field(&["Resources", &words(name)], at, Kind::I32);
    }
    for p in memmem::find_iter(&d, STACK) {
        let Some((_, rest)) = text(&d, p + STACK.len()) else { continue };
        let all: Vec<_> = tags(&d, rest + 8).collect();
        let Some(count) = all.iter().find(|t| t.name == "Count").and_then(|t| t.whole()) else { continue };
        // Past the end of the properties, the size of the next object and two marks.
        let Some((_, end)) = all.last().and_then(|t| text(&d, t.end)) else { continue };
        let next = memmem::find(&d[end..d.len().min(end + 40)], b"/Game/").and_then(|n| text(&d, end + n - 4));
        let Some(name) = next.and_then(|(t, _)| class(t, ITEM)) else { continue };
        // Personal things of the crew and the video tapes belong to the story.
        if !name.starts_with("Collectible") {
            b.field(&["Items", &words(name)], count, Kind::I32);
        }
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn name(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    fn sample() -> Vec<u8> {
        made(&[])
    }

    /// `more`: what comes ahead of a container's properties besides the size.
    fn made(more: &[u8]) -> Vec<u8> {
        let number = |v: i32| [NUMBER, &v.to_le_bytes()].concat();
        let container = |id: &str, v: i32| {
            let path = name(&format!("/Game/Resources/{RESOURCE}{id}.{RESOURCE}{id}_C"));
            [path, vec![0; 4], CONTAINER.to_vec(), name("P9ResourceContainer_1"), vec![0; 4], 37u32.to_le_bytes().to_vec(), more.to_vec(), name("None"), vec![0; 4], number(v), number(2)].concat()
        };
        let stack = |id: &str, v: i32| {
            let count = [name("Count"), name("IntProperty"), 4u64.to_le_bytes().to_vec(), vec![0], v.to_le_bytes().to_vec()].concat();
            let item = name(&format!("/Game/Items/{ITEM}{id}.{ITEM}{id}_C"));
            [STACK.to_vec(), name("P9ItemStack_1"), vec![0; 8], count, name("None"), vec![0; 16], item].concat()
        };
        let body = [vec![0; 500], container("EnrichedMetals", 113), container("EnergyDumy", 0), stack("RadiationFilter", 3), stack("Collectible_Guard_01", 1)].concat();
        let inner = [(body.len() as u32).to_le_bytes().to_vec(), body].concat();
        let head = [&[0; 40][..], CLASS, &[0; 20]].concat();
        let z = ue_pieces::pack(&inner).unwrap();
        // Where the first number points: four bytes, the size to the end, the version, a one.
        let figure = [name("/Game/T_Resource_icon_Contaminated.T_Resource_icon_Contaminated"), NUMBER.to_vec(), 113u32.to_le_bytes().to_vec()].concat();
        let rest = [vec![0; 4], vec![0; 4], 2u32.to_le_bytes().to_vec(), 1u32.to_le_bytes().to_vec(), figure].concat();
        let mut d = [&(head.len() as u32 + 4).to_le_bytes()[..], &head, &rest, &(z.len() as u32).to_le_bytes(), &z].concat();
        let size = head.len() + 8;
        let to_end = (d.len() - size - 4) as u32;
        d[size..size + 4].copy_from_slice(&to_end.to_le_bytes());
        d
    }

    #[test]
    fn both_sizes_and_the_list_of_saves_follow() {
        let mut t = parse(&sample()).unwrap();
        t.set("/Resources/Enriched metals", json!(70_000)).unwrap();
        let out = t.to_bytes().unwrap();
        let at = start(&out).unwrap();
        let size = second_size(&out, at).unwrap();
        assert_eq!(u32_at(&out, size), Some((out.len() - size - 4) as u32));
        let figure = memmem::find(&out, ICON).unwrap();
        let end = figure + out[figure..].iter().position(|&c| c == 0).unwrap() + 1 + NUMBER.len();
        assert_eq!(u32_at(&out, end), Some(70_000));
    }

    #[test]
    fn resources_and_items_are_edited() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Resources": {"Enriched metals": 113}, "Items": {"Radiation filter": 3}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Resources/Enriched metals", json!(400)).unwrap();
        t.set("/Items/Radiation filter", json!(12)).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(*back.view, json!({"Resources": {"Enriched metals": 400}, "Items": {"Radiation filter": 12}}));
    }

    #[test]
    fn saves_of_the_newer_engine_are_read() {
        assert_eq!(parse(&made(&[0])).unwrap().view["Resources"]["Enriched metals"], 113);
    }

    #[test]
    fn a_cut_save_is_refused() {
        let d = sample();
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_err());
        }
    }
}
