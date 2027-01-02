//! Small questions about JSON that the readers share.

use serde_json::Value;

/// Is it the same JSON when a whole number may be kept as a decimal one (`1e18` for
/// 1000000000000000000), as the saves of web games do?
pub fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_json(v, w))),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_json(v, w)),
        (Value::Number(x), Value::Number(y)) if x.is_f64() != y.is_f64() => {
            let (whole, decimal) = if x.is_f64() { (y, x) } else { (x, y) };
            // Exactly: a rounded number isn't the one that was asked for.
            let whole = whole.to_string().parse::<i128>().ok();
            whole.is_some() && decimal.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 1e38).map(|f| f as i128) == whole
        }
        // Games keep most decimals in 32 bits: a decimal typed with more digits than fit there
        // comes back as the nearest one. Past a million that is no longer a rounding.
        (Value::Number(x), Value::Number(y)) if x.is_f64() => {
            x == y || matches!((x.as_f64(), y.as_f64()), (Some(x), Some(y)) if x.fract() != 0.0 && y.fract() != 0.0 && x.abs() < 1e6 && x as f32 == y as f32)
        }
        _ => a == b,
    }
}

/// True when `data` certainly isn't a JSON object or array, going by its first bytes: it isn't
/// UTF-8, or its first character that isn't white space is something else, so `parse_json` of
/// its trimmed text would say no. A cheap test to make before decrypting or parsing a whole
/// file.
pub fn not_json_start(data: &[u8]) -> bool {
    json_ruled_out_by_start(&data[..data.len().min(256)]) || data.iter().all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
}

/// `not_json_start` for the first bytes of some data: true when they already show it isn't a
/// JSON object or array. (White space alone settles nothing: the rest may follow; nor does a
/// character cut off at the end of `head`.)
pub fn json_ruled_out_by_start(head: &[u8]) -> bool {
    let text = match std::str::from_utf8(head) {
        Ok(t) => t,
        // Bytes that are never UTF-8: the whole text isn't either.
        Err(e) if e.error_len().is_some() => return true,
        Err(e) => std::str::from_utf8(&head[..e.valid_up_to()]).unwrap_or_default(),
    };
    // The same white space as `str::trim`.
    match text.chars().find(|c| !c.is_whitespace()) {
        Some('{' | '[') | None => false,
        Some(_) => true,
    }
}

pub fn parse_json(s: &str) -> Option<Value> {
    if !(s.starts_with('{') || s.starts_with('[')) {
        return None;
    }
    let count = |what: u8| s.bytes().filter(|&c| c == what).count() as u64;
    if !crate::memory::text_fits(s.len(), || count(b',') + count(b'[') + count(b'{')) {
        return None;
    }
    serde_json::from_str(s).ok()
}
