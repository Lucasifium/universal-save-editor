//! KiriKiri / KAG saves (`.ksd`, `.kdt`): the dictionaries and lists its scripts write with
//! `saveStruct`, as UTF-16 text that can be scrambled or packed, and can follow a small picture
//! for the load screen. The rules are those of KiriKiri Z (BSD licence) and of SavePrism (MIT).

use crate::tree::{child, int_in, num, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};

// ------------------------------------------------------------------ the file

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrap {
    /// The picture in front.
    lead: Vec<u8>,
    /// 0 and 1 scramble each letter, 2 packs the text. `None`: only a picture in front.
    mode: Option<u8>,
}

fn swap(mode: u8, body: &[u8]) -> Vec<u8> {
    body.chunks_exact(2)
        .flat_map(|c| {
            let u = u16::from_le_bytes([c[0], c[1]]);
            match mode {
                0 if u >= 0x20 => u ^ ((u & 0xFE) << 8) ^ 1,
                0 => u,
                _ => (u & 0xAAAA) >> 1 | (u & 0x5555) << 1,
            }
            .to_le_bytes()
        })
        .collect()
}

/// The UTF-16 text inside, with its byte-order mark.
pub fn unwrap(d: &[u8]) -> Option<(Wrap, Vec<u8>)> {
    let lead = if d.starts_with(b"BM") { u32::from_le_bytes(d.get(2..6)?.try_into().ok()?) as usize } else { 0 };
    let t = d.get(lead..)?;
    if t.starts_with(&[0xFF, 0xFE]) && lead > 0 {
        return Some((Wrap { lead: d[..lead].to_vec(), mode: None }, t.to_vec()));
    }
    let rest = t.strip_prefix(&[0xFE, 0xFE])?;
    let mode = *rest.first().filter(|m| **m <= 2)?;
    let body = rest[1..].strip_prefix(&[0xFF, 0xFE])?;
    let text = if mode == 2 {
        let size = |at: usize| body.get(at..at + 8).and_then(|b| usize::try_from(u64::from_le_bytes(b.try_into().ok()?)).ok());
        let (packed, full) = (size(0)?, size(8)?);
        if packed != body.len() - 16 || full > 256 << 20 {
            return None;
        }
        let mut out = vec![];
        flate2::read::ZlibDecoder::new(&body[16..]).take(full as u64 + 1).read_to_end(&mut out).ok()?;
        (out.len() == full).then_some(out)?
    } else {
        (body.len() % 2 == 0).then(|| swap(mode, body))?
    };
    Some((Wrap { lead: d[..lead].to_vec(), mode: Some(mode) }, [&[0xFF, 0xFE], &text[..]].concat()))
}

pub fn wrap(text: &[u8], w: &Wrap) -> Result<Vec<u8>, String> {
    let Some(mode) = w.mode else { return Ok([&w.lead, text].concat()) };
    let body = text.strip_prefix(&[0xFF, 0xFE]).ok_or("the text lost its byte-order mark")?;
    let mut out = [&w.lead[..], &[0xFE, 0xFE, mode, 0xFF, 0xFE]].concat();
    if mode == 2 {
        let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        let packed = e.write_all(body).and_then(|()| e.finish()).map_err(|e| e.to_string())?;
        out.extend((packed.len() as u64).to_le_bytes());
        out.extend((body.len() as u64).to_le_bytes());
        out.extend(packed);
    } else {
        let packed = swap(mode, body);
        // A few letters come out as others when the game undoes the scrambling.
        if let Some(i) = swap(mode, &packed).iter().zip(body).position(|(a, b)| a != b) {
            let c = String::from_utf16_lossy(&[u16::from_le_bytes([body[i & !1], body[i | 1]])]);
            return Err(format!("the game can't read the letter {c} in this kind of save"));
        }
        out.extend(packed);
    }
    Ok(out)
}

// ------------------------------------------------------------------ the text

#[derive(Clone, Copy, Debug)]
enum Kind {
    Int,
    /// `0x1.8p+1 /* 3 */`: the exact number, and the same for people.
    Real,
    Text,
}

#[derive(Clone, Debug)]
struct Doc {
    raw: String,
    leaves: Vec<(usize, usize, Kind)>,
}

fn real(f: f64) -> String {
    let bits = f.to_bits();
    let (sign, exp, frac) = (if f.is_sign_negative() { "-" } else { "" }, (bits >> 52 & 0x7FF) as i64, bits & ((1 << 52) - 1));
    // Zero, and numbers too small to matter.
    if exp == 0 {
        return format!("{sign}0.0");
    }
    format!("{sign}0x1.{frac:013X}p{} /* {f} */", exp - 1023)
}

