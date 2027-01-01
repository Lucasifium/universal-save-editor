//! Small text and binary layouts that hold plain names and values. Each one opens as JSON and is
//! written back the same way; a file that would not come back byte for byte stays closed.

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Map, Value};

pub struct Form {
    /// What the layer list calls it.
    pub name: &'static str,
    read: fn(&[u8]) -> Option<Value>,
    write: fn(&Value) -> Option<Vec<u8>>,
}

impl std::fmt::Debug for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

impl PartialEq for Form {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Form {}

pub static FORMS: [Form; 4] = [
    Form { name: "Counted texts (The Henry Stickmin Collection)", read: super::stickmin::read, write: super::stickmin::write },
    Form { name: "Counted text pairs (World of Goo)", read: goo_read, write: goo_write },
    Form { name: "Base64 names and values (Garfield Kart)", read: kart_read, write: kart_write },
    Form { name: "SimpleJSON data", read: simple_read, write: simple_write },
];

/// The form this data is in, with its values as JSON.
pub fn open(d: &[u8]) -> Option<(&'static Form, Vec<u8>)> {
    // The same kind of file, but with a reader of its own that finds the level you are in.
    if super::zombotron::looks(d) {
        return None;
    }
    FORMS.iter().find_map(|form| {
        let v = (form.read)(d)?;
        ((form.write)(&v)? == d).then_some(())?;
        Some((form, serde_json::to_vec(&v).ok()?))
    })
}

pub fn pack(form: &Form, json: &[u8]) -> Result<Vec<u8>, String> {
    let v = serde_json::from_slice(json).map_err(|e| problem!(Json, fmt "The save is no longer valid JSON: {e}"))?;
    let out = (form.write)(&v).ok_or(problem!(WontFit, "A value no longer fits the save's layout"))?;
    // What was written has to read as the same save.
    if (form.read)(&out).is_none() {
        return Err(problem!(WontFit, "A value no longer fits the save's layout").into());
    }
    Ok(out)
}

/// A whole number the way it is usually written, or the text itself.
fn guess(t: &str) -> Value {
    t.parse::<i64>().ok().filter(|n| n.to_string() == t).map_or_else(|| t.into(), Value::from)
}

fn plain(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

// ---------------------------------------------------------------- World of Goo

/// `<length>,<text>`: lengths count bytes, and pairs follow each other up to `,0.`
fn counted<'a>(d: &mut &'a [u8]) -> Option<&'a str> {
    let comma = d.iter().take(8).position(|&b| b == b',')?;
    let n: usize = std::str::from_utf8(&d[..comma]).ok()?.parse().ok()?;
    let (text, rest) = d[comma + 1..].split_at_checked(n)?;
    *d = rest;
    std::str::from_utf8(text).ok()
}

const LEVEL: [&str; 4] = ["Level", "Most balls", "Fewest moves", "Best time"];

fn goo_read(d: &[u8]) -> Option<Value> {
    if !d.first()?.is_ascii_digit() || !d.windows(9).take(512).any(|w| w == b",profile_") {
        return None;
    }
    let mut rest = d;
    let mut pairs = Map::new();
    while !matches!(rest, [] | [b',', ..]) {
        let (name, value) = (counted(&mut rest)?, counted(&mut rest)?);
        let value = if name.starts_with("profile_") { profile(value)? } else { guess(value) };
        if pairs.insert(name.into(), value).is_some() {
            return None;
        }
    }
    Some(json!({"Values": pairs, "End": std::str::from_utf8(rest).ok()?}))
}

/// A player: name, flags, seconds played, how many levels, four values for each, and the rest
/// (skipped levels, the tower) as it is.
fn profile(text: &str) -> Option<Value> {
    let mut parts = text.splitn(5, ',');
    let (name, flags, time) = (parts.next()?, parts.next()?, parts.next()?);
    let count: usize = parts.next()?.parse().ok()?;
    let mut rest = parts.next()?;
    let mut levels = vec![];
    for _ in 0..count.min(1000) {
        let mut level = Map::new();
        for key in LEVEL {
            let (value, more) = rest.split_once(',')?;
            rest = more;
            level.insert(key.into(), if key == LEVEL[0] { value.into() } else { guess(value) });
        }
        levels.push(Value::Object(level));
    }
    Some(json!({"Name": name, "Flags": guess(flags), "Seconds played": guess(time), "Levels": levels, "Rest": rest}))
}

