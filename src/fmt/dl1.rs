//! Dying Light (2015), after the gzip layer. The skill trees are stored by name (u16
//! length + name) followed by their level, twice in the save summaries (32-bit) and once
//! in the player's data (16-bit, after a 16-bit marker). All copies are written together.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const TREES: [(&str, &str); 6] = [
    ("Runner", "Agility"),
    ("Fighter", "Power"),
    ("Status", "Survivor"),
    ("Reputation", "Reputation"),
    ("Legend", "Legend"),
    ("Driver", "Driver"),
];

fn find_all(d: &[u8], pat: &[u8]) -> Vec<usize> {
    d.windows(pat.len()).enumerate().filter(|(_, w)| *w == pat).map(|(i, _)| i + pat.len()).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 1024 && d.starts_with(&[0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0]) && crate::fmt::find_bytes(&d[..1024], b"\x06\x00Runner").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Dying Light save".into());
    }
    let mut b = Builder::new(d);
    let mut any = false;
    for (key, label) in TREES {
        let mut pat = (key.len() as u16).to_le_bytes().to_vec();
        pat.extend(key.as_bytes());
        let hits = find_all(d, &pat);
        // Player data: a 16-bit marker (1), the level, then zeros. Summaries: a 32-bit level
        // straight after the name, then the length of the next name (never 0).
        let zeros = |at: usize| d.get(at..at + 2) == Some(&[0, 0]);
        let (player, summary): (Vec<usize>, Vec<usize>) = hits.into_iter().partition(|&e| zeros(e + 4));
        let summary = summary.into_iter().filter(|&e| zeros(e + 2) && d.len() >= e + 6);
        let player = player.into_iter().filter(|&e| d[e..e + 2] == [1, 0]).map(|e| e + 2);
        // The summaries' 32-bit copies have zero top halves, so one 16-bit value covers all.
        let all: Vec<usize> = summary.chain(player).collect();
        let Some(&first) = all.first() else { continue };
        let most = match label {
            "Legend" => 250,
            "Reputation" => 99,
            _ => 25,
        };
        b.ranged(&["Skill trees", label], first, Kind::U16, 0, most);
        for &at in &all[1..] {
            b.mirror(&["Skill trees", label], at);
        }
        any = true;
    }
    if !any {
        return Err("no skill trees found".into());
    }
    Ok(b.finish("Dying Light save (2015)", Checksum::None).with_note(
        crate::i18n::tx("Skill tree levels (every copy the save keeps is changed together). The game may recalculate a level \
         from the points earned in that tree."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A summary (32-bit level) and the player's data (marker, then a 16-bit level).
    fn save(level: u8) -> Vec<u8> {
        let mut d = vec![0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0];
        let mut names = vec!["None"];
        names.extend(TREES.iter().map(|t| t.0));
        for n in names {
            d.extend([n.len() as u8, 0]);
            d.extend(n.as_bytes());
            d.extend([level, 0, 0, 0]);
        }
        d.extend([5, 0, 0, 0]);
        for (n, _) in TREES {
            d.extend([n.len() as u8, 0]);
            d.extend(n.as_bytes());
            d.extend([1, 0, level, 0, 0, 0, 0xFF, 0xFF]);
        }
        d.resize(1200, 0xFF);
        d
    }

    /// Level 1 looks like the marker and level 0 leaves nothing but zeros after it.
    #[test]
    fn low_levels_are_not_mistaken_for_the_marker() {
        for from in [0, 1, 2, 24] {
            for to in [0, 1, 2, 24] {
                let mut doc = parse(&save(from)).unwrap();
                for (_, label) in TREES {
                    doc.set(&format!("/Skill trees/{label}"), to.into()).unwrap();
                }
                let mut want = save(to);
                want[14..18].copy_from_slice(&[from, 0, 0, 0]);
                assert_eq!(doc.to_bytes().unwrap(), want, "{from} to {to}");
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(2), 30);
    }
}