fn token(kind: Kind, v: &Value) -> Result<String, String> {
    Ok(match kind {
        Kind::Int => int_in(v, i64::MIN.into(), i64::MAX.into(), "This number")?.to_string(),
        Kind::Real => real(v.as_f64().filter(|f| f.is_finite()).ok_or("must be a number")?),
        Kind::Text => {
            let s = v.as_str().ok_or("must be text")?;
            if s.chars().any(|c| c < ' ' && !matches!(c, '\n' | '\r' | '\t')) {
                return Err("must be text".into());
            }
            let s = [("\\", "\\\\"), ("\"", "\\\""), ("'", "\\'"), ("\n", "\\n"), ("\r", "\\r"), ("\t", "\\t")].iter().fold(s.to_string(), |s, (a, b)| s.replace(a, b));
            format!("\"{s}\"")
        }
    })
}

impl Backend for Doc {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let (a, b, kind) = self.leaves[*id];
            p.add(a, b, token(kind, v)?.into_bytes());
        }
        p.apply(self.raw.as_bytes())
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf].2 {
            // Numbers too small to matter are written as zero.
            Kind::Real => v.as_f64().map_or(v, |f| num(if f.is_subnormal() { 0.0 } else { f })),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        token(self.leaves[leaf].2, v).map(|_| ())
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct P<'a> {
    s: &'a str,
    pos: usize,
    leaves: Vec<(usize, usize, Kind)>,
    editable: HashMap<String, usize>,
}

impl P<'_> {
    fn space(&mut self) {
        loop {
            let rest = &self.s[self.pos..];
            self.pos += rest.len() - rest.trim_start().len();
            let rest = &self.s[self.pos..];
            let Some(n) = rest.strip_prefix("/*").and_then(|r| r.find("*/")) else { return };
            self.pos += n + 4;
        }
    }
    fn eat(&mut self, t: &str) -> bool {
        self.space();
        let hit = self.s[self.pos..].starts_with(t);
        if hit {
            self.pos += t.len();
        }
        hit
    }
    fn need(&mut self, t: &str) -> Option<()> {
        self.eat(t).then_some(())
    }
    fn leaf(&mut self, ptr: Option<&str>, start: usize, kind: Kind) {
        if let Some(p) = ptr {
            self.editable.insert(p.to_string(), self.leaves.len());
            self.leaves.push((start, self.pos, kind));
        }
    }
    fn text(&mut self) -> Option<String> {
        self.need("\"")?;
        let mut out = vec![];
        let mut it = self.s[self.pos..].char_indices().peekable();
        while let Some((i, c)) = it.next() {
            let c = match c {
                '"' => {
                    self.pos += i + 1;
                    return String::from_utf16(&out).ok();
                }
                '\\' => match it.next()?.1 {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'a' => '\u{7}',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'v' => '\u{b}',
                    'x' | 'X' => {
                        let mut n = 0;
                        for _ in 0..4 {
                            let Some(d) = it.peek().and_then(|(_, c)| c.to_digit(16)) else { break };
                            n = n * 16 + d;
                            it.next();
                        }
                        out.push(n as u16);
                        continue;
                    }
                    c => c,
                },
                c => c,
            };
            out.extend(c.encode_utf16(&mut [0; 2]).iter());
        }
        None
    }
    fn value(&mut self, ptr: Option<&str>, depth: usize) -> Option<Value> {
        if depth > 200 {
            return None;
        }
        self.eat("(const)");
        self.space();
        let start = self.pos;
        if self.eat("%[") {
            let mut m = Map::new();
            while !self.eat("]") {
                let k = unique_key(&m, &self.text()?);
                self.need("=>")?;
                let v = self.value(ptr.map(|p| child(p, &k)).as_deref(), depth + 1)?;
                m.insert(k, v);
                if !self.eat(",") {
                    self.need("]")?;
                    break;
                }
            }
            return Some(Value::Object(m));
        }
        if self.eat("[") {
            let mut a = vec![];
            while !self.eat("]") {
                a.push(self.value(ptr.map(|p| format!("{p}/{}", a.len())).as_deref(), depth + 1)?);
                if !self.eat(",") {
                    self.need("]")?;
                    break;
                }
            }
            return Some(Value::Array(a));
        }
        if self.eat("<%") {
            let n = self.s[self.pos..].find("%>")?;
            let bytes = self.s[self.pos..self.pos + n].split_whitespace().count();
            self.pos += n + 2;
            return Some(Value::String(format!("<{bytes} bytes>")));
        }
        if self.s[self.pos..].starts_with('"') {
            let s = self.text()?;
            self.leaf(ptr, start, Kind::Text);
            return Some(Value::String(s));
        }
        let rest = &self.s[self.pos..];
        let mut n = 0;
        for (i, c) in rest.char_indices() {
            // A sign belongs to the number at its start and after the exponent.
            let sign = matches!(c, '+' | '-') && (i == 0 || rest[..i].ends_with(['p', 'P']) || rest[..i].ends_with(['e', 'E']) && !rest.contains("0x"));
            if !(c.is_ascii_alphanumeric() || c == '.' || sign) {
                break;
            }
            n = i + 1;
        }
        let w = &rest[..n];
        self.pos += n;
        if matches!(w, "void" | "null") {
            return Some(Value::Null);
        }
        if matches!(w.trim_start_matches(['+', '-']), "NaN" | "Infinity") {
            return Some(Value::String(w.into()));
        }
        if let Ok(i) = w.parse::<i64>() {
            self.leaf(ptr, start, Kind::Int);
            return Some(Value::from(i));
        }
        let f = hex_real(w).or_else(|| w.parse().ok())?;
        // The comment with the plain number is part of it.
        let back = self.pos;
        self.space();
        if self.s[back..self.pos].trim().is_empty() {
            self.pos = back;
        } else {
            self.pos = back + self.s[back..self.pos].trim_end().len();
        }
        self.leaf(ptr, start, Kind::Real);
        Some(num(f))
    }
}

