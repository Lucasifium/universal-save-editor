//! SIGNALIS `cargo0.png` to `cargo2.png`: the save is a JSON text in the picture of a cargo label.
//! Every bit of the text is a step of 10 in one colour value, red, green and blue in turn, from
//! the bottom row up. The first 32 pixels hold the length in bits in their blue values.
//!
//! The way the text is kept in the picture is from Signalis-Save-Utility (thoricelli, MIT). The
//! picture itself isn't needed: it has few colours, so what each pixel was before is told from
//! what it is now, and `signalis_marks.bin` settles the few that could have been two.
//!
//! The text keeps each kind of value as two lists, names and values (`intKeys` and `ints`).
//! A thing in the bag is a number by its id, the same with `store_` in front in the storage box.

use super::jsondoc::{Builder, Field};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "SIGNALIS save";

const WIDTH: usize = 512;
const HEIGHT: usize = 1024;
const PIXELS: usize = WIDTH * HEIGHT;
/// The pixels that hold the length.
const HEAD: usize = 32;
const MOST_BYTES: usize = (PIXELS - HEAD) * 3 / 8;
/// CRC-32 of the picture without a save in it, three bytes a pixel, from the bottom row up.
const PICTURE: u32 = 0xB4C1_C791;
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

type Colour = [u8; 3];

/// The colours of the picture.
const COLOURS: &[u32] = &[
    0x010309, 0x01030D, 0x01050F, 0x010713, 0x010913, 0x010916, 0x010B17, 0x010D1B, 0x010E1D, 0x011220, 0x01A3B9, 0x021625, 0x031A29, 0x040E1B,
    0x051E2C, 0x06060D, 0x061220, 0x07090F, 0x070B14, 0x070D17, 0x070D19, 0x080912, 0x082230, 0x090F19, 0x091421, 0x0A111C, 0x0B0D14, 0x0B1927,
    0x0B1E2C, 0x0B2634, 0x0C0610, 0x0E131D, 0x0E151F, 0x0E2937, 0x100E1C, 0x101722, 0x10222F, 0x102633, 0x110914, 0x111826, 0x111E2C, 0x121B29,
    0x131217, 0x131319, 0x13151A, 0x131B23, 0x15111F, 0x151319, 0x15161B, 0x152D3C, 0x15700B, 0x16171E, 0x171725, 0x17191E, 0x171A21, 0x171D23,
    0x171D25, 0x172532, 0x180D1A, 0x191A29, 0x191B22, 0x19810D, 0x1A1B1F, 0x1A1D22, 0x1A1D26, 0x1A1E2B, 0x1A2937, 0x1B0913, 0x1B222E, 0x1B2632,
    0x1C2129, 0x1C2935, 0x1D1E22, 0x1D1F26, 0x1E2227, 0x1F1827, 0x1F232A, 0x1F232D, 0x1F252B, 0x1F252E, 0x1F2731, 0x1F2933, 0x1F2935, 0x1F2B35,
    0x1F2B37, 0x1F2D38, 0x1F2F3B, 0x20313D, 0x21292F, 0x21333F, 0x222329, 0x233541, 0x24272E, 0x25292F, 0x261927, 0x272B31, 0x281D2B, 0x290B17,
    0x292532, 0x292E35, 0x2B323A, 0x321C29, 0x333942, 0x343E47, 0x3B3038, 0x410B1C, 0x481E28, 0x545356, 0x6D5557, 0x6E121D, 0x7E7879, 0x9F9D9E,
    0xB4B3B3, 0xB58F7F, 0xD0B8A3, 0xD3D3D4, 0xDBC4AE, 0xDFDFE0, 0xDFE1E1, 0xE3251D, 0xFFFFFF,
];

/// Colours that look like one of the above once a bit is on them, by their number in the marks.
const MARKED: [Colour; 7] = [[253, 255, 255], [251, 255, 255], [245, 245, 245], [235, 235, 235], [13, 16, 23], [31, 17, 31], [21, 40, 54]];