fn goo_write(v: &Value) -> Option<Vec<u8>> {
    let mut out = String::new();
    let mut put = |t: &str| {
        out.push_str(&format!("{},{t}", t.len()));
    };
    for (name, value) in v["Values"].as_object()? {
        put(name);
        match value {
            Value::Object(p) => {
                let levels = p.get("Levels")?.as_array()?;
                let mut parts = vec![plain(p.get("Name")?)?, plain(p.get("Flags")?)?, plain(p.get("Seconds played")?)?, levels.len().to_string()];
                for level in levels {
                    for key in LEVEL {
                        parts.push(plain(&level[key])?);
                    }
                }
                if parts.iter().any(|p| p.contains(',')) {
                    return None;
                }
                parts.push(plain(p.get("Rest")?)?);
                put(&parts.join(","));
            }
            other => put(&plain(other)?),
        }
    }
    out.push_str(v["End"].as_str()?);
    Some(out.into_bytes())
}

// ---------------------------------------------------------------- Garfield Kart

/// Lines of `base64(name);base64(value)`.
fn kart_read(d: &[u8]) -> Option<Value> {
    // "coins" in base64, which every save has.
    if d.len() > 1 << 20 || !crate::fmt::find_bytes(d, b"Y29pbnM=;").is_some() {
        return None;
    }
    let text = std::str::from_utf8(d).ok()?;
    let mut out = Map::new();
    let decode = |t: &str| String::from_utf8(STANDARD.decode(t).ok()?).ok();
    let line_end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let body = text.trim_end_matches(['\r', '\n']);
    for line in body.split(line_end) {
        let (name, value) = line.split_once(';')?;
        let value = decode(value)?;
        let value = match value.as_str() {
            "True" => Value::Bool(true),
            "False" => Value::Bool(false),
            t => guess(t),
        };
        if out.insert(decode(name)?, value).is_some() {
            return None;
        }
    }
    Some(json!({"Save": out, "Ends": {"Line": line_end, "File": &text[body.len()..]}}))
}

fn kart_write(v: &Value) -> Option<Vec<u8>> {
    let lines: Option<Vec<String>> = v["Save"]
        .as_object()?
        .iter()
        .map(|(name, value)| {
            let value = match value {
                Value::Bool(b) => if *b { "True" } else { "False" }.to_string(),
                other => plain(other)?,
            };
            Some(format!("{};{}", STANDARD.encode(&name), STANDARD.encode(value)))
        })
        .collect();
    Some((lines?.join(v["Ends"]["Line"].as_str()?) + v["Ends"]["File"].as_str()?).into_bytes())
}

// ---------------------------------------------------------------- SimpleJSON

/// The binary form of Unity's SimpleJSON library: a kind byte, then a 32-bit count and the
/// entries (1 list, 2 object with .NET names), a .NET string (3), or a value (4 int, 5 double,
/// 6 true/false, 7 float).
fn simple_read(d: &[u8]) -> Option<Value> {
    if d.first() != Some(&2) || d.len() < 16 {
        return None;
    }
    let mut at = 0;
    let v = simple_value(d, &mut at, 0)?;
    (at == d.len() && v.as_object().is_some_and(|o| o.len() > 1)).then_some(v)
}

fn take<'a>(d: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
    let b = d.get(*at..at.checked_add(n)?)?;
    *at += n;
    Some(b)
}

fn net_text(d: &[u8], at: &mut usize) -> Option<String> {
    let (mut n, mut shift) = (0usize, 0);
    loop {
        let b = take(d, at, 1)?[0];
        n |= usize::from(b & 0x7f) << shift;
        shift += 7;
        if b < 0x80 {
            break;
        }
        if shift > 28 {
            return None;
        }
    }
    String::from_utf8(take(d, at, n)?.to_vec()).ok()
}

fn simple_value(d: &[u8], at: &mut usize, depth: usize) -> Option<Value> {
    if depth > 64 {
        return None;
    }
    let count = |at: &mut usize| Some(u32::from_le_bytes(take(d, at, 4)?.try_into().ok()?));
    Some(match take(d, at, 1)?[0] {
        1 => (0..count(at)?).map(|_| simple_value(d, at, depth + 1)).collect::<Option<Vec<_>>>()?.into(),
        2 => {
            let mut out = Map::new();
            for _ in 0..count(at)? {
                let name = net_text(d, at)?;
                if out.insert(name, simple_value(d, at, depth + 1)?).is_some() {
                    return None;
                }
            }
            out.into()
        }
        3 => net_text(d, at)?.into(),
        4 => i32::from_le_bytes(take(d, at, 4)?.try_into().ok()?).into(),
        6 => match take(d, at, 1)?[0] {
            0 => false.into(),
            1 => true.into(),
            _ => return None,
        },
        // Always with a point, so it goes back as the same kind.
        7 => serde_json::from_str::<serde_json::Number>(&format!("{:?}", f32::from_le_bytes(take(d, at, 4)?.try_into().ok()?))).ok()?.into(),
        _ => return None,
    })
}

