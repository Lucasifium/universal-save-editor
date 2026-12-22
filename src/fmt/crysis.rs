//! Crysis and Crysis Warhead saves (`.CRYSISJMSF`, `.CRYSISPSF`): a Games Explorer header with the
//! picture, then the parts `META` and `DATC`. The second one is the state of the level as XML,
//! packed with zlib behind its unpacked size. Attributes that are zero are left out of the XML.

use crate::i18n::tx;
use super::text_values::{quoted, TextValues};
use crate::tree::TreeDoc;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Crysis save";

const HEADER: usize = 40;
/// The header with its texts, of which the size stands at 8.
const PICTURE_SIZE: usize = 20;
/// A long level comes to 13 MB of XML.
const MOST: u32 = 128 << 20;
const SUIT_ENERGY: f64 = 200.0;

const AMMO: [(&str, &str); 26] = [
    ("bullet", tx("SCAR ammo")),
    ("fybullet", tx("FY71 ammo")),
    ("incendiarybullet", tx("Incendiary ammo")),
    ("smgbullet", "SMG ammo"),
    ("ay69bullet", tx("AY69 ammo")),
    ("lightbullet", "Pistol ammo"),
    ("shotgunshell", tx("Shotgun shells")),
    ("sniperbullet", tx("Precision rifle ammo")),
    ("gaussbullet", tx("Gauss rifle ammo")),
    ("hurricanebullet", tx("Minigun ammo")),
    ("rubberbullet", tx("Rubber bullets")),
    ("tacbullet", tx("Tactical ammo")),
    ("tagbullet", tx("Tagging rounds")),
    ("rocket", "Rockets"),
    ("scargrenade", tx("Launcher grenades")),
    ("explosivegrenade", tx("Frag grenades")),
    ("flashbang", tx("Flashbangs")),
    ("smokegrenade", tx("Smoke grenades")),
    ("empgrenade", tx("EMP grenades")),
    ("claymoreexplosive", tx("Claymores")),
    ("avexplosive", tx("Anti-vehicle mines")),
    ("c4explosive", tx("C4 charges")),
    ("tacgunprojectile", tx("TAC launcher rounds")),
    ("tacgunprojectile_xp", tx("TAC launcher rounds")),
    ("fgl40fraggrenade", tx("FGL40 frag grenades")),
    ("fgl40empgrenade", tx("FGL40 EMP grenades")),
];

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The packed level: its size field, the unpacked size and the zlib data.
fn packed(d: &[u8]) -> Option<Range<usize>> {
    if !looks(d) {
        return None;
    }
    let mut at = u32_at(d, 8)?.checked_add(u32_at(d, PICTURE_SIZE)?)?;
    loop {
        let start = at.checked_add(8)?;
        let end = start.checked_add(u32_at(d, at + 4)?).filter(|end| *end <= d.len())?;
        if &d[at..at + 4] == b"DATC" {
            return (end >= start + 4).then_some(start..end);
        }
        at = end;
    }
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let part = packed(d)?;
    let size = u32_at(d, part.start).filter(|size| *size <= MOST as usize)?;
    let mut text = Vec::with_capacity(size);
    flate2::read::ZlibDecoder::new(&d[part.start + 4..part.end]).take(MOST.into()).read_to_end(&mut text).ok()?;
    (text.len() == size).then_some(text)
}

fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let part = packed(file).expect("it was read from here");
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::new(5));
    z.write_all(text).expect("a Vec takes everything");
    let z = z.finish().expect("a Vec takes everything");
    let mut out = file[..part.start - 4].to_vec();
    out.extend((z.len() as u32 + 4).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(z);
    out.extend(&file[part.end..]);
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"RGMH") && d.len() > HEADER && u32_at(d, 8).is_some_and(|h| d.get(h..h + 2) == Some(b"BM"))
}

fn find(d: &[u8], part: &Range<usize>, what: &str) -> Option<usize> {
    memchr::memmem::find(d.get(part.clone())?, what.as_bytes()).map(|at| part.start + at)
}

/// The tag that starts with `what`, up to its `>`.
fn tag(d: &[u8], part: &Range<usize>, what: &str) -> Option<Range<usize>> {
    let start = find(d, part, what)?;
    let end = start + memchr::memchr(b'>', &d[start..part.end])?;
    Some(start..end)
}

fn text(d: &[u8], at: Option<Range<usize>>) -> Option<&str> {
    std::str::from_utf8(&d[at?]).ok()
}

