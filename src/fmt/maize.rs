//! Maize (`Autosave.sav`, `Chapter5.sav`): an Unreal save whose items and puzzles are kept in
//! lists side by side, one with the names and one with what became of them. Here each name is
//! put next to its own value.

use super::bytes::size_at;
use super::fields::{unique, Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Maize save";
const LAST_CHAPTER: i64 = 9;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memchr::memmem::find(&d[..d.len().min(0x200)], b"MaizeSaveGame\0").is_some()
}

/// Where the value of a property begins, past its name, type and size.
fn value(d: &[u8], name: &str, kind: &str) -> Option<usize> {
    let head = |text: &str| [&(text.len() as u32 + 1).to_le_bytes()[..], text.as_bytes(), &[0]].concat();
    let head = [head(name), head(kind)].concat();
    Some(memchr::memmem::find(d, &head)? + head.len() + 8)
}

/// Where the entries of a list begin, and how many there are.
fn list(d: &[u8], name: &str, of: &str) -> Option<(usize, usize)> {
    let at = value(d, name, "ArrayProperty")? + 4 + of.len() + 1;
    Some((at + 4, size_at(d, at)?))
}

/// "BP_RustyNail_InventoryItem" as "Rusty Nail".
fn plain(id: &str) -> String {
    let id = id.strip_prefix("BP_").unwrap_or(id);
    let id = id.split("_Inventory").next().unwrap_or(id);
    let mut out = String::new();
    for c in id.chars() {
        if c.is_ascii_uppercase() && out.ends_with(|p: char| p.is_ascii_lowercase()) {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Maize save").into());
    }
    let mut b = Builder::new(d);
    let chapter = value(d, "m_iCurrentChapter", "UInt32Property").ok_or(problem!(Missing, "the save has no chapter"))?;
    b.ranged(&["Game", "Chapter"], chapter, Kind::U32, 1, LAST_CHAPTER).ok_or(problem!(CutOff, "the save ends before the chapter"))?;
    if let (Some((mut at, count)), Some((used, flags))) = (list(d, "m_lInventoryItemNames", "StrProperty"), list(d, "m_lInventoryItemsUsed", "BoolProperty")) {
        let both = Choices::new(&[("Yes".to_string(), 0), ("No".to_string(), 1)]);
        let mut seen = vec![];
        for i in 0..count.min(flags) {
            let len = size_at(d, at).filter(|n| *n < 200).ok_or(problem!(Missing, "an item has no name"))?;
            let name = d.get(at + 4..(at + 4 + len).saturating_sub(1)).ok_or(problem!(Missing, "an item has no name"))?;
            let name = unique(&mut seen, &plain(&String::from_utf8_lossy(name)));
            b.pick_from(&["Items", &name, "Carried"], used + i, Kind::U8, &both);
            at += 4 + len;
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let text = |s: &str| [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat();
        let mut d = b"GVAS\x02\0\0\0".to_vec();
        d.extend(text("MaizeSaveGame"));
        d.extend([text("m_iCurrentChapter"), text("UInt32Property"), vec![4, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0]].concat());
        let names = [text("BP_CD"), text("RustyNail_InventoryItem")].concat();
        let size = |n: usize| (n as u64).to_le_bytes().to_vec();
        d.extend([text("m_lInventoryItemNames"), text("ArrayProperty"), size(names.len() + 4), text("StrProperty"), vec![2, 0, 0, 0], names].concat());
        d.extend([text("m_lInventoryItemsUsed"), text("ArrayProperty"), size(6), text("BoolProperty"), vec![2, 0, 0, 0, 1, 0]].concat());
        d.extend(text("None"));
        d.extend([0; 4]);
        d
    }

    #[test]
    fn used_items_come_back() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Chapter"], 5);
        assert_eq!(doc.view["Items"]["CD"]["Carried"], "No");
        assert_eq!(doc.view["Items"]["Rusty Nail"]["Carried"], "Yes");
        doc.set("/Items/CD/Carried", "Yes".into()).unwrap();
        doc.set("/Game/Chapter", 2.into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&out.view["Items"]["CD"]["Carried"], &out.view["Game"]["Chapter"]), (&"Yes".into(), &2.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Chapter5.sav", &sample(), 30);
    }
}