fn marks() -> &'static [u8] {
    static MARKS: OnceLock<Vec<u8>> = OnceLock::new();
    MARKS.get_or_init(|| {
        let mut out = vec![];
        // Built in, so it unpacks; anything else would fail the check of the picture.
        let _ = flate2::read::ZlibDecoder::new(&include_bytes!("signalis_marks.bin")[..]).read_to_end(&mut out);
        out.resize(PIXELS, 0);
        out
    })
}

/// A colour value with a bit on it.
fn raised(v: u8) -> u8 {
    if v == 255 { 245 } else { v.saturating_add(10) }
}

/// What each colour that can be seen was before.
fn seen() -> &'static HashMap<Colour, Colour> {
    static SEEN: OnceLock<HashMap<Colour, Colour>> = OnceLock::new();
    SEEN.get_or_init(|| {
        let mut m = HashMap::new();
        for c in COLOURS {
            let [_, r, g, b] = c.to_be_bytes();
            let base = [r, g, b];
            for bits in 0..8 {
                let now = std::array::from_fn(|i| if bits >> i & 1 == 1 { raised(base[i]) } else { base[i] });
                m.insert(now, base);
            }
        }
        m
    })
}

/// The picture's pixels as they were without a save, from the ones it has now.
fn without_save(now: &[Colour]) -> Option<Vec<Colour>> {
    let of = |(c, m): (&Colour, &u8)| if *m == 0 { seen().get(c).copied() } else { MARKED.get(usize::from(*m) - 1).copied() };
    now.iter().zip(marks()).map(of).collect()
}

fn chunks(png: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    let mut rest = png.strip_prefix(SIGNATURE)?;
    let mut out = vec![];
    while !rest.is_empty() {
        let len = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let end = len.checked_add(12)?;
        out.push((rest.get(4..8)?, rest.get(8..8 + len)?));
        rest = rest.get(end..)?;
    }
    Some(out)
}

/// 512 by 1024 pixels of red, green, blue and alpha, eight bits each, not interlaced.
fn header() -> Vec<u8> {
    [&(WIDTH as u32).to_be_bytes()[..], &(HEIGHT as u32).to_be_bytes(), &[8, 6, 0, 0, 0]].concat()
}

/// The rows of the picture from the top, four bytes a pixel.
fn pixels(png: &[u8]) -> Option<Vec<u8>> {
    let chunks = chunks(png)?;
    if chunks.first()? != &(&b"IHDR"[..], &header()[..]) {
        return None;
    }
    let packed: Vec<u8> = chunks.iter().filter(|c| c.0 == b"IDAT").flat_map(|c| c.1).copied().collect();
    let row = WIDTH * 4;
    let mut lines = vec![];
    flate2::read::ZlibDecoder::new(&packed[..]).take(((row + 1) * HEIGHT + 1) as u64).read_to_end(&mut lines).ok()?;
    if lines.len() != (row + 1) * HEIGHT {
        return None;
    }
    let mut out = vec![0u8; row * HEIGHT];
    for (y, line) in lines.chunks(row + 1).enumerate() {
        for x in 0..row {
            let left = if x >= 4 { out[y * row + x - 4] } else { 0 };
            let up = if y > 0 { out[(y - 1) * row + x] } else { 0 };
            let corner = if x >= 4 && y > 0 { out[(y - 1) * row + x - 4] } else { 0 };
            let guess = match line[0] {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => {
                    let p = i16::from(left) + i16::from(up) - i16::from(corner);
                    let far = |v: u8| (p - i16::from(v)).abs();
                    if far(left) <= far(up) && far(left) <= far(corner) {
                        left
                    } else if far(up) <= far(corner) {
                        up
                    } else {
                        corner
                    }
                }
                _ => return None,
            };
            out[y * row + x] = line[x + 1].wrapping_add(guess);
        }
    }
    Some(out)
}

/// Where the pixel `i`, counted from the bottom row up, starts in the rows from the top.
fn at(i: usize) -> usize {
    ((HEIGHT - 1 - i / WIDTH) * WIDTH + i % WIDTH) * 4
}

/// A picture with its save taken out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    png: Arc<Vec<u8>>,
    text: Arc<Vec<u8>>,
    picture: Arc<Vec<Colour>>,
}

