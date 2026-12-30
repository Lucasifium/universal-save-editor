//! Sandustry saves (`.save`): one line of JSON for the menu (name, time played, resources), then
//! the world as gzip JSON. The resources in the first line follow those in the world.

use serde_json::Value;
use std::io::Read;

const MOST: u64 = 1 << 29;
/// Where each number of the menu line is in the world.
const SAME: [(&str, &str); 6] = [
    ("/resources/gold", "/store/resources/gold"),
    ("/resources/fluxite", "/store/resources/fluxite"),
    ("/resources/artifacts", "/store/resources/artifacts/available"),
    ("/resources/lumlings", "/store/creatures/lumling/available"),
    ("/factoryLevel", "/store/viability/level"),
    ("/productionPoints", "/store/productionPoints"),
];

fn split(d: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = memchr::memchr(b'\n', d.get(..d.len().min(1 << 16))?)?;
    d[at + 1..].starts_with(&[0x1F, 0x8B, 8]).then(|| d.split_at(at + 1))
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let (line, mut rest) = split(d)?;
    let menu: Value = serde_json::from_slice(line).ok()?;
    if menu.get("worldId").is_none() || menu.get("factoryLevel").is_none() {
        return None;
    }
    let mut out = vec![];
    // The end of the stream is checked against its CRC-32 and length.
    let n = flate2::bufread::GzDecoder::new(&mut rest).take(MOST).read_to_end(&mut out).ok()? as u64;
    (n < MOST && rest.is_empty() && out.starts_with(b"{")).then_some(out)
}

pub fn pack(old: &[u8], d: &[u8]) -> Result<Vec<u8>, String> {
    // A file that was not changed stays as the game packed it.
    if open(old).is_some_and(|x| x == d) {
        return Ok(old.to_vec());
    }
    let read = |d: &[u8]| serde_json::from_slice::<Value>(d).map_err(|e| e.to_string());
    let (line, _) = split(old).ok_or("the save is cut off")?;
    let (mut menu, world) = (read(line)?, read(d)?);
    for (to, from) in SAME {
        if let (Some(to), Some(from)) = (menu.pointer_mut(to), world.pointer(from)) {
            *to = from.clone();
        }
    }
    let mut out = menu.to_string().into_bytes();
    out.push(b'\n');
    out.extend(super::zlib::gzip(d, 6));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MENU: &str = r#"{"id":"w","playTime":9110.900000000001,"worldId":"w","factoryLevel":3,"resources":{"gold":5,"fluxite":6,"artifacts":7,"lumlings":0}}"#;

    fn sample() -> Vec<u8> {
        let world = br#"{"store":{"resources":{"gold":5,"fluxite":6,"artifacts":{"available":7,"found":7}},"viability":{"level":3}}}"#;
        [MENU.as_bytes(), b"\n", &super::super::zlib::gzip(world, 9)].concat()
    }

    #[test]
    fn the_menu_line_follows_the_world() {
        let d = sample();
        let world = open(&d).unwrap();
        assert_eq!(pack(&d, &world).unwrap(), d);
        let text = String::from_utf8(world).unwrap().replace("\"gold\":5", "\"gold\":900");
        let out = pack(&d, text.as_bytes()).unwrap();
        assert_eq!(open(&out).unwrap(), text.as_bytes());
        assert!(out.starts_with(MENU.replace("\"gold\":5", "\"gold\":900").as_bytes()));
        for i in 0..d.len() {
            assert!(open(&d[..i]).is_none());
        }
    }
}
