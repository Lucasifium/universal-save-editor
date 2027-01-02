//! Content Warning `Save<n>.bin`: a `version:2` line, then parts written as `type name|{json}` and
//! joined by `|`. They open as one JSON object, `{"Header": …, "Parts": [{"Type": …, "Data": …}]}`.

use serde_json::{Value, json};

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(b"version:") {
        return None;
    }
    let (header, mut rest) = std::str::from_utf8(d).ok()?.split_once('\n')?;
    if !rest.starts_with("SerializedSave, ") {
        return None;
    }
    let mut parts = vec![];
    loop {
        let (kind, tail) = rest.split_once('|')?;
        let mut stream = serde_json::Deserializer::from_str(tail).into_iter::<Value>();
        let data = stream.next()?.ok()?;
        parts.push(json!({"Type": kind, "Data": data}));
        rest = &tail[stream.byte_offset()..];
        match rest.strip_prefix('|') {
            Some(more) => rest = more,
            None if rest.is_empty() => break,
            None => return None,
        }
    }
    let json = serde_json::to_vec(&json!({"Header": header, "Parts": parts})).ok()?;
    // Only a save that is written back letter for letter is opened.
    (join(&json).ok()? == d).then_some(json)
}

pub fn pack(json: &[u8]) -> Result<Vec<u8>, String> {
    let out = join(json)?;
    // A changed header or part name can leave a file that no longer reads as a save.
    if open(&out).is_none() {
        return Err(GONE.into());
    }
    Ok(out)
}

const GONE: &str = "The save's parts are no longer in place";

fn join(json: &[u8]) -> Result<Vec<u8>, String> {
    let root: Value = serde_json::from_slice(json).map_err(|e| problem!(Json, fmt "The save is no longer valid JSON: {e}"))?;
    let header = root["Header"].as_str().filter(|h| !h.contains('\n')).ok_or(GONE)?;
    let parts = root["Parts"].as_array().filter(|p| !p.is_empty()).ok_or(GONE)?;
    let part = |p: &Value| Some(format!("{}|{}", p["Type"].as_str().filter(|t| !t.contains('|'))?, p.get("Data")?));
    let parts: Option<Vec<String>> = parts.iter().map(part).collect();
    Ok(format!("{header}\n{}", parts.ok_or(GONE)?.join("|")).into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_open_and_go_back() {
        let file = "version:2\nSerializedSave, Assembly-CSharp, Version=0.0.0.0|{\"CurrentDay\":2,\"Money\":150,\"SurfaceItems\":[{\"posX\":-17.72397232055664,\"posZ\":6.0033040046691898}]}|NetworkDealBase+SerializedNetworkDeal, Assembly-CSharp|{\"progress\":0,\"note\":\"a|b\"}";
        let json = open(file.as_bytes()).unwrap();
        let mut v: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v["Parts"][1]["Data"]["note"], "a|b");
        v["Parts"][0]["Data"]["Money"] = Value::from(9000);
        let out = pack(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), file.replace("150", "9000"));
        assert!(open(b"version:2\nSerializedSave, x|{\"Money\":1}|").is_none(), "a cut-off save stays closed");
        assert!(open(b"version:2\nSerializedSave, x|{\"Money\": 1}").is_none(), "spacing the game does not write");
        assert!(open(b"version:2\nOther, x|{}").is_none());
        v["Parts"][0]["Type"] = Value::from("a|b");
        assert!(pack(&serde_json::to_vec(&v).unwrap()).is_err(), "a type name can't hold the separator");
        v["Parts"][0]["Type"] = Value::from("SerializedSave, Assembly-CSharp");
        assert!(pack(&serde_json::to_vec(&v).unwrap()).is_ok());
        for header in ["", "Version 2", "version:2\nx"] {
            v["Header"] = Value::from(header);
            assert!(pack(&serde_json::to_vec(&v).unwrap()).is_err(), "{header}");
        }
    }
}
