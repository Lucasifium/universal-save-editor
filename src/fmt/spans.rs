//! Shared by saves that keep their values as plain text inside a file with length fields: each
//! editable value is a stretch of text (or several copies of it) that is replaced on save, and
//! the 32-bit lengths around it are written again.

use crate::tree::{Backend, TreeDoc};
use serde_json::Value;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// `0` or `1`, shown as a tick.
    Tick,
    /// `true` or `false`, shown as a tick.
    Truth,
    /// `True` or `False`, shown as a tick.
    Capital,
    /// `t` or `f`, shown as a tick.
    Letter,
    /// Something the player has when this is `true` or a number other than 0, shown as a tick.
    Unlocked,
    /// A whole number between two limits.
    Number(i64, i64),
    /// The same, written with a point behind it (`600.`). A fraction is dropped only when the
    /// value is changed.
    Dotted(i64, i64),
    /// The same with six zeros behind the point.
    Whole(i64, i64),
    /// A number with a decimal point, between two limits.
    Real(f64, f64),
    /// The same with six digits behind the point, shown as a whole number when it is one.
    Six(f64, f64),
    /// The same with the digits it needs, at least one (`437.0`).
    Point(f64, f64),
    /// One of these words.
    Word(&'static [&'static str]),
}

#[derive(Clone, Debug)]
pub struct Span {
    /// Every copy of the value.
    pub at: Vec<Range<usize>>,
    /// Where the lengths that count these bytes are.
    pub lengths: Vec<usize>,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
struct Spans {
    data: Arc<Vec<u8>>,
    spans: Vec<Span>,
    /// The file has zeros behind the save and keeps its size.
    padded: bool,
}

impl Backend for Spans {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = (*self.data).clone();
        let mut todo = vec![];
        for (i, v) in changes {
            let span = &self.spans[*i];
            let text = match (span.kind, v) {
                (Kind::Tick, Value::Bool(b)) => u8::from(*b).to_string(),
                (Kind::Truth, Value::Bool(b)) => b.to_string(),
                (Kind::Capital, Value::Bool(b)) => if *b { "True" } else { "False" }.to_string(),
                (Kind::Letter, Value::Bool(b)) => if *b { "t" } else { "f" }.to_string(),
                (Kind::Unlocked, Value::Bool(b)) => if *b { "2.000000" } else { "0.000000" }.to_string(),
                (_, Value::String(s)) => s.clone(),
                (Kind::Dotted(..), v) => format!("{}.", v.as_i64().ok_or("expected a whole number")?),
                (Kind::Whole(..), v) => format!("{}.000000", v.as_i64().ok_or("expected a whole number")?),
                (Kind::Real(..), v) => Value::from(v.as_f64().ok_or("expected a number")?).to_string(),
                (Kind::Six(..), v) => format!("{:.6}", v.as_f64().ok_or("expected a number")?),
                (Kind::Point(..), v) => format!("{:?}", v.as_f64().ok_or("expected a number")?),
                (_, v) => v.as_i64().ok_or("expected a whole number")?.to_string(),
            };
            todo.extend(span.at.iter().map(|r| (r.clone(), text.clone(), &span.lengths)));
        }
        // From the back, so the places in front stay where they are.
        todo.sort_by_key(|(r, ..)| std::cmp::Reverse(r.start));
        for (r, text, lengths) in todo {
            let grown = text.len() as i64 - r.len() as i64;
            out.splice(r, text.into_bytes());
            for at in lengths {
                let old = u32_at(&out, *at).ok_or("the save is cut off")?;
                let len = u32::try_from(i64::from(old) + grown).map_err(|e| e.to_string())?;
                out[*at..*at + 4].copy_from_slice(&len.to_le_bytes());
            }
        }
        if self.padded {
            if out.iter().skip(self.data.len()).any(|b| *b != 0) {
                return Err("the save has no room left for this".into());
            }
            out.resize(self.data.len(), 0);
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match (self.spans[leaf].kind, v.as_f64()) {
            // Only six decimals are written.
            (Kind::Six(..), Some(n)) if n.fract() != 0.0 => read(format!("{n:.6}").as_bytes(), self.spans[leaf].kind).unwrap_or(v),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.spans[leaf].kind {
            Kind::Tick | Kind::Truth | Kind::Capital | Kind::Letter | Kind::Unlocked if v.is_boolean() => Ok(()),
            Kind::Tick | Kind::Truth | Kind::Capital | Kind::Letter | Kind::Unlocked => Err("must be true or false".into()),
            Kind::Number(least, most) | Kind::Dotted(least, most) | Kind::Whole(least, most) => match v.as_i64() {
                Some(n) if (least..=most).contains(&n) => Ok(()),
                _ => Err(format!("must be a whole number between {least} and {most}")),
            },
            Kind::Real(least, most) | Kind::Six(least, most) | Kind::Point(least, most) => match v.as_f64() {
                // Written out, a number this small would need an exponent.
                Some(n) if n != 0.0 && n.abs() < 1e-5 => Err("too close to zero".into()),
                Some(n) if (least..=most).contains(&n) => Ok(()),
                _ => Err(format!("must be a number between {least} and {most}")),
            },
            Kind::Word(all) => match v.as_str() {
                Some(s) if all.contains(&s) => Ok(()),
                _ => Err(format!("must be one of {}", all.join(", "))),
            },
        }
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        match self.spans[leaf].kind {
            Kind::Word(all) => Some(Arc::new(all.iter().map(|s| s.to_string()).collect())),
            _ => None,
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub use super::bytes::u32_at;

/// The value in these bytes when they hold one of this kind, written the way we write it.
pub fn read(text: &[u8], kind: Kind) -> Option<Value> {
    let s = std::str::from_utf8(text).ok()?;
    match kind {
        Kind::Tick => matches!(s, "0" | "1").then(|| (s == "1").into()),
        Kind::Truth => matches!(s, "true" | "false").then(|| (s == "true").into()),
        Kind::Capital => matches!(s, "True" | "False").then(|| (s == "True").into()),
        Kind::Letter => matches!(s, "t" | "f").then(|| (s == "t").into()),
        Kind::Unlocked => match s {
            "true" | "false" => Some((s == "true").into()),
            _ => s.parse::<f64>().ok().map(|n| (n != 0.0).into()),
        },
        Kind::Number(..) => s.parse::<i64>().ok().filter(|n| n.to_string() == s).map(Value::from),
        Kind::Dotted(..) => {
            let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            digits.then(|| s.split_once('.')?.0.parse::<i64>().ok().map(Value::from)).flatten()
        }
        Kind::Whole(..) => read(s.strip_suffix(".000000")?.as_bytes(), Kind::Number(0, 0)),
        Kind::Real(..) => s.parse::<f64>().ok().map(Value::from).filter(|n| n.to_string() == s),
        Kind::Six(..) | Kind::Point(..) => {
            let write = |n: f64| if matches!(kind, Kind::Six(..)) { format!("{n:.6}") } else { format!("{n:?}") };
            let n = s.parse::<f64>().ok().filter(|n| write(*n) == s)?;
            Some(if n.fract() == 0.0 && n.abs() < 1e15 { Value::from(n as i64) } else { n.into() })
        }
        Kind::Word(all) => all.contains(&s).then(|| s.into()),
    }
}

pub fn finish(d: &[u8], view: Value, spans: Vec<(String, Span)>, kind: &'static str) -> TreeDoc {
    document(d, view, spans, kind, false)
}

/// For a file of a fixed size with zeros behind the save.
pub fn finish_padded(d: &[u8], view: Value, spans: Vec<(String, Span)>, kind: &'static str) -> TreeDoc {
    document(d, view, spans, kind, true)
}

fn document(d: &[u8], view: Value, spans: Vec<(String, Span)>, kind: &'static str, padded: bool) -> TreeDoc {
    let editable: HashMap<String, usize> = spans.iter().enumerate().map(|(i, (p, _))| (p.clone(), i)).collect();
    let backend = Spans { data: Arc::new(d.to_vec()), spans: spans.into_iter().map(|s| s.1).collect(), padded };
    TreeDoc::new(view, editable, kind, Box::new(backend)).with_note(crate::i18n::tx("Close the game first."))
}