pub fn open(d: &[u8]) -> Option<(Label, Vec<u8>)> {
    open_label(d, Some(PICTURE))
}

fn open_label(d: &[u8], picture: Option<u32>) -> Option<(Label, Vec<u8>)> {
    if !d.starts_with(SIGNATURE) || d.get(16..29) != Some(&header()[..]) {
        return None;
    }
    let rows = pixels(d)?;
    let now: Vec<Colour> = (0..PIXELS).map(|i| [rows[at(i)], rows[at(i) + 1], rows[at(i) + 2]]).collect();
    let was = without_save(&now)?;
    if picture.is_some_and(|sum| super::crc32(was.as_flattened()) != sum) {
        return None;
    }
    let bits = (0..HEAD).fold(0usize, |n, i| n | usize::from(now[i][2] != was[i][2]) << i);
    if bits % 8 != 0 || bits / 8 > MOST_BYTES || bits == 0 {
        return None;
    }
    let mut text = vec![0u8; bits / 8];
    let steps = now[HEAD..].iter().flatten().zip(was[HEAD..].iter().flatten());
    for (n, (a, b)) in steps.take(bits).enumerate() {
        text[n / 8] |= u8::from(a != b) << (n % 8);
    }
    if text.first() != Some(&b'{') {
        return None;
    }
    let label = Label { png: Arc::new(d.to_vec()), text: Arc::new(text.clone()), picture: Arc::new(was) };
    Some((label, text))
}

fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let from = out.len();
    out.extend(kind);
    out.extend(data);
    let sum = super::crc32(&out[from..]);
    out.extend(sum.to_be_bytes());
}

