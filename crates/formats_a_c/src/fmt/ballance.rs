//! Ballance's `Database.tdb`: tables of the Virtools engine (a name, the size of what follows, the
//! number of columns and rows, the columns with their type, then the values column by column),
//! with every byte turned and mixed with a fixed number.

use super::bytes::{le32_or_0, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ballance progress";

const MIX: u8 = 0x50;
const TEXT: u32 = 3;

fn plain(b: &u8) -> u8 {
    (b.rotate_left(3) ^ MIX).wrapping_add(1)
}

fn mixed(b: &u8) -> u8 {
    (b.wrapping_sub(1) ^ MIX).rotate_right(3)
}

fn text(d: &[u8], at: &mut usize) -> Option<String> {
    let n = d.get(*at..)?.iter().take(200).position(|b| *b == 0)?;
    let t = String::from_utf8_lossy(&d[*at..*at + n]).into_owned();
    *at += n + 1;
    Some(t)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    // "DB_Highscore_Lv01" as it is in the file.
    if !(200..=1 << 20).contains(&d.len()) || d.iter().take(13).map(plain).ne(*b"DB_Highscore_") {
        return None;
    }
    let u: Vec<u8> = d.iter().map(plain).collect();
    let mut b = Builder::new(&u);
    let mut at = 0;
    while at < u.len() {
        let name = text(&u, &mut at)?;
        let size = size_at(&u, at)?;
        let columns = size_at(&u, at + 4).filter(|n| (1..=64).contains(n))?;
        let rows = size_at(&u, at + 8).filter(|n| *n <= 1000)?;
        let end = at.checked_add(4)?.checked_add(size)?;
        at += 16;
        let mut kinds = vec![];
        for _ in 0..columns {
            text(&u, &mut at)?;
            kinds.push(le32_or_0(&u, at));
            at += 4;
        }
        if end > u.len() || at > end {
            return None;
        }
        if name == "DB_Levelfreischaltung" && kinds == [1] && at + rows * 4 == end {
            for i in 0..rows {
                if le32_or_0(&u, at + i * 4) > 1 {
                    return None;
                }
                b.field(&["Open levels", &format!("Level {}", i + 1)], at + i * 4, Kind::B32)?;
            }
        } else if let Some(level) = name.strip_prefix("DB_Highscore_Lv").and_then(|n| n.parse::<u32>().ok()) {
            if kinds != [TEXT, 1] || rows == 0 {
                return None;
            }
            let who = text(&u, &mut at)?;
            for _ in 1..rows {
                text(&u, &mut at)?;
            }
            let row = format!("Level {level}");
            b.info(&["Best scores", &row, "Player"], who);
            b.info(&["Best scores", &row, "Points"], le32_or_0(&u, at));
        }
        at = end;
    }
    if b.is_empty() {
        return None;
    }
    b.inside(d, |_, now| now.iter().map(mixed).collect());
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn table(name: &str, columns: &[(&str, u32)], rows: u32, data: &[u8]) -> Vec<u8> {
        let mut rest = [(columns.len() as u32).to_le_bytes(), rows.to_le_bytes(), [0xFF; 4]].concat();
        for (c, k) in columns {
            rest.extend(c.as_bytes());
            rest.push(0);
            rest.extend(k.to_le_bytes());
        }
        rest.extend(data);
        let mut d = name.as_bytes().to_vec();
        d.push(0);
        d.extend((rest.len() as u32).to_le_bytes());
        d.extend(rest);
        d
    }

    fn save() -> Vec<u8> {
        let mut scores = b"First\0Second\0".to_vec();
        scores.extend([0xA0, 0x0F, 0, 0, 1, 0, 0, 0]);
        let mut u = table("DB_Highscore_Lv01", &[("Playername", 3), ("Points", 1)], 2, &scores);
        u.extend(table("DB_Levelfreischaltung", &[("Freigeschaltet?", 1)], 12, &[&[1, 0, 0, 0][..], &[0; 44]].concat()));
        u.extend(table("DB_Options", &[("Volume", 2)], 1, &1f32.to_le_bytes()));
        u.iter().map(mixed).collect()
    }

    #[test]
    fn opens_levels() {
        assert!((0..=255).all(|b| plain(&mixed(&b)) == b));
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Best scores"]["Level 1"], json!({"Player": "First", "Points": 4000}));
        assert_eq!((&doc.view["Open levels"]["Level 1"], &doc.view["Open levels"]["Level 2"]), (&json!(true), &json!(false)));
        doc.set("/Open levels/Level 2", json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(parse(&out).unwrap().view["Open levels"]["Level 2"], json!(true));
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&save()[..210]).is_none());
        assert!(parse(&save()[1..]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
