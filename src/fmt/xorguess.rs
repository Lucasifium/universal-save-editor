//! Finds a repeating XOR key the editor doesn't know. Many small games "encrypt" their JSON or
//! XML by XORing it with a short phrase over and over. With enough text, each key byte can be
//! worked out on its own from how often characters turn up. A key only counts when the whole
//! file then reads as JSON or XML, so other files are never taken for one of these.

/// Longest key looked for.
const MAX_KEY: usize = 64;
/// Characters each key byte needs to be judged by.
const MIN_PER_BYTE: usize = 10;
const SAMPLE: usize = 32 << 10;

/// How the file was XORed: by byte, or by character before the text was written as UTF-8 (as
/// C# string code does; it only differs when the text has characters beyond ASCII).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: Vec<u8>,
    pub chars: bool,
}

impl Key {
    pub fn apply(&self, d: &[u8]) -> Result<Vec<u8>, String> {
        let key = self.key.iter().cycle();
        if !self.chars {
            return Ok(d.iter().zip(key).map(|(b, k)| b ^ k).collect());
        }
        let text = std::str::from_utf8(d).map_err(|e| e.to_string())?;
        let units: Vec<u16> = text.encode_utf16().zip(key).map(|(u, k)| u ^ u16::from(*k)).collect();
        String::from_utf16(&units).map(String::into_bytes).map_err(|_| problem!(Repack, "a character can't be written with this file's key").into())
    }

    pub fn describe(&self) -> String {
        match std::str::from_utf8(&self.key) {
            Ok(k) if k.chars().all(|c| !c.is_control()) => format!("\u{201C}{k}\u{201D}"),
            _ => self.key.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
        }
    }
}

/// How much a character belongs in JSON or XML text.
fn weight(c: u8) -> i32 {
    match c {
        b' ' | b'"' | b'e' | b'a' | b't' | b'0' => 9,
        b'i' | b'n' | b'o' | b'r' | b's' | b'l' | b',' | b':' | b'1' => 8,
        b'a'..=b'z' | b'2'..=b'9' => 6,
        b'{' | b'}' | b'[' | b']' | b'.' | b'_' | b'<' | b'>' | b'/' | b'\n' | b'=' => 4,
        b'A'..=b'Z' | b'-' | b'\r' | b'\t' => 3,
        0x20..=0x7E => 0,
        0x80..=0xFF => -4,
        _ => -60,
    }
}

/// Guesses kept for each key byte: with little text the right one isn't always the first.
const GUESSES: usize = 4;

/// The Walsh-Hadamard transform. Twice gives the values back, times 256.
fn hadamard(v: &mut [i64; 256]) {
    let mut half = 128;
    while half > 0 {
        for block in v.chunks_exact_mut(2 * half) {
            let (a, b) = block.split_at_mut(half);
            for (x, y) in a.iter_mut().zip(b) {
                (*x, *y) = (*x + *y, *x - *y);
            }
        }
        half /= 2;
    }
}

/// The likeliest bytes for each place of a key of `len` bytes, best first, with how text-like the
/// sample is under the best ones, per character. `weights` are the transformed character weights.
fn best_key(sample: &[u16], len: usize, weights: &[i64; 256]) -> Option<(f64, Vec<Vec<u8>>)> {
    let mut key = Vec::with_capacity(len);
    let mut total = 0i64;
    for col in 0..len {
        let mut counts = [0i64; 256];
        for &s in sample[col..].iter().step_by(len) {
            if s < 256 {
                counts[usize::from(s)] += 1;
            }
        }
        // The score of byte k is the sum of counts[b] * weights[b ^ k] over all b: a product once
        // both are transformed.
        hadamard(&mut counts);
        for (c, w) in counts.iter_mut().zip(weights) {
            *c *= w;
        }
        hadamard(&mut counts);
        let mut ranked: Vec<(i64, u8)> = counts.iter().zip(0..=255u8).map(|(&s, k)| (s / 256, k)).collect();
        let order = |&(s, k): &(i64, u8)| (std::cmp::Reverse(s), k);
        ranked.select_nth_unstable_by_key(GUESSES, order);
        ranked[..GUESSES].sort_unstable_by_key(order);
        if ranked[0].0 <= 0 {
            return None;
        }
        total += ranked[0].0;
        key.push(ranked[..GUESSES].iter().filter(|r| r.0 > 0).map(|r| r.1).collect());
    }
    Some((total as f64 / sample.len() as f64, key))
}

