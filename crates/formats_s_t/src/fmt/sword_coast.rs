//! Sword Coast Legends `slot0_<number>`: eight bytes and JSON XORed with a repeating key of 32
//! bytes, which shows in the long runs of a save's text.

const HEAD: [u8; 8] = [1, 1, 0, 0, 0, 0, 0, 0];
const KEY: [u8; 32] = [
    0xBC, 0x84, 0x7F, 0x81, 0x12, 0x0F, 0x0D, 0x69, 0x4D, 0xAB, 0x0B, 0xF1, 0xFB, 0xA4, 0xCE, 0x1D, 0x7D, 0x80, 0x40, 0x17, 0xEC, 0x05, 0xDA, 0x90, 0x5E, 0x49, 0xA5, 0x1B, 0x32, 0x65, 0xC7, 0x07,
];
const START: &[u8] = b"{\"PlayerData\":{";

fn coded(d: &[u8]) -> impl Iterator<Item = u8> + '_ {
    d.iter().zip(KEY.iter().cycle()).map(|(b, k)| b ^ k)
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let body = d.strip_prefix(&HEAD)?;
    (body.len() > START.len() && coded(body).zip(START).all(|(a, b)| a == *b)).then(|| coded(body).collect())
}

pub fn pack(json: &[u8]) -> Vec<u8> {
    HEAD.into_iter().chain(coded(json)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{decode, encode, Content, Layer};

    fn sample() -> Vec<u8> {
        let hero = r#"{"XP":1500,"mHealth":22,"mCustomCreatedData":{"Name":"Player"},"Stats":{"AbilityScores":[{"BaseValue":10},{"BaseValue":11},{"BaseValue":8},{"BaseValue":15},{"BaseValue":17},{"BaseValue":19}]}}"#;
        pack(format!(r#"{{"PlayerData":{{"Inventory":{{"GoldAmount":43612,"EquipmentItems":[]}},"MainPlayer":{hero},"companion_bryn":{hero}}}}}"#).as_bytes())
    }

    #[test]
    fn gold_changes() {
        let file = sample();
        let mut d = decode(&file);
        assert!(matches!(d.layers.as_slice(), [Layer::SwordCoast]), "{:?}", d.layers);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), file);
        let Content::Json { value, .. } = &mut d.content else { panic!("not JSON") };
        *value.pointer_mut("/PlayerData/Inventory/GoldAmount").unwrap() = 5.into();
        let out = encode(&d.layers, &d.content).unwrap();
        assert!(String::from_utf8(open(&out).unwrap()).unwrap().contains("\"GoldAmount\":5,"));
    }

    #[test]
    fn other_files_are_refused() {
        assert!(open(&HEAD).is_none());
        assert!(open(&pack(b"{\"Player\":{\"PlayerData\":1}}")).is_none());
        assert!(open(&[&HEAD[..], START].concat()).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("slot0_1", &sample(), 30);
    }
}