/// `-0x1.8p+1`
fn hex_real(w: &str) -> Option<f64> {
    let (sign, w) = w.strip_prefix('-').map_or((1.0, w), |w| (-1.0, w));
    let (digits, exp) = w.strip_prefix("0x")?.split_once(['p', 'P'])?;
    let (whole, frac) = digits.split_once('.').unwrap_or((digits, ""));
    if frac.len() > 13 || whole.len() > 2 {
        return None;
    }
    let n = u64::from_str_radix(&format!("{whole}{frac}"), 16).ok()?;
    let exp: i32 = exp.trim_start_matches('+').parse().ok()?;
    Some(sign * n as f64 * 2f64.powi(-4 * frac.len() as i32) * 2f64.powi(exp)).filter(|f| f.is_finite())
}

pub fn parse(text: &str) -> Option<TreeDoc> {
    let t = text.trim_start();
    if !(t.starts_with("(const)") || t.starts_with("%[")) {
        return None;
    }
    let mut p = P { s: text, pos: 0, leaves: vec![], editable: HashMap::new() };
    let view = p.value(Some(""), 0)?;
    p.space();
    // Some games close the expression or end the text with a zero.
    if !p.s[p.pos..].trim_matches(['\0', ';']).trim().is_empty() || !(view.is_object() || view.is_array()) {
        return None;
    }
    Some(TreeDoc::new(view, p.editable, "KiriKiri save", Box::new(Doc { raw: text.to_string(), leaves: p.leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &str = "(const) %[\r\n \"name\" => \"Mi\\\"ra\",\r\n \"rate\" => 0x1.8000000000000p+1 /* 3 */,\r\n \"items\" => (const) [\r\n  \"sword\",\r\n  -7\r\n ],\r\n \"empty\" => void,\r\n \"blob\" => <% DE AD %>\r\n]";

    #[test]
    fn values_edit_in_place() {
        let mut doc = parse(TEXT).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), TEXT.as_bytes());
        assert_eq!(*doc.view, json!({"name": "Mi\"ra", "rate": 3.0, "items": ["sword", -7], "empty": null, "blob": "<2 bytes>"}));
        doc.set("/name", json!("a'b\nc")).unwrap();
        doc.set("/rate", json!(-0.1)).unwrap();
        doc.set("/items/1", json!(99)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("=> -0x1.999999999999Ap-4 /* -0.1 */,\r\n \"items\""), "{out}");
        assert_eq!(parse(&out).unwrap().view, doc.view);
        for t in ["", "(const)", "%[", "%[\"a\" => ]", "(const) 5", "[1, 2]", "%[a => 1]", "%[\"a\" => \"\\"] {
            assert!(parse(t).is_none(), "{t}");
        }
    }

    #[test]
    fn a_letter_the_scrambling_loses_is_refused() {
        let text: Vec<u8> = "\u{feff}[ \"\u{404}\" ]".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(wrap(&text, &Wrap { lead: vec![], mode: Some(0) }).unwrap_err().contains('\u{404}'));
        assert!(wrap(&text, &Wrap { lead: vec![], mode: Some(1) }).is_ok());
    }

    #[test]
    fn every_kind_of_file_round_trips() {
        let text: Vec<u8> = "\u{feff}(const) %[ \"gold\" => 5, \"\u{540d}\" => \"\u{30e6}\" ]".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let picture = [b"BM".to_vec(), 10u32.to_le_bytes().to_vec(), vec![7; 4]].concat();
        for lead in [vec![], picture] {
            for mode in [None, Some(0), Some(1), Some(2)] {
                let w = Wrap { lead: lead.clone(), mode };
                let file = wrap(&text, &w).unwrap();
                if lead.is_empty() && mode.is_none() {
                    assert!(unwrap(&file).is_none(), "plain text is left to the text reader");
                    continue;
                }
                assert_eq!(unwrap(&file).unwrap(), (w, text.clone()));
                let _ = unwrap(&file[..file.len() / 2]);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("TEXT", TEXT.as_bytes(), 30);
    }
}
