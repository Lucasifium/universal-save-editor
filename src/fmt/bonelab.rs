//! BONELAB `slot_N.save.json`: plain JSON whose `unlocks` and `progression` are JSON again,
//! under AES-256-CBC with a fixed key and written as base64. Key and IV as published by
//! bonelab-save-editor (Animakura). Both parts are shown opened, in place.

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;

const KEY: &[u8; 32] = b"oursavebythiskeyhiddenpleasewait";
const IV: &[u8; 16] = b"itsnotverysecure";
const PARTS: [&str; 2] = ["unlocks", "progression"];

fn decrypt(text: &str) -> Option<String> {
    let raw = STANDARD.decode(text).ok()?;
    let plain = cbc::Decryptor::<aes::Aes256>::new(KEY.into(), IV.into()).decrypt_padded_vec_mut::<Pkcs7>(&raw).ok()?;
    String::from_utf8(plain).ok()
}

fn encrypt(plain: &str) -> String {
    STANDARD.encode(cbc::Encryptor::<aes::Aes256>::new(KEY.into(), IV.into()).encrypt_padded_vec_mut::<Pkcs7>(plain.as_bytes()))
}

fn read(data: &[u8]) -> Option<(&str, Value)> {
    let text = std::str::from_utf8(data).ok()?;
    Some((text, serde_json::from_str(text).ok()?))
}

/// The text of a part and what it holds; `None` for anything but an encrypted JSON object.
fn part(v: &Value, name: &str) -> Option<(String, Value)> {
    let text = decrypt(v.get(name)?.as_str()?)?;
    let inner: Value = serde_json::from_str(&text).ok()?;
    inner.is_object().then_some((text, inner))
}

/// The save with its encrypted parts opened, or `None` when it isn't one.
pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    let has = |name: &str| super::find_bytes(data, name.as_bytes()).is_some();
    if data.len() > 16 << 20 || crate::formats::not_json_start(data) || !has("\"player_settings\"") || !has("\"progression\"") {
        return None;
    }
    let (_, mut v) = read(data)?;
    let mut opened = false;
    for name in PARTS {
        if let Some((_, inner)) = part(&v, name) {
            v[name] = inner;
            opened = true;
        }
    }
    opened.then(|| serde_json::to_vec_pretty(&v).ok())?
}

/// Encrypts the parts again and writes them into `was`, the file as it was opened. Whatever
/// wasn't edited keeps its bytes.
pub fn close(data: &[u8], was: &[u8]) -> Result<Vec<u8>, String> {
    let mut v: Value = serde_json::from_slice(data).map_err(|e| problem!(OtherFile, fmt "not JSON: {e}"))?;
    let (file, old) = read(was).ok_or(problem!(Damaged, "the original save can't be read"))?;
    for name in PARTS {
        let Some((text, _)) = part(&old, name) else { continue };
        let inner = v.get_mut(name).filter(|p| p.is_object()).ok_or_else(|| problem!(Missing, fmt "\"{name}\" is missing"))?;
        *inner = Value::String(encrypt(&super::nested::text_like(Some(&text), inner)?));
    }
    super::nested::text_like(Some(file), &v).map(String::into_bytes)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::formats::{decode_with, encode, Content, Options};
    use serde_json::json;

    const PROGRESS: &str = "{\r\n  \"beat_game\": false,\r\n  \"current_campaign_level\": \"c2534c5a-56a6-40ab-a8ce-23074c657665\",\r\n  \"level_state\": {\r\n    \"Descent\": {\r\n      \"SLZ.Bonelab.completed\": true,\r\n      \"SLZ.Bonelab.final_ammo_delta\": {\r\n        \"light\": 40,\r\n        \"medium\": -3\r\n      }\r\n    }\r\n  }\r\n}";
    const UNLOCKS: &str = "{\r\n  \"unlocks\": {\r\n    \"c1534c5a-d605-4f85-870d-f68848617463\": 3,\r\n    \"Maker.Mod.Spawnable.Thing\": 1\r\n  }\r\n}";

    pub fn save() -> Vec<u8> {
        format!(
            "{{\r\n  \"version\": 16,\r\n  \"name\": null,\r\n  \"player_settings\": {{\r\n    \"player_height\": 178.0\r\n  }},\r\n  \"unlocks\": \"{}\",\r\n  \"progression\": \"{}\"\r\n}}",
            encrypt(UNLOCKS),
            encrypt(PROGRESS)
        )
        .into_bytes()
    }

    #[test]
    fn an_unedited_save_keeps_its_bytes() {
        let raw = save();
        let v: Value = serde_json::from_slice(&open(&raw).unwrap()).unwrap();
        assert_eq!(v["progression"]["level_state"]["Descent"]["SLZ.Bonelab.final_ammo_delta"]["light"], 40);
        assert_eq!(close(&open(&raw).unwrap(), &raw).unwrap(), raw);
        let d = decode_with(&raw, &Options::default());
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
    }

    #[test]
    fn an_edit_changes_only_its_own_text() {
        let raw = save();
        let mut d = decode_with(&raw, &Options::default());
        let Content::Json { value, .. } = &mut d.content else { panic!("opened as {}", d.content.kind()) };
        value["progression"]["level_state"]["Descent"]["SLZ.Bonelab.final_ammo_delta"]["light"] = json!(500);
        value["unlocks"]["unlocks"]["SLZ.BONELAB.Content.Avatar.CharJimmy"] = json!(1);
        let out = encode(&d.layers, &d.content).unwrap();
        let (_, v) = read(&out).unwrap();
        assert_eq!(part(&v, "progression").unwrap().0, PROGRESS.replace("\"light\": 40", "\"light\": 500"));
        assert_eq!(part(&v, "unlocks").unwrap().0, UNLOCKS.replace("Thing\": 1", "Thing\": 1,\r\n    \"SLZ.BONELAB.Content.Avatar.CharJimmy\": 1"));
        assert!(std::str::from_utf8(&out).unwrap().contains("\"player_height\": 178.0\r\n"));
    }

    #[test]
    fn other_files_are_left_alone() {
        for t in ["{}", "[1]", r#"{"player_settings":{},"unlocks":"abc","progression":"****"}"#, r#"{"player_settings":{},"unlocks":{},"progression":{}}"#] {
            assert!(open(t.as_bytes()).is_none(), "{t}");
        }
        // A new slot may lack one of the parts.
        let half = format!(r#"{{"player_settings":{{}},"unlocks":null,"progression":"{}"}}"#, encrypt(PROGRESS));
        assert_eq!(close(&open(half.as_bytes()).unwrap(), half.as_bytes()).unwrap(), half.as_bytes());
        assert!(close(b"{\"unlocks\":null,\"progression\":5}", half.as_bytes()).is_err());
    }
}
