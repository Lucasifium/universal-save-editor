//! Hard Truck Apocalypse and Rise of Clans saves (`maps/currentmap.xml` in a save's folder): the
//! whole map as XML in the Russian Windows code page. The player is an object like any other, with
//! the money on it and the truck inside.

use super::text_values::{between, quoted, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Hard Truck Apocalypse save";

/// The tag that holds `key`, from its `<` to its `>`.
fn tag_with(d: &[u8], key: &str) -> Option<Range<usize>> {
    let at = memchr::memmem::find(d, key.as_bytes())?;
    let start = memchr::memrchr(b'<', &d[..at])?;
    Some(start..at + memchr::memchr(b'>', &d[at..])?)
}

fn player(d: &[u8]) -> Option<Range<usize>> {
    let tag = tag_with(d, "Prototype=\"player\"")?;
    quoted(d, &tag, "Money").map(|_| tag)
}

/// Where the parts of the player's truck end. Other vehicles follow after the player's own object.
fn truck_end(d: &[u8], from: usize) -> Option<usize> {
    let end = from + memchr::memmem::find(&d[from..], b"</Parts>")?;
    let mut depth = 0;
    for at in memchr::memmem::find_iter(&d[from..end], b"Object") {
        match d[from + at - 1] {
            b'<' => depth += 1,
            b'/' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    (depth > 0).then_some(end)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"<?xml") && memchr::memmem::find(&d[..d.len().min(200)], b"<General").is_some() && player(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let player = player(d).ok_or("There is no player in this Hard Truck Apocalypse map.")?;
    let mut t = TextValues::new(d);
    t.whole(&["Driver", "Money"], quoted(d, &player, "Money"), 0, 99_999_999);
    let truck = truck_end(d, player.end).unwrap_or(player.end);
    for (shown, part) in [("Driver's cab", "<CABIN"), ("Cargo bed", "<BASKET")] {
        let starts = memchr::memmem::find_iter(&d[player.end..truck], part.as_bytes()).map(|at| player.end + at);
        // CABIN_SMALL_GUN and its like are weapons.
        let Some(start) = starts.into_iter().find(|at| d[at + part.len()].is_ascii_whitespace()) else { continue };
        let Some(end) = memchr::memchr(b'>', &d[start..]) else { continue };
        let tag = start..start + end;
        let most = quoted(d, &tag, "MaxDurability").and_then(|r| std::str::from_utf8(&d[r]).ok()?.parse::<f64>().ok());
        if let Some(most) = most.filter(|n| *n > 0.0) {
            t.decimal(&["Truck", shown], quoted(d, &tag, "Durability"), 0.0, most, 3);
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "<?xml version=\"1.0\" encoding=\"windows-1251\" standalone=\"yes\" ?>\n<General\n\tMapName=\"r1m1\">\n<Object Money=\"7\" />\n\
        <Object\n\tName=\"Player1\"\n\tPrototype=\"player\"\n\tMoney=\"5000\">\n<Object Name=\"MyCar\">\n<Parts>\n<CABIN_SMALL_GUN\n\tDurability=\"3.000\" />\n\
        <CABIN\n\tpresent=\"1\"\n\tDurability=\"12.277\"\n\tMaxDurability=\"42.512\">\n</CABIN>\n</Parts></Object></Object>\n\
        <Object><Parts><BASKET\n\tDurability=\"1.000\"\n\tMaxDurability=\"2.000\"></Parts></Object></General>";

    #[test]
    fn money_and_the_truck_change() {
        let d = SAVE.as_bytes();
        assert!(looks(d));
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Truck/Cargo bed").is_none());
        assert!(doc.set("/Truck/Driver's cab", crate::tree::num(43.0)).is_err());
        doc.set("/Truck/Driver's cab", crate::tree::num(42.5)).unwrap();
        doc.set("/Driver/Money", 120000.into()).unwrap();
        let want = SAVE.replace("\"5000\"", "\"120000\"").replace("\"12.277\"", "\"42.500\"");
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), want);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }
}
