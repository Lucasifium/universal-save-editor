//! 9 Kings `9KingsSettings.json`: a JSON object whose entries each keep their value as JSON text
//! inside a string (`SerializedValue`). The values are opened in place and written back the way
//! the game indents them.

use serde_json::Value;

const INNER: &str = "SerializedValue";

/// Indented by two spaces with Windows line ends, as the game writes it. (A line end inside a
/// text is escaped, so every bare one is between values.)
fn text(v: &Value) -> Option<String> {
    Some(serde_json::to_string_pretty(v).ok()?.replace('\n', "\r\n"))
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.first() != Some(&b'{') || super::find_bytes(&d[..d.len().min(4 << 20)], b"\"KingSettingsDictionary\"").is_none() {
        return None;
    }
    let mut root: Value = serde_json::from_slice(d).ok()?;
    let mut any = false;
    for entry in root.as_object_mut()?.values_mut() {
        let Some(slot) = entry.get_mut(INNER) else { continue };
        let Some(inner) = slot.as_str().and_then(|s| Some((s, serde_json::from_str::<Value>(s).ok()?))) else { continue };
        // Only a value that is written back letter for letter is opened.
        if (inner.1.is_object() || inner.1.is_array()) && text(&inner.1).as_deref() == Some(inner.0) {
            *slot = inner.1;
            any = true;
        }
    }
    let json = serde_json::to_vec(&root).ok()?;
    (any && pack(&json).ok()? == d).then_some(json)
}

pub fn pack(json: &[u8]) -> Result<Vec<u8>, String> {
    let mut root: Value = serde_json::from_slice(json).map_err(|e| problem!(Json, fmt "The save is no longer valid JSON: {e}"))?;
    for entry in root.as_object_mut().ok_or("The save is no longer a JSON object")?.values_mut() {
        if let Some(slot) = entry.get_mut(INNER).filter(|s| !s.is_string()) {
            *slot = Value::String(text(slot).ok_or(problem!(Repack, "The save could not be written as JSON"))?);
        }
    }
    text(&root).map(String::into_bytes).ok_or_else(|| problem!(Repack, "The save could not be written as JSON").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_inside_strings_open_and_go_back() {
        let inner = "{\r\n  \"KingOfNothing\": {\r\n    \"TotalXP\": 1200,\r\n    \"Perks\": {},\r\n    \"Won\": [\r\n      1,\r\n      2\r\n    ]\r\n  }\r\n}";
        let file = format!(
            "{{\r\n  \"KingSettingsDictionary\": {{\r\n    \"Key\": \"KingSettingsDictionary\",\r\n    \"SerializedValue\": {}\r\n  }},\r\n  \"Other\": {{\r\n    \"Key\": \"Other\",\r\n    \"SerializedValue\": \"plain\"\r\n  }}\r\n}}",
            serde_json::to_string(inner).unwrap()
        );
        let json = open(file.as_bytes()).unwrap();
        let mut v: Value = serde_json::from_slice(&json).unwrap();
        let xp = v.pointer_mut("/KingSettingsDictionary/SerializedValue/KingOfNothing/TotalXP").unwrap();
        assert_eq!(*xp, 1200);
        *xp = Value::from(5000);
        let out = pack(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), file.replace("1200", "5000"));
        assert!(open(br#"{"a": 1}"#).is_none());
    }
}
