//! MechCommander 2 campaign saves (`<name>.fit`): plain text in sections, each line a type, a name
//! and a value. `[General]` holds the C-Bills, and every pilot has a section.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::ops::Range;

const PILOT: &[u8] = b"\n[Pilot";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"FITini") && memmem::find(&d[..d.len().min(4000)], b"\nl CBills = ").is_some() && memmem::find(d, PILOT).is_some()
}

/// The section that starts at `from`, up to the next one.
pub(super) fn section(d: &[u8], from: usize) -> Range<usize> {
    let end = memmem::find(&d[from + 1..], b"\n[").map_or(d.len(), |i| from + 1 + i + 1);
    from..end
}

fn line(d: &[u8], part: &Range<usize>, start: &str) -> Option<Range<usize>> {
    between(&d[..part.end], part.start, &format!("\n{start} = "), b'\n')
}

/// "pmwpalerider" and "pmp_palerider" are the two sets of the same pilots.
fn call_sign(file: &str) -> String {
    let (name, other) = file.strip_prefix("pmp_").map_or((file.strip_prefix("pmw").unwrap_or(file), ""), |n| (n, " (second set)"));
    let mut c = name.chars();
    c.next().map_or_else(String::new, |f| format!("{}{}{other}", f.to_uppercase(), c.as_str()))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a MechCommander 2 save";
    let general = section(d, memmem::find(d, b"\n[General]").ok_or(bad)?);
    let mut t = TextValues::new(d);
    for (label, start) in [("Campaign", "st CampaignName"), ("Mission", "st MissionName")] {
        if let Some(at) = line(d, &general, start) {
            t.show(&["Company", label], String::from_utf8_lossy(&d[at]).trim_matches('"'));
        }
    }
    t.whole(&["Company", "C-Bills"], line(d, &general, "l CBills"), 0, i32::MAX.into());
    for at in memmem::find_iter(d, PILOT) {
        let part = section(d, at);
        let Some(file) = line(d, &part, "st FileName") else { continue };
        let who = call_sign(String::from_utf8_lossy(&d[file]).trim_matches('"'));
        let who = who.as_str();
        // Shown only: on loading, the game sets the rank from the average of gunnery and piloting.
        if let Some(at) = line(d, &part, "l Rank") {
            t.show(&["Pilots", who, "Rank"], String::from_utf8_lossy(&d[at]).trim().parse::<i64>().unwrap_or(0));
        }
        t.decimal(&["Pilots", who, "Gunnery"], line(d, &part, "f Gunnery"), 0.0, 100.0, 6);
        t.decimal(&["Pilots", who, "Piloting"], line(d, &part, "f Piloting"), 0.0, 100.0, 6);
        t.whole(&["Pilots", who, "Kills"], line(d, &part, "l Kills"), 0, i32::MAX.into());
    }
    Ok(t.finish("MechCommander 2 save"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pilots_and_money_can_be_changed() {
        let s = "FITini \r\n\r\n[General]\r\nl PilotCount = 2\r\nst CampaignName = \"Carver V\"\r\nl CBills = 500\r\n\r\n[Pilot0]\r\nst FileName = \"pmwbubba\"\r\nl Rank = 1\r\nf Gunnery = 61.000000\r\nf Piloting = 40.000000\r\nl Kills = 3\r\n\r\n[Pilot1]\r\nst FileName = \"pmp_bubba\"\r\nl Rank = 0\r\nFITend";
        assert!(looks(s.as_bytes()));
        let mut doc = parse(s.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), s.as_bytes());
        assert_eq!(doc.view.pointer("/Company/Campaign").unwrap(), "Carver V");
        assert!(doc.view.pointer("/Pilots/Bubba (second set)/Kills").is_none());
        doc.set("/Company/C-Bills", 750_000.into()).unwrap();
        doc.set("/Pilots/Bubba/Gunnery", crate::tree::num(98.5)).unwrap();
        // The rank is shown only, in both sets.
        assert_eq!(doc.view.pointer("/Pilots/Bubba (second set)/Rank").unwrap(), 0);
        assert!(!doc.editable.contains_key("/Pilots/Bubba/Rank"));
        assert!(!doc.editable.contains_key("/Pilots/Bubba (second set)/Rank"));
        let want = s.replace("CBills = 500", "CBills = 750000").replace("61.000000", "98.500000");
        assert_eq!(doc.to_bytes().unwrap(), want.as_bytes());
    }
}
