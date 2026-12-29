//! Overcooked! 2 on Steam: a random start value, the JSON (AES-256-CBC) and a CRC-32 of both.
//! The key is made from the player's 17-digit Steam ID and a text of the game's. The method follows
//! WTassoux's OC2SaveDecryption (Apache-2.0, see THIRD_PARTY_NOTICES.md).

use cbc::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use sha1::{Digest, Sha1};

const TEXT: &str = "jjo+Ffqil5bdpo5VG82kLj8Ng1sK7L/rCqFTa39Zkom2/baqf5j9HMmsuCr0ipjYsPrsaNIOESWy7bDDGYWx1eA==";

/// The game's own CRC-32. Its table is made without shifting the odd values, so it's no real CRC.
fn sum(d: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 0 { c >> 1 } else { c ^ 0x58E6_D9AF }));
    d.iter().fold(0xD6EA_F23C, |c: u32, &b| (c >> 8) ^ table[usize::from(c as u8 ^ b)])
}

pub fn looks(d: &[u8]) -> bool {
    d.len() >= 36 && d.len() % 16 == 4 && sum(&d[..d.len() - 4]).to_le_bytes() == d[d.len() - 4..]
}

/// .NET's `PasswordDeriveBytes` with SHA-1 over two rounds: past its first 20 bytes it puts a
/// counter in front of the hash.
fn key(account: u64) -> [u8; 32] {
    let first = Sha1::digest(format!("{account}{TEXT}"));
    let more = Sha1::new().chain_update(b"1").chain_update(first).finalize();
    let mut key = [0; 32];
    key[..20].copy_from_slice(&Sha1::digest(first));
    key[20..].copy_from_slice(&more[..12]);
    key
}

/// The Steam IDs a path names, then `others`, each as the 17-digit one.
pub fn accounts(path: &std::path::Path, others: Vec<u64>) -> Vec<u64> {
    const FIRST: u64 = 76_561_197_960_265_728;
    let named = path.components().filter_map(|c| c.as_os_str().to_str()?.parse().ok()).filter(|n| *n > FIRST);
    named.chain(others.into_iter().map(|n| if n < FIRST { n + FIRST } else { n })).collect()
}

/// The account among `accounts` that opens the save, and what is in it.
pub fn find(d: &[u8], accounts: &[u64]) -> Option<(u64, Vec<u8>)> {
    let (start, body) = d[..d.len() - 4].split_at(16);
    accounts.iter().find_map(|&a| {
        let plain = cbc::Decryptor::<aes::Aes256>::new(&key(a).into(), start.into()).decrypt_padded_vec_mut::<Pkcs7>(body).ok()?;
        plain.starts_with(b"{").then_some((a, plain))
    })
}

pub fn encrypt(plain: &[u8], account: u64, start: [u8; 16]) -> Vec<u8> {
    let mut out = start.to_vec();
    out.extend(cbc::Encryptor::<aes::Aes256>::new(&key(account).into(), &start.into()).encrypt_padded_vec_mut::<Pkcs7>(plain));
    out.extend(sum(&out).to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_with_the_account_of_its_folder() {
        let plain = br#"{"m_Version":1,"m_What":"OC2GSGD","m_Keys":[],"m_Entries":[]}"#;
        let d = encrypt(plain, 76_561_197_960_265_729, [7; 16]);
        assert!(looks(&d) && !looks(&d[1..]));
        let all = accounts(std::path::Path::new("/Overcooked2/76561197960265729/CoopSlot.save"), vec![5]);
        assert_eq!(all, [76_561_197_960_265_729, 76_561_197_960_265_733]);
        assert_eq!(find(&d, &all), Some((all[0], plain.to_vec())));
        assert_eq!(find(&d, &all[1..]), None);
    }
}