fn simple_write(v: &Value) -> Option<Vec<u8>> {
    let mut out = vec![];
    simple_put(v, &mut out)?;
    Some(out)
}

fn put_text(t: &str, out: &mut Vec<u8>) {
    let mut n = t.len();
    while n > 0x7f {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend(t.as_bytes());
}

fn simple_put(v: &Value, out: &mut Vec<u8>) -> Option<()> {
    match v {
        Value::Array(a) => {
            out.push(1);
            out.extend((a.len() as u32).to_le_bytes());
            a.iter().try_for_each(|x| simple_put(x, out))?;
        }
        Value::Object(o) => {
            out.push(2);
            out.extend((o.len() as u32).to_le_bytes());
            for (name, x) in o {
                put_text(name, out);
                simple_put(x, out)?;
            }
        }
        Value::String(s) => {
            out.push(3);
            put_text(s, out);
        }
        Value::Bool(b) => out.extend([6, u8::from(*b)]),
        Value::Number(n) => match n.as_i64().map(i32::try_from) {
            Some(Ok(n)) => {
                out.push(4);
                out.extend(n.to_le_bytes());
            }
            Some(Err(_)) => return None,
            None => {
                let f: f32 = n.to_string().parse().ok().filter(|f: &f32| f.is_finite())?;
                out.push(7);
                out.extend(f.to_le_bytes());
            }
        },
        Value::Null => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(d: &[u8]) -> (&'static Form, Value) {
        let (form, json) = open(d).unwrap();
        assert_eq!(pack(form, &json).unwrap(), d);
        (form, serde_json::from_slice(&json).unwrap())
    }

    #[test]
    fn world_of_goo_levels_change_and_lengths_follow() {
        let player = "GOO,30,25169,2,GoingUp,11,0,0,HangLow,9,4,31,0,_b:Drained:2031.92:40.27,_2,0,0";
        let file = format!("10,fullscreen5,false4,mrpp1,09,profile_0{},{player},0.", player.len());
        let (form, mut v) = round(file.as_bytes());
        assert_eq!(v["Values"]["profile_0"]["Levels"][1]["Most balls"], 9);
        v["Values"]["profile_0"]["Levels"][1]["Most balls"] = 120.into();
        let out = String::from_utf8(pack(form, &serde_json::to_vec(&v).unwrap()).unwrap()).unwrap();
        assert!(out.contains(&format!("{},GOO,", player.len() + 2)) && out.contains("HangLow,120,4"));
        v["Values"]["profile_0"]["Name"] = "a,b".into();
        assert!(pack(form, &serde_json::to_vec(&v).unwrap()).is_err());
    }

    #[test]
    fn a_player_with_a_part_missing_is_refused() {
        assert!(goo_write(&json!({"Values": {"profile_0": {}}, "End": ",0."})).is_none());
        assert!(goo_write(&json!({"Values": {"profile_0": {"Name": "GOO", "Flags": 1, "Seconds played": 1, "Levels": [1], "Rest": ""}}, "End": ",0."})).is_none());
    }

    #[test]
    fn garfield_kart_lines_open_by_name() {
        let line = |a: &str, b: &str| format!("{};{}", STANDARD.encode(a), STANDARD.encode(b));
        let file = [line("coins", "250"), line("pp_E1C1_0", "True"), line("Unlocked", "LIZ;JON")].join("\n");
        let (form, mut v) = round(file.as_bytes());
        assert_eq!(v["Save"]["coins"], 250);
        assert_eq!(v["Save"]["pp_E1C1_0"], true);
        v["Save"]["coins"] = 9000.into();
        let out = pack(form, &serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(out.starts_with(line("coins", "9000").as_bytes()));
    }

    #[test]
    fn simple_json_keeps_each_kind_of_number() {
        let v: Value = serde_json::from_str(r#"{"Credits":0,"Time":{"Now":90.53307,"Day":100.0},"On":true,"Names":["a",""]}"#).unwrap();
        let file = simple_write(&v).unwrap();
        let (form, back) = round(&file);
        assert_eq!(back, v);
        assert!(pack(form, br#"{"Credits":3000000000,"a":1}"#).is_err());
        assert!(open(&file[..file.len() - 1]).is_none());
    }
}