pub fn pack(text: &[u8], label: &Label) -> Result<Vec<u8>, String> {
    if text == label.text.as_slice() {
        return Ok(label.png.to_vec());
    }
    if text.len() > MOST_BYTES {
        return Err(problem!(WontFit, "the save no longer fits in the picture").into());
    }
    let broken = || "the picture can't be read again".to_string();
    let mut rows = pixels(&label.png).ok_or_else(broken)?;
    let bits = text.len() * 8;
    for (i, was) in label.picture.iter().enumerate() {
        for c in 0..3 {
            let on = if i < HEAD {
                c == 2 && bits >> i & 1 == 1
            } else {
                let n = (i - HEAD) * 3 + c;
                n < bits && text[n / 8] >> (n % 8) & 1 == 1
            };
            rows[at(i) + c] = if on { raised(was[c]) } else { was[c] };
        }
    }
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    for row in rows.chunks(WIDTH * 4) {
        z.write_all(&[0]).and_then(|()| z.write_all(row)).map_err(|e| e.to_string())?;
    }
    let data = z.finish().map_err(|e| e.to_string())?;
    let mut out = SIGNATURE.to_vec();
    let mut put = false;
    for (kind, old) in chunks(&label.png).ok_or_else(broken)? {
        if kind != b"IDAT" {
            chunk(&mut out, kind, old);
        } else if !std::mem::replace(&mut put, true) {
            chunk(&mut out, kind, &data);
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ the text

/// Id, name, and the most that can be carried.
const SUPPLIES: [(&str, &str, i64); 6] = [
    ("Health25", "Repair Patch", 8),
    ("Health50", "Repair Spray", 6),
    ("HealthFast", "Repair Spray+", 6),
    ("Injector", "Autoinjector", 3),
    ("Taser", "Disposable Stun Prod", 4),
    ("SignalFlare", "Thermite Flare", 3),
];
const AMMO: [(&str, &str); 7] = [
    ("PistolAmmo", "10mm Ammo"),
    ("RevolverAmmo", "12mm Ammo"),
    ("SmgAmmo", "8mm Ammo"),
    ("ShotgunAmmo", "Shotgun Rounds"),
    ("RifleAmmo", "Nitro Express Ammo"),
    ("FlakGunAmmo", "Grenade Shells"),
    ("FlareGunAmmo", "Signal Flare Shells"),
];
/// Weapons with the size of the magazine. The save has 1 for an empty one.
const WEAPONS: [(&str, &str, i64); 5] = [("Pistol", "Pistol", 10), ("Revolver", "Revolver", 6), ("Shotgun", "Shotgun", 5), ("SMG", "Submachine Gun", 30), ("FlareGun", "Flare Gun", 1)];
const STORED: i64 = 99;
const HEALTH: i64 = 100;
const CARRIED: &str = tx("Carried weapons");
/// Where the tree lists what is carried and stored.
pub const SUPPLY: &str = "Supplies";
const REST: &str = tx("Other values");

pub fn looks(text: &str) -> bool {
    text.starts_with("{\"slotID\":") && text.contains("\"intKeys\":[")
}

pub fn parse(text: &str) -> Option<TreeDoc> {
    let mut b = Builder::new(text)?;
    let keys: HashMap<String, usize> = b.file.get("intKeys")?.as_array()?.iter().enumerate().filter_map(|(i, k)| Some((k.as_str()?.to_string(), i))).collect();
    if b.file.get("ints")?.as_array()?.len() != keys.len() {
        return None;
    }
    let place = |id: &str| keys.get(id).map(|i| format!("/ints/{i}"));
    let mut covered = HashSet::new();
    let whole = |b: &mut Builder, path: &[&str], id: &str, lo: i64, hi: i64| {
        if let Some(at) = place(id) {
            b.int(path, &at, lo, hi);
        }
    };
    whole(&mut b, &["Elster", "Health"], "HP", 1, HEALTH);
    for (id, name, size) in WEAPONS {
        for (id, group) in [(id.to_string(), CARRIED), (format!("store_{id}"), "Stored weapons")] {
            let Some(at) = place(&id) else { continue };
            if let Some(n) = b.num(&at).filter(|n| *n >= 1) {
                b.made(&[SUPPLY, group, name], n - 1, Field::Int(0, size.max(n - 1)), format!("weapon {id}"));
                covered.insert(at);
            }
        }
    }
    // What isn't carried would need a free place in the bag, so only counts are changed there.
    let all = SUPPLIES.into_iter().chain(AMMO.into_iter().map(|(id, name)| (id, name, STORED)));
    for (id, name, most) in all {
        let have = place(id).and_then(|at| b.num(&at)).unwrap_or(0);
        if have > 0 {
            whole(&mut b, &[SUPPLY, "Bag", name], id, 1, most);
        }
        let stored = format!("store_{id}");
        if place(&stored).is_some() {
            whole(&mut b, &[SUPPLY, "Storage", name], &stored, 0, STORED);
        } else {
            b.made(&[SUPPLY, "Storage", name], 0, Field::Int(0, STORED), format!("new {stored}"));
        }
    }
    let shot = b.file.get("stringKeys").and_then(Value::as_array).and_then(|k| k.iter().position(|k| k == "Screenshot")).map(|i| format!("/strings/{i}"));
    b.rest(REST, |p| covered.contains(p) || p.split('/').nth(1).is_some_and(|list| list.to_lowercase().ends_with("keys")) || shot.as_deref() == Some(p));
    Some(b.finish(KIND, Some(post), None).with_advanced(vec![REST.into()]))
}

fn post(file: &mut Value, view: &Value, tags: &HashSet<&str>) -> Result<(), String> {
    const GONE: &str = "This value isn't in the save any more";
    // In a fixed order, so that the same edits always give the same file.
    let mut tags: Vec<&str> = tags.iter().copied().collect();
    tags.sort_unstable();
    for tag in tags {
        let (what, id) = tag.split_once(' ').ok_or(GONE)?;
        let (stored, plain) = id.strip_prefix("store_").map_or((false, id), |p| (true, p));
        let name = if what == "weapon" { WEAPONS.iter().find(|w| w.0 == plain).map(|w| w.1) } else { SUPPLIES.iter().map(|s| (s.0, s.1)).chain(AMMO).find(|s| s.0 == plain).map(|s| s.1) };
        let group = match (what, stored) {
            ("weapon", false) => CARRIED,
            ("weapon", true) => "Stored weapons",
            _ => "Storage",
        };
        let n = name.and_then(|name| view.get(SUPPLY)?.get(group)?.get(name)?.as_i64()).ok_or(GONE)?;
        let known = file.get("intKeys").and_then(Value::as_array).and_then(|k| k.iter().position(|k| k == id));
        match known {
            Some(i) => *file.pointer_mut(&format!("/ints/{i}")).ok_or(GONE)? = Value::from(if what == "weapon" { n + 1 } else { n }),
            None if n > 0 => {
                for (list, v) in [("intKeys", Value::from(id)), ("ints", Value::from(n))] {
                    file.get_mut(list).and_then(Value::as_array_mut).ok_or(GONE)?.push(v);
                }
            }
            None => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"{"slotID":-1,"ints":[60,11,7,20],"intKeys":["HP","Pistol","store_Health25","PistolAmmo"],"strings":["x"],"stringKeys":["Screenshot"]}"#;

    /// A label of this size with colours the picture has, and nothing in it.
    fn blank() -> (Vec<u8>, Vec<Colour>) {
        let colours: Vec<Colour> = COLOURS.iter().map(|c| { let [_, r, g, b] = c.to_be_bytes(); [r, g, b] }).collect();
        let was: Vec<Colour> = marks().iter().enumerate().map(|(i, m)| if *m == 0 { colours[i % colours.len()] } else { MARKED[usize::from(*m) - 1] }).collect();
        let mut rows = vec![255u8; PIXELS * 4];
        was.iter().enumerate().for_each(|(i, c)| rows[at(i)..at(i) + 3].copy_from_slice(c));
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
        rows.chunks(WIDTH * 4).for_each(|r| { z.write_all(&[0]).unwrap(); z.write_all(r).unwrap() });
        let mut png = SIGNATURE.to_vec();
        chunk(&mut png, b"IHDR", &header());
        chunk(&mut png, b"IDAT", &z.finish().unwrap());
        chunk(&mut png, b"IEND", &[]);
        (png, was)
    }

    fn label() -> Vec<u8> {
        let (png, was) = blank();
        assert!(open_label(&png, None).is_none(), "no save in it");
        pack(TEXT.as_bytes(), &Label { png: Arc::new(png), text: Arc::default(), picture: Arc::new(was) }).unwrap()
    }

    #[test]
    fn the_text_is_read_from_the_picture_and_put_back() {
        assert_eq!(marks().iter().filter(|m| **m > 0).count(), 8293);
        let png = label();
        assert!(open(&png).is_none(), "another picture");
        let (l, text) = open_label(&png, None).unwrap();
        assert_eq!(text, TEXT.as_bytes());
        assert_eq!(pack(&text, &l).unwrap(), png);
        let longer = format!("{TEXT}{}", " ".repeat(5000));
        let bigger = pack(longer.as_bytes(), &l).unwrap();
        let (l, back) = open_label(&bigger, None).unwrap();
        assert_eq!(back, longer.as_bytes());
        // Shorter again: nothing of the longer text is left.
        assert_eq!(pack(TEXT.as_bytes(), &l).unwrap(), png);
        assert!(pack(&vec![b' '; MOST_BYTES + 1], &l).is_err());
    }

    #[test]
    fn supplies_and_rounds_are_changed() {
        assert!(looks(TEXT));
        let mut t = parse(TEXT).unwrap();
        assert_eq!(t.view[SUPPLY]["Carried weapons"]["Pistol"], 10);
        assert!(t.set("/Supplies/Carried weapons/Pistol", 11.into()).is_err());
        t.set("/Supplies/Carried weapons/Pistol", 4.into()).unwrap();
        t.set("/Elster/Health", 100.into()).unwrap();
        t.set("/Supplies/Storage/Repair Patch", 9.into()).unwrap();
        t.set("/Supplies/Storage/Autoinjector", 2.into()).unwrap();
        assert!(t.view[SUPPLY]["Bag"].get("Repair Patch").is_none());
        let out = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        assert_eq!(out, TEXT.replace("[60,11,7,20]", "[100,5,9,20,2]").replace("\"PistolAmmo\"]", "\"PistolAmmo\",\"store_Injector\"]"));
        assert_eq!(parse(&out).unwrap().view[SUPPLY]["Storage"], t.view[SUPPLY]["Storage"]);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("cargo0.json", TEXT.as_bytes(), 300);
    }
}