/// The key and the text under it, when `readable` accepts the whole of that text.
pub fn open(d: &[u8], readable: impl Fn(&str) -> bool) -> Option<(Key, Vec<u8>)> {
    if d.len() < 2 * MIN_PER_BYTE || d.len() > 64 << 20 {
        return None;
    }
    // Text as characters, anything else as bytes. A cut-off character at the end of the sample
    // doesn't matter: the whole file is read again below.
    let text = std::str::from_utf8(d).ok();
    let chars = text.is_some() && !d.is_ascii();
    let sample: Vec<u16> = match text {
        Some(t) => t.encode_utf16().take(SAMPLE).collect(),
        None => d.iter().take(SAMPLE).map(|&b| b.into()).collect(),
    };
    let mut weights = [0i64; 256];
    for (c, w) in weights.iter_mut().enumerate() {
        *w = weight(c as u8).into();
    }
    hadamard(&mut weights);
    // Nearly all one byte: empty space in a binary file, not text.
    let mut counts = [0usize; 256];
    for &s in &sample {
        counts[usize::from(s as u8)] += 1;
    }
    if counts.iter().any(|&c| c > sample.len() * 3 / 4) {
        return None;
    }
    // Text gone through a short key still repeats bytes far more often than chance; data that
    // is packed or properly encrypted doesn't, and is left alone here.
    let coincidence = |len: usize| {
        let (mut same, mut all) = (0usize, 0usize);
        for (a, b) in sample.iter().zip(&sample[len..]).take(8192) {
            same += usize::from(a == b);
            all += 1;
        }
        same as f64 / all.max(1) as f64
    };
    let mut found: Vec<(f64, Vec<Vec<u8>>)> = (2..=MAX_KEY.min(sample.len() / MIN_PER_BYTE))
        .filter(|&len| coincidence(len) > 0.025)
        .filter_map(|len| best_key(&sample, len, &weights))
        .filter(|(score, key)| *score > 4.0 && key.iter().any(|k| k[0] != key[0][0]))
        .collect();
    // The best first; among multiples of the same key, the shortest.
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let top = found.first()?.0;
    found.retain(|f| f.0 > top * 0.85);
    found.sort_by_key(|f| f.1.len());
    let small = d.len() <= 16 << 10;
    found.into_iter().take(12).find_map(|(_, guesses)| {
        let first: Vec<u8> = guesses.iter().map(|g| g[0]).collect();
        let attempt = |key: &[u8]| {
            // "abcabc" is "abc".
            let period = (1..=key.len()).find(|p| key.len() % p == 0 && key.chunks(*p).all(|c| c == &key[..*p])).unwrap_or(key.len());
            let key = Key { key: key[..period].to_vec(), chars };
            let plain = key.apply(d).ok()?;
            let ok = readable(std::str::from_utf8(&plain).ok()?.trim()) && key.apply(&plain).is_ok_and(|back| back == d);
            ok.then_some((key, plain))
        };
        if let Some(hit) = attempt(&first) {
            return Some(hit);
        }
        if !small || first.len() > 32 {
            return None;
        }
        // One or two bytes that came second or later.
        let swaps: Vec<(usize, u8)> = guesses.iter().enumerate().flat_map(|(i, g)| g[1..].iter().map(move |&k| (i, k))).collect();
        let with = |s: &[(usize, u8)]| {
            let mut key = first.clone();
            s.iter().for_each(|&(i, k)| key[i] = k);
            attempt(&key)
        };
        swaps.iter().find_map(|&a| with(&[a])).or_else(|| {
            let pairs = swaps.iter().enumerate().flat_map(|(n, &a)| swaps[n + 1..].iter().filter(move |b| b.0 != a.0).map(move |&b| [a, b]));
            pairs.take(1000).find_map(|p| with(&p))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(t: &str) -> bool {
        crate::formats::parse_json(t).is_some()
    }

    #[test]
    fn scores_match_adding_up_the_weights() {
        let sample: Vec<u16> = (0..4000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 21) as u16 % 200).collect();
        let mut weights: [i64; 256] = std::array::from_fn(|c| weight(c as u8).into());
        let mut score: Vec<(i64, u8)> = (0..=255u8).map(|k| (sample.iter().map(|&s| weights[usize::from(s as u8 ^ k)]).sum(), k)).collect();
        score.sort_by_key(|&(s, k)| (std::cmp::Reverse(s), k));
        let best: Vec<u8> = score[..GUESSES].iter().filter(|r| r.0 > 0).map(|r| r.1).collect();
        hadamard(&mut weights);
        match best_key(&sample, 1, &weights) {
            Some((per_character, key)) => assert_eq!((per_character, key), (score[0].0 as f64 / 4000.0, vec![best])),
            None => assert!(score[0].0 <= 0),
        }
        // Text gives scores above zero.
        let text: Vec<u16> = "{\"coins\": 1250, \"name\": \"Ash\"}".repeat(9).bytes().map(|b| u16::from(b ^ 0x5A)).collect();
        assert_eq!(best_key(&text, 1, &weights).unwrap().1[0][0], 0x5A);
    }

    #[test]
    fn finds_the_key_of_a_small_save() {
        let plain = r#"{"playerName":"Ash","coins":1250,"health":87.5,"unlocked":["sword","bow"],"position":{"x":12.5,"y":-3.25},"lastTown":"Harbor","quests":[{"name":"Find the key","done":true},{"name":"Light the lamp","done":false}]}"#;
        for word in ["word", "abc", "s3cretKey!"] {
            let k = Key { key: word.into(), chars: false };
            let (found, text) = open(&k.apply(plain.as_bytes()).unwrap(), json).unwrap_or_else(|| panic!("{word}"));
            assert_eq!((found, text), (k, plain.as_bytes().to_vec()));
        }
    }

    #[test]
    fn characters_beyond_ascii() {
        let plain = r#"{"name":"Zoë","town":"Café Größe","coins":1250,"items":["rope","lamp","rope"],"day":12}"#;
        let k = Key { key: b"word".to_vec(), chars: true };
        let file = k.apply(plain.as_bytes()).unwrap();
        assert_eq!(open(&file, json), Some((k, plain.as_bytes().to_vec())));
    }

    #[test]
    fn other_files_are_left_alone() {
        let noise: Vec<u8> = (0..5000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        assert_eq!(open(&noise, json), None);
        assert_eq!(open(&[0; 4000], json), None);
        assert_eq!(open("Just some notes about the game, nothing more to see here. ".repeat(20).as_bytes(), json), None);
    }
}
