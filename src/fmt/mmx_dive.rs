//! Mega Man X DiVE Offline saves (files named with 32 hex digits): Base64 of a count and then
//! that many pairs of UTF-16 texts, a name and its value. Most values are JSON of their own.
//!
//! They open as one JSON object. A value nobody touched is written back as the text it was.

use super::bytes::u32_at;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{Map, Value};

pub type Texts = Vec<(String, String)>;

const MOST: usize = 4096;

fn text(d: &[u8], at: &mut usize) -> Option<String> {
    let len = u32_at(d, *at)? as usize;
    let raw = d.get(*at + 4..(*at + 4).checked_add(len)?)?;
    *at += 4 + len;
    if len % 2 != 0 {
        return None;
    }
    let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16(&units).ok()
}

/// Lists and objects are opened; numbers and plain texts stay the texts the game keeps.
fn value_of(text: &str) -> Value {
    match text.as_bytes().first() {
        Some(b'[' | b'{') => serde_json::from_str(text).unwrap_or_else(|_| text.into()),
        _ => text.into(),
    }
}

pub fn open(data: &[u8]) -> Option<(Texts, Vec<u8>)> {
    // Fewer than 65,536 pairs: the third and fourth byte are zero, so the text starts like this.
    if data.len() < 64 || data.len() % 4 != 0 || &data[3..5] != b"AA" {
        return None;
    }
    let plain = STANDARD.decode(data).ok()?;
    let count = u32_at(&plain, 0)? as usize;
    if count == 0 || count > MOST {
        return None;
    }
    let (mut at, mut texts, mut map) = (4, Texts::with_capacity(count), Map::new());
    for _ in 0..count {
        let (name, value) = (text(&plain, &mut at)?, text(&plain, &mut at)?);
        if map.insert(name.clone(), value_of(&value)).is_some() {
            return None;
        }
        texts.push((name, value));
    }
    if at != plain.len() || !["Player", "Item", "Weapon", "ExtraSaveInfo"].iter().all(|k| map.contains_key(*k)) {
        return None;
    }
    let json = serde_json::to_vec(&Value::Object(map)).ok()?;
    Some((texts, json))
}

pub fn pack(texts: &Texts, json: &[u8]) -> Result<Vec<u8>, String> {
    let Ok(Value::Object(map)) = serde_json::from_slice(json) else { return Err("The save must stay one JSON object".into()) };
    let mut out = (map.len() as u32).to_le_bytes().to_vec();
    let mut put = |t: &str| {
        let raw: Vec<u8> = t.encode_utf16().flat_map(u16::to_le_bytes).collect();
        out.extend((raw.len() as u32).to_le_bytes());
        out.extend(raw);
    };
    for (name, value) in &map {
        put(name);
        let was = texts.iter().find(|(n, _)| n == name).map(|(_, t)| t);
        match (was, value) {
            (Some(t), v) if value_of(t) == *v => put(t),
            (_, Value::String(s)) => put(s),
            (_, v) => put(&v.to_string()),
        }
    }
    Ok(STANDARD.encode(out).into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{decode, encode, Content, Layer};

    fn sample(item: &str) -> Vec<u8> {
        let mut out = 5u32.to_le_bytes().to_vec();
        for t in ["Item", item, "Player", r#"{"$i":201750}"#, "Weapon", r#"[ {"$fa":100001} ]"#, "CardSeqId", "28", "ExtraSaveInfo", r#"{"$zza":201750,"$zzb":32164}"#] {
            let raw: Vec<u8> = t.encode_utf16().flat_map(u16::to_le_bytes).collect();
            out.extend((raw.len() as u32).to_le_bytes());
            out.extend(raw);
        }
        STANDARD.encode(out).into_bytes()
    }

    #[test]
    fn only_the_edited_text_changes() {
        let file = sample(r#"[{"$ia":1,"$ib":500,"$ic":0}]"#);
        let mut d = decode(&file);
        assert!(matches!(d.layers.as_slice(), [Layer::MmxDive(_)]), "{:?}", d.layers);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), file, "unchanged save written back as it was");
        let Content::Json { value, .. } = &mut d.content else { panic!("not JSON") };
        *value.pointer_mut("/Item/0/$ib").unwrap() = 900.into();
        // The spaces in the weapon list are still there: that text was not written anew.
        assert_eq!(encode(&d.layers, &d.content).unwrap(), sample(r#"[{"$ia":1,"$ib":900,"$ic":0}]"#));
    }

    #[test]
    fn other_files_are_left_alone() {
        let file = sample("[]");
        assert!(open(&file).is_some());
        assert!(open(&file[..file.len() - 4]).is_none());
        assert!(open(STANDARD.encode([0u8; 90]).as_bytes()).is_none());
        assert!(open(STANDARD.encode([0xFFu8, 0, 0, 0].repeat(30)).as_bytes()).is_none());
    }
}
