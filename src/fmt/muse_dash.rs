//! Muse Dash, `<number>MuseDashSaves.sav`: an Odin Serializer dictionary of byte arrays, each of
//! which is a stream of its own. `Account` has the experience and the pieces won for every
//! character and elfin.

use super::fields::{Builder, Checksum, Kind};
use super::naheulbeuk::{read, same, Node, V};
use crate::tree::TreeDoc;

pub const KIND: &str = "Muse Dash save";

/// The characters in the game's own order.
const CHARACTERS: [&str; 37] = [
    "Bassist Rin", "Bad Girl Rin", "Sleepwalker Girl Rin", "Bunny Girl Rin", "Pilot Buro", "Idol Buro", "Zombie Girl Buro",
    "Joker Buro", "Violinist Marija", "Maid Marija", "Magical Girl Marija", "Little Devil Marija", "The Girl in Black Marija",
    "Christmas Gift Rin", "Sailor Suit Buro", "Navigator Yume", "Game Streamer NEKO", "Part-Time Warrior Rin",
    "Red-White Miko Hakurei Reimu", "Rebirth Girl El_Clear", "Sister Marija", "Black-White Magician Kirisame Marisa",
    "Leader of Rhodes Island Amiya", "Boxer Ola", "Exorcist Master Buro", "Hatsune Miku", "Kagamine Rin & Len", "Racer Rin",
    "Mechanical Ballerina Marija", "Sarkaz Mercenary Wiš'adel", "Divine Gear Buro", "Nocturne Bloodheir Buro",
    "Flametide Pirate Rin", "Diver Buro", "Umarija", "Ghost Marija", "Phantom Thief Rin",
];
const ELFINS: [&str; 12] = [
    "Mio Sir", "Angela", "Thanatos", "Rabot-233", "Little Nurse", "Little Witch", "Dragon Girl", "Lilith", "Dr. Paige",
    "Silencer", "Neon Egg", "BetaGo",
];
/// The pieces that unlock a character or an elfin.
const PIECES: i64 = 8;

/// The dictionary that opens the file, before the names of what is in it.
const FIRST: &str = "System.Collections.Generic.Dictionary`2[[System.String, mscorlib],[System.Byte[], mscorlib]]";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"\x02\x2F") && d.get(11..11 + FIRST.len() * 2).is_some_and(|t| same(t, FIRST)) && memchr::memmem::find(&d[..d.len().min(1024)], b"A\0c\0c\0o\0u\0n\0t\0").is_some()
}

/// The value of a dictionary under this name.
fn under<'v, 'a>(node: &'v Node<'a>, name: &str) -> Option<&'v V<'a>> {
    node.entries().iter().find_map(|v| match v {
        V::Node(pair) if matches!(pair.get("$k"), Some(V::Text(t)) if same(t, name)) => pair.get("$v"),
        _ => None,
    })
}

/// What a variable holds: a constant with a typed value with the result in it.
fn result<'v, 'a>(node: &'v Node<'a>, name: &str) -> Option<&'v V<'a>> {
    let V::Node(constant) = under(node, name)? else { return None };
    let V::Node(value) = constant.get("m_Value")? else { return None };
    value.get("m_Result")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The account was not found in this save";
    let root = read(d, 0..d.len()).ok_or(bad)?;
    let Some(V::Node(bytes)) = under(&root, "Account") else { return Err(bad.into()) };
    let part = bytes.values().find_map(|v| if let V::Bytes(part) = v { Some(part.clone()) } else { None }).ok_or(bad)?;
    let account = read(d, part).ok_or(bad)?;
    let mut b = Builder::new(d);
    if let Some(V::Num(at, kind @ Kind::I32)) = result(&account, "Exp") {
        b.field(&["Player", "Experience"], *at, *kind);
    }
    let items = match result(&account, "Items") {
        Some(V::Node(list)) => list.entries(),
        _ => &[],
    };
    for item in items {
        let V::Node(item) = item else { continue };
        let Some(V::Node(fields)) = item.get("m_Fields") else { continue };
        let (Some(V::Text(what)), Some(V::Num(index, Kind::I32)), Some(V::Num(count, Kind::I32))) =
            (result(fields, "type"), result(fields, "index"), result(fields, "count"))
        else {
            continue;
        };
        let (group, one, names) = if same(what, "character") {
            ("Characters", "Character", &CHARACTERS[..])
        } else if same(what, "elfin") {
            ("Elfins", "Elfin", &ELFINS[..])
        } else {
            continue;
        };
        let index = super::spans::u32_at(d, *index).unwrap_or(u32::MAX) as usize;
        let name = names.get(index).map_or_else(|| format!("{one} {}", index.saturating_add(1)), |n| (*n).into());
        b.ranged(&[group, &name], *count, Kind::I32, 0, PIECES);
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&[1][..], &(s.len() as u32).to_le_bytes(), &s.bytes().flat_map(|c| [c, 0]).collect::<Vec<_>>()].concat()
    }

    fn node(name: &str, kind: &str, id: i32, body: &[Vec<u8>]) -> Vec<u8> {
        let head = if name.is_empty() { vec![2] } else { [vec![1], text(name)].concat() };
        [head, vec![0x2F], id.to_le_bytes().to_vec(), text(kind), id.to_le_bytes().to_vec(), body.concat(), vec![5]].concat()
    }

    fn list(all: &[Vec<u8>]) -> Vec<u8> {
        [&[6][..], &(all.len() as u64).to_le_bytes(), &all.concat(), &[7]].concat()
    }

    fn pair(key: &str, value: Vec<u8>) -> Vec<u8> {
        [vec![4, 0x2E, 39], text("$k"), text(key), value, vec![5]].concat()
    }

    fn holds(key: &str, result: Vec<u8>) -> Vec<u8> {
        pair(key, node("$v", "Constance, A", 1, &[node("m_Value", "Value, A", 2, &[result])]))
    }

    fn number(v: i32) -> Vec<u8> {
        [vec![23], text("m_Result"), v.to_le_bytes().to_vec()].concat()
    }

    fn item(what: &str, index: i32, count: i32) -> Vec<u8> {
        let what = [vec![39], text("m_Result"), text(what)].concat();
        let fields = list(&[holds("type", what), holds("index", number(index)), holds("count", number(count))]);
        node("", "Data, A", 3, &[node("m_Fields", "Dictionary, A", 4, &[fields])])
    }

    #[test]
    fn pieces_go_to_the_right_names() {
        let items = list(&[item("character", 15, 3), item("elfin", 1, 8), item("loading", 2, 5), item("character", 90, 1)]);
        let items = node("m_Result", "List, A", 5, &[items]);
        let account = node("", "Dictionary, A", 1, &[list(&[holds("Exp", number(24_503)), holds("Items", items)])]);
        let bytes = [vec![8], (account.len() as i32).to_le_bytes().to_vec(), 1i32.to_le_bytes().to_vec(), account].concat();
        let d = node("", &format!("{FIRST}, mscorlib"), 0, &[list(&[pair("Account", node("$v", "System.Byte[], mscorlib", 1, &[bytes]))])]);
        assert!(looks(&d));
        assert!(!looks(&d[..200]));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Player"]["Experience"], 24_503);
        assert_eq!(t.view["Characters"], json!({"Navigator Yume": 3, "Character 91": 1}));
        assert_eq!(t.view["Elfins"], json!({"Angela": 8}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Characters/Navigator Yume", json!(8)).unwrap();
        let again = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, t.view);
        assert!(parse(&d[..d.len() - 40]).is_err());
    }
}
