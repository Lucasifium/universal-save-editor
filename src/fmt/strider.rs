//! Strider (2014) `SaveData`: XML about the whole game in the first 0x7800 bytes and XML about
//! the last checkpoint in the rest, each behind a CRC-32 of its part. The checksums follow
//! strider-checksum-fixer in bucanero/save-decrypters (GPL-3.0; see THIRD_PARTY_NOTICES.md).

use std::ops::Range;

use super::bytes::u32_at;
use super::text_values::{quoted, TextValues};
use crate::tree::TreeDoc;

pub const KIND: &str = "Strider save";
const PARTS: [Range<usize>; 2] = [4..0x7800, 0x7804..0x10_0000];

pub fn looks(d: &[u8]) -> bool {
    let xml = |i: usize, tag: &str| d[PARTS[i].start..].starts_with(tag.as_bytes());
    d.len() == PARTS[1].end && xml(0, "<GlobalData ") && xml(1, "<CheckpointData") && PARTS.iter().all(|p| u32_at(d, p.start - 4) == Some(super::crc32(&d[p.clone()])))
}

/// Both texts without the zeros behind them, and one zero between them.
fn texts(d: &[u8]) -> Vec<u8> {
    let text = |p: &Range<usize>| {
        let t = &d[p.clone()];
        &t[..memchr::memchr(0, t).unwrap_or(t.len())]
    };
    [text(&PARTS[0]), &[0], text(&PARTS[1])].concat()
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for (p, text) in PARTS.iter().zip(inner.split(|b| *b == 0)) {
        if text.len() >= p.len() {
            return vec![];
        }
        out[p.clone()].fill(0);
        out[p.start..p.start + text.len()].copy_from_slice(text);
        let sum = super::crc32(&out[p.clone()]).to_le_bytes();
        out[p.start - 4..p.start].copy_from_slice(&sum);
    }
    out
}

/// What Hiryu can learn, as the save names it after `Move_`, and in words.
const MOVES: [(&str, &str); 29] = [
    ("SlideAssault", "Slide attack"),
    ("DoubleJump", "Double jump"),
    ("DownStrike", "Down strike"),
    ("HeavyAttack", "Heavy attack"),
    ("ChargeAttack", "Charge attack"),
    ("Reflect_Cypher", "Reflect Cypher"),
    ("Explosive_Cypher", "Explosive Cypher"),
    ("UltraCold_Cypher", "Ultra-cold Cypher"),
    ("Magnetic_Cypher", "Magnetic Cypher"),
    ("Kunai", "Kunai"),
    ("Kunai_Lvl1", "Kunai level 1"),
    ("Kunai_Lvl2", "Kunai level 2"),
    ("Kunai_Lvl3", "Kunai level 3"),
    ("Kunai_Lvl4", "Kunai level 4"),
    ("Kunai_Range_Lvl1", "Kunai range 1"),
    ("Kunai_Range_Lvl2", "Kunai range 2"),
    ("Kunai_Range_Lvl3", "Kunai range 3"),
    ("Reflect_Kunai", "Reflect Kunai"),
    ("Explosive_Kunai", "Explosive Kunai"),
    ("UltraCold_Kunai", "Ultra-cold Kunai"),
    ("Magnetic_Kunai", "Magnetic Kunai"),
    ("Bot", "Option A (robot)"),
    ("Panther", "Option B (panther)"),
    ("Eagle", "Option C (eagle)"),
    ("PlazmaCatapult", "Plasma Catapult"),
    ("Reflect_PlazmaCatapult", "Reflect Plasma Catapult"),
    ("Explosive_PlazmaCatapult", "Explosive Plasma Catapult"),
    ("UltraCold_PlazmaCatapult", "Ultra-cold Plasma Catapult"),
    ("Magnetic_PlazmaCatapult", "Magnetic Plasma Catapult"),
];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Strider save").into());
    }
    let raw = texts(d);
    let mut t = TextValues::new(&raw);
    t.inside(d, put);
    let split = memchr::memchr(0, &raw).unwrap_or(raw.len());
    let tag = |from: usize| from..from + memchr::memchr(b'>', &raw[from..]).unwrap_or(0);
    if let Some(at) = memchr::memmem::find(&raw[split..], b"typename=\"IPlayer\"") {
        t.whole(&["Hiryu", "Health"], quoted(&raw, &tag(split + at), "Health"), 1, 600);
    }
    let head = tag(0);
    t.whole(&["Hiryu", "Difficulty"], quoted(&raw, &head, "GameDifficulty"), 0, 2);
    if let Some(done) = quoted(&raw, &head, "gameCompletionPercent").and_then(|at| std::str::from_utf8(&raw[at]).ok()?.parse::<f64>().ok()) {
        t.show(&["Hiryu", "Completion"], crate::tree::num(done.round()));
    }
    if let Some(end) = memchr::memmem::find(&raw[split..], b"</playerUnlockables>") {
        for (id, name) in MOVES {
            t.piece(&["Moves", name], &format!("<moveUnlockables unlockName=\"Move_{id}\"/>"), split + end);
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let a = "<GlobalData Level=\"A08\" gameCompletionPercent=\"86.345383\" GameDifficulty=\"2\" Gamma=\"0.55\">\n\t<GameStatSaveData>\n\t\t<Var name=\"TestStat\" value=\"0\"/>\n\t\t<Var name=\"Stat_NumEliteTroopersKilled\" value=\"9\"/>\n\t</GameStatSaveData>\n</GlobalData>\n";
        let b = "<CheckpointData>\n\t<id7 typename=\"IDoor\" Health=\"5\"/>\n\t<id1 facingRight=\"TRUE\" typename=\"IPlayer\" IsDead=\"FALSE\" Health=\"400\" CurrentCostume=\"6\">\n\t<playerUnlockables>\n<moveUnlockables unlockName=\"Move_Kunai\"/>\n</playerUnlockables>\n\t</id1>\n</CheckpointData>\n";
        put(&vec![0; PARTS[1].end], &[a.as_bytes(), &[0], b.as_bytes()].concat())
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Hiryu"], serde_json::json!({"Health": 400, "Difficulty": 2, "Completion": 86.0}));
        assert_eq!((&doc.view["Moves"]["Kunai"], &doc.view["Moves"]["Kunai level 1"]), (&true.into(), &false.into()));
        doc.set("/Hiryu/Health", 90.into()).unwrap();
        for (name, on) in [("Kunai", false), ("Double jump", true), ("Plasma Catapult", true)] {
            doc.set(&format!("/Moves/{name}"), on.into()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in (0..0x8000).step_by(9) {
            let _ = parse(&d[..at]);
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 5);
    }
}
