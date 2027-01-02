//! The Henry Stickmin Collection `ach.sav` and `bios.sav`, after their deflate layer: a row of
//! texts, each behind a two byte big-endian length. Achievements are `a_…`, bios `b_…=<number>`.

use serde_json::{json, Value};

const LISTS: [(&str, &str); 2] = [("StickminAchievements", "a_"), ("StickminBios", "b_")];

fn texts(mut d: &[u8]) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    while !d.is_empty() {
        let n = u16::from_be_bytes(d.get(..2)?.try_into().ok()?) as usize;
        let text = d.get(2..2 + n)?;
        if n == 0 || !text.iter().all(|b| b.is_ascii_graphic()) {
            return None;
        }
        out.push(std::str::from_utf8(text).ok()?);
        d = &d[2 + n..];
    }
    Some(out)
}

pub fn read(d: &[u8]) -> Option<Value> {
    let all = texts(d)?;
    let first = all.first()?;
    let (name, prefix) = LISTS.into_iter().find(|l| first.starts_with(l.1))?;
    // The bios file also keeps one "info=1" among the bios.
    all.iter().all(|t| t.starts_with(prefix) || *t == "info=1").then(|| json!({ name: all }))
}

pub fn write(v: &Value) -> Option<Vec<u8>> {
    let (_, list) = v.as_object().filter(|o| o.len() == 1)?.iter().next()?;
    let mut out = Vec::new();
    for t in list.as_array()? {
        let t = t.as_str()?;
        out.extend(u16::try_from(t.len()).ok()?.to_be_bytes());
        out.extend(t.as_bytes());
    }
    Some(out)
}