/// What the level keeps for the player: the list of entities names it, a later one has its state.
fn player(d: &[u8]) -> Option<Range<usize>> {
    let class = memchr::memmem::find(d, b" class=\"Player\"")?;
    let start = memchr::memmem::rfind(&d[..class], b"<Entity ")?;
    let id = text(d, quoted(d, &(start..class), "id"))?;
    let at = memchr::memmem::rfind(d, format!("<Entity id=\"{id}\">").as_bytes()).filter(|at| *at > class)?;
    let end = at + memchr::memmem::find(&d[at..], b"</Entity>")?;
    Some(at..end)
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(file).ok_or("This is not a Crysis save.")?;
    let all = 0..d.len();
    let mut t = TextValues::new(&d);
    let about = tag(&d, &all, "<Metadata ").ok_or("This Crysis save has no description of its level.")?;
    for (label, name) in [("Level", "level"), ("Saved", "saveTime")] {
        if let Some(v) = text(&d, quoted(&d, &about, name)) {
            t.show(&["Save", label], v);
        }
    }
    let player = player(&d).ok_or("The player is missing from this Crysis save.")?;
    if let Some(actor) = tag(&d, &player, "<CActor ") {
        let most = text(&d, quoted(&d, &actor, "maxHealth")).and_then(|v| v.parse::<i64>().ok());
        if let Some(most) = most.filter(|m| (1..=10_000).contains(m)) {
            t.decimal(&["Player", "Health"], quoted(&d, &actor, "health"), 1.0, most as f64, 0);
        }
    }
    if let Some(suit) = tag(&d, &player, "<Nanosuit ") {
        t.decimal(&["Player", "Suit energy"], quoted(&d, &suit, "nanoSuitEnergy"), 0.0, SUIT_ENERGY, 2);
    }
    ammo(&d, &player, &mut t);
    t.inside(file, put);
    Ok(t.finish(KIND))
}

/// The list holds what the player carries first, and then the most of each kind that fits.
fn ammo(d: &[u8], player: &Range<usize>, t: &mut TextValues) -> Option<()> {
    let list = tag(d, player, "<Ammo AmmoAmount=")?;
    let end = find(d, &(list.end..player.end), "</Ammo>")?;
    let carried: usize = text(d, quoted(d, &list, "AmmoAmount"))?.parse().ok()?;
    let mut rows = vec![];
    let mut from = list.end;
    // There are fewer than thirty kinds.
    while let Some(row) = tag(d, &(from..end), "<Ammo ").filter(|_| rows.len() < 1000) {
        rows.push((text(d, quoted(d, &row, "AmmoName"))?, quoted(d, &row, "Bullets")));
        from = row.end;
    }
    let (now, most) = rows.split_at_checked(carried)?;
    for (name, at) in now {
        let most = most.iter().find(|m| m.0 == *name).and_then(|m| text(d, m.1.clone())?.parse::<i64>().ok());
        if let Some(most) = most.filter(|m| *m > 0) {
            let label = AMMO.iter().find(|a| a.0 == *name).map_or(*name, |a| a.1);
            t.whole(&["Ammo", label], at.clone(), 0, most);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVEL: &str = r#"<SaveGame>
 <Metadata version="14" level="island" saveTime="2008-10-10T00:58:53Z"/>
   <Entity id="7" name="Dude" class="Player" pos="1,2,3">
   </Entity>
   <Entity id="7">
        <Ammo AmmoAmount="1" AmmoCapacity="2">
         <Ammo AmmoName="bullet" Bullets="12"/>
         <Ammo AmmoName="rocket" Bullets="3"/>
         <Ammo AmmoName="bullet" Bullets="280"/>
        </Ammo>
       <CActor health="80" maxHealth="200"/>
       <Nanosuit nanoSuitEnergy="57.39584" nanoSuitActive="1"/>
   </Entity>
</SaveGame>"#;

    fn save() -> Vec<u8> {
        let mut d = b"RGMH\x01\0\0\0\x28\0\0\0".to_vec();
        d.resize(HEADER, 0);
        d[PICTURE_SIZE] = 6;
        d.extend(b"BM\x06\0\0\0META\x02\0\0\0<>DATC\x04\0\0\0\0\0\0\0");
        put(&d, LEVEL.as_bytes())
    }

    #[test]
    fn health_energy_and_ammo_change() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Level").unwrap(), "island");
        assert!(doc.set("/Ammo/SCAR ammo", 281.into()).is_err());
        assert!(doc.view.pointer("/Ammo/Rockets").is_none());
        doc.set("/Ammo/SCAR ammo", 280.into()).unwrap();
        doc.set("/Player/Health", 200.into()).unwrap();
        doc.set("/Player/Suit energy", 200.into()).unwrap();
        let wanted = LEVEL.replacen("\"12\"", "\"280\"", 1).replace("\"80\"", "\"200\"").replace("57.39584", "200.00");
        assert_eq!(unpack(&doc.to_bytes().unwrap()).unwrap(), wanted.as_bytes());
        assert!(parse(&d[..d.len() - 9]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
