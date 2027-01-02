//! Army of Ruin `campaign.mlk` and `campaign.bak`: a gzip stream with every byte taken from 0x1E.
//! Inside is JSON with a byte order mark.

fn turn(data: &[u8]) -> Vec<u8> {
    data.iter().map(|b| 0x1Eu8.wrapping_sub(*b)).collect()
}

/// Returns the gzip stream, which the next layer unpacks.
pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    // 1F 8B 08 with no flags, once turned.
    (data.len() > 18 && data[..4] == [0xFF, 0x93, 0x16, 0x1E]).then(|| turn(data))
}

pub fn pack(gzip: &[u8]) -> Vec<u8> {
    turn(gzip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{decode, encode, Content, Layer};

    fn sample() -> Vec<u8> {
        let mut json = b"\xEF\xBB\xBF".to_vec();
        json.extend(br#"{"version":46,"selectedSlot":0,"slots":[{"slotIndex":0,"unlocks":{"items":[{"item":"WeaponOrbit"}]},"skills":{"levels":[0,2]},"money":{"Value":1200}}]}"#);
        pack(&crate::fmt::zlib::gzip(&json, 6))
    }

    #[test]
    fn money_survives_a_round_trip() {
        let file = sample();
        let mut d = decode(&file);
        assert!(matches!(d.layers.first(), Some(Layer::ArmyOfRuin)), "{:?}", d.layers);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), file);
        let Content::Json { value, .. } = &mut d.content else { panic!("not JSON") };
        *value.pointer_mut("/slots/0/money/Value").unwrap() = 5000.into();
        let out = encode(&d.layers, &d.content).unwrap();
        let back = crate::fmt::zlib::ungzip_up_to(&open(&out).unwrap(), 1 << 20).unwrap();
        assert!(back.starts_with(b"\xEF\xBB\xBF{"), "the mark at the start stays");
        assert!(String::from_utf8_lossy(&back).contains("\"money\":{\"Value\":5000}"));
    }

    #[test]
    fn other_files_are_left_alone() {
        assert!(open(&crate::fmt::zlib::gzip(b"{}", 6)).is_none());
        assert!(open(&[0xFF, 0x93, 0x16, 0x1E]).is_none());
    }
}
