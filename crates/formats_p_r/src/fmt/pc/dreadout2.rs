//! DreadOut 2 `save_slot_NN.do`: a fixed head, a PNG picture of the moment, then the save itself:
//! two times, the chapter's name, the key items held (name and count), the ghosts met so far
//! (names), and the rest of the world state. No checksum.

use super::super::fields::{Builder, Checksum};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

const KIND: &str = "DreadOut 2 save";
const HEAD: [u8; 0x1C] = *b"\x01\0\0\0\xdb\x46\xe8\x16\x49\xd6\x86\x3b\x16\xbd\x99\xab\x13\x9c\x86\x5b\x6f\x64\0\0\x01\0\0\0";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Every ghost a save can list, in the order the game meets them. The last two belong to the
/// extra chapters; a save with all records collected lists all of them.
const GHOSTS: [&str; 13] = ["Pocong", "Karasukan", "DarkShade", "GoreSurgeon", "Kuntilanak", "Macan", "Tuyul", "DarkLinda", "ButoIjo", "Palasik", "PocongPacul", "Genderuwo", "Blorong"];

/// What the save holds up to the ghosts, and where the list of ghosts starts and ends.
struct Parts {
    chapter: String,
    items: Vec<(String, i32)>,
    ghosts: Vec<String>,
    list: std::ops::Range<usize>,
}

fn i32_at(d: &[u8], at: &mut usize) -> Option<i32> {
    let v = i32::from_le_bytes(d.get(*at..*at + 4)?.try_into().ok()?);
    *at += 4;
    Some(v)
}

/// An Unreal text: its length with the closing zero, then the letters (UTF-16 when negative).
fn text(d: &[u8], at: &mut usize) -> Option<String> {
    let n = i32_at(d, at)?;
    let (len, wide) = if n < 0 { (n.checked_neg()? as usize * 2, true) } else { (n as usize, false) };
    if len == 0 || len > 4096 {
        return None;
    }
    let raw = d.get(*at..*at + len)?;
    *at += len;
    if wide {
        let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let (last, body) = units.split_last()?;
        (*last == 0).then(|| String::from_utf16(body).ok())?
    } else {
        let (last, body) = raw.split_last()?;
        (*last == 0 && body.iter().all(|b| *b >= 0x20)).then(|| body.iter().map(|b| char::from(*b)).collect())
    }
}

fn fstring(s: &str) -> Vec<u8> {
    let mut out = (s.len() as i32 + 1).to_le_bytes().to_vec();
    out.extend(s.as_bytes());
    out.push(0);
    out
}

fn parts(d: &[u8]) -> Option<Parts> {
    if d.get(..HEAD.len())? != HEAD || d.get(0x20..0x28)? != PNG {
        return None;
    }
    let mut at = 0x1C;
    let png = i32_at(d, &mut at)?;
    at = at.checked_add(usize::try_from(png).ok()?)? + 16;
    let chapter = text(d, &mut at)?;
    at += 8;
    let n = i32_at(d, &mut at)?;
    if !(0..=200).contains(&n) {
        return None;
    }
    let mut items = vec![];
    for _ in 0..n {
        let name = text(d, &mut at)?;
        items.push((name, i32_at(d, &mut at)?));
    }
    let start = at;
    let n = i32_at(d, &mut at)?;
    if !(0..=200).contains(&n) {
        return None;
    }
    let ghosts = (0..n).map(|_| text(d, &mut at)).collect::<Option<Vec<_>>>()?;
    (at < d.len()).then_some(Parts { chapter, items, ghosts, list: start..at })
}

/// "DarkShade" as "Dark Shade".
fn spaced(id: &str) -> String {
    let mut out = String::new();
    for (i, c) in id.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 1 << 24 && parts(d).is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let p = parts(d).ok_or(ODD)?;
    let mut ghosts = p.ghosts.clone();
    for (tag, now) in changes {
        let id = tag.strip_prefix("ghost:").ok_or(ODD)?;
        let had = ghosts.iter().any(|g| g == id);
        match (now.as_str(), had) {
            ("true", false) => ghosts.push(id.to_string()),
            ("false", true) => ghosts.retain(|g| g != id),
            _ => {}
        }
    }
    // Ghosts are listed in the order the game meets them.
    let place = |g: &String| GHOSTS.iter().position(|x| x == g).unwrap_or(usize::MAX);
    if ghosts != p.ghosts {
        let mut known: Vec<&String> = ghosts.iter().collect();
        known.sort_by_key(|g| place(g));
        known.dedup();
        ghosts = known.into_iter().cloned().collect();
    }
    let mut list = (ghosts.len() as i32).to_le_bytes().to_vec();
    for g in &ghosts {
        list.extend(fstring(g));
    }
    d.splice(p.list, list);
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = parts(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Story", tx("Chapter")], p.chapter.as_str());
    for (name, n) in &p.items {
        b.info(&["Key items", &spaced(name)], *n);
    }
    // A save from before the extra chapters keeps its ghosts in the game's order; one whose
    // list holds a name not known here stays as it is.
    let known = p.ghosts.iter().all(|g| GHOSTS.contains(&g.as_str()));
    for id in GHOSTS {
        let now = p.ghosts.iter().any(|g| g == id);
        if known {
            b.choose_at(&["Ghosts", &spaced(id)], now, format!("ghost:{id}"));
        } else {
            b.info(&["Ghosts", &spaced(id)], now);
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn sample(ghosts: &[&str]) -> Vec<u8> {
        let mut d = HEAD.to_vec();
        let png = [PNG, b"picture"].concat();
        d.extend((png.len() as i32).to_le_bytes());
        d.extend(png);
        d.extend([7; 16]);
        d.extend(fstring("ACT 2"));
        d.extend([2, 0, 0x5A, 0xB4, 1, 0x30, 0x0E, 5]);
        d.extend(2i32.to_le_bytes());
        for item in ["CameraIrisphone", "SchoolLobbyKey"] {
            d.extend(fstring(item));
            d.extend(1i32.to_le_bytes());
        }
        d.extend((ghosts.len() as i32).to_le_bytes());
        for g in ghosts {
            d.extend(fstring(g));
        }
        d.extend(b"\x04\x03\0\0\0\0\0\0\0\x80 the rest of the world");
        d
    }

    #[test]
    fn ghosts_are_added_in_order() {
        let d = sample(&["Pocong", "Karasukan"]);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Story"]["Chapter"], "ACT 2");
        assert_eq!(doc.view["Key items"]["Camera Irisphone"], 1);
        assert_eq!(doc.view["Ghosts"]["Dark Shade"], false);
        doc.set("/Ghosts/Blorong", true.into()).unwrap();
        doc.set("/Ghosts/Dark Shade", true.into()).unwrap();
        doc.set("/Ghosts/Pocong", false.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parts(&out).unwrap().ghosts, ["Karasukan", "DarkShade", "Blorong"]);
        assert!(out.ends_with(b"the rest of the world"));
        let back = parse(&out).unwrap();
        assert_eq!(back.view["Ghosts"]["Blorong"], true);
        assert!(!looks(&d[..d.len() - 40]));
        let mut other = d.clone();
        other[5] ^= 1;
        assert!(!looks(&other));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save_slot_02.do", &sample(&["Pocong", "Karasukan", "DarkShade"]), 30);
    }
}
