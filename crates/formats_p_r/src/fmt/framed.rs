//! Text saves inside a small frame of the game's own. Each frame is opened as plain JSON or XML
//! and written back around the edited text.
//!
//! - while True: learn(): an MD5 of the rest, then one LZF stream that holds up to three
//!   JSON documents with byte 3 between them: a header, the player (opened) and the quests.
//! - 10tons games (DYSMANTLE): `10tc`, the unpacked and the packed size, a zlib stream of a
//!   `10TONS_CONTAINER`; its first segment is the XML with the player's progress.
//! - Crimsonland: XML with every byte shifted behind a `10TONS_SECRET` header (see `tentons`).
//! - Void Bastards: XML filled up with NUL bytes to a fixed file size.
//! - TerraTech: several JSON documents, one to a line, opened as one JSON array.
//! - Farm Together: JSON whose keys have no quotes.
//! - Bus Simulator 18: an Unreal property list with its CRC-32 at the end.
//! - Adventures of Chris: a .NET BinaryFormatter message that is one text.
//! - Black Skylands: a .NET dictionary whose texts are JSON, opened as one JSON object.
//! - River City Girls 2: a .NET table with one key whose text is JSON.
//! - Gotham Knights: `gKsG`, a CRC-32, then several Unreal property lists behind one header. The
//!   heroes' list is opened as an Unreal save of its own.
//! - Tokyo Xtreme Racer (2025): `CMTA`, an Unreal save and its CRC-32.
//! - NBA 2K Playgrounds 2: the SHA-1 and the size of the Unreal save that follows.
//! - Two Point Hospital and Campus: see `two_point`.
//! - Fight'N Rage: gzip with old bytes left after its end.
//! - Disney Infinity, Mercenaries 2, Neverend, Deep Sky Derelicts, The Force Unleashed II: see the modules named after them.
//! - Rescue Team 4: a CRC-32 (highest bit first, from 0) of the rest, a zlib stream of JSON and a
//!   zero byte.
//! - Grindstone, Caveblazers: see the modules named after them.
//! - Punch Club 2: XOR with a key text over a tree of values (see `gk`).
//! - Switch versions of several Unity games: one text as .NET writes it (its length first), with
//!   zeros up to a fixed file size.
//! - Switch versions of Rogue Legacy and Salt and Sanctuary: a `BLOB` of the game's files.
//! - Inscryption on Switch: JSON that holds the game's files as lists of bytes; the save is opened.
//! - The Rogue Prince of Persia: see `rogue_prince`.
//! - CONSCRIPT: GameMaker's hexadecimal text of a list that holds one text, which is JSON.
//! - InfraSpace: lines with the version, the map and the date, then JSON.
//! - Xenonauts 2: see `xenonauts2`.
//! - Cruis'n Blast: the version as a text, then a text with JSON and zeros up to a fixed file size.
//! - Doraemon Story of Seasons: JSON with its size in front.
//! - Cozy Grove on Switch: a list of the game's settings whose last one is JSON in Base64, with its
//!   size in front and zeros up to a fixed file size.
//! - Minecraft Dungeons on Switch: JSON with the end of a longer, older save left after it.

use super::bytes::{size_at, u32_at};
use super::sums::crc32_msb;
use super::wasteland3::{lzf_compress, lzf_inflate};
use flate2::read::ZlibDecoder;
use md5::{Digest, Md5};
use std::io::Read;
use std::sync::Arc;
use super::zlib::{gzip, unzlib_up_to, zlib};

const MAX_SIZE: usize = 1 << 28;
const PC2_KEY: &[u8] = b"pc2_xor_encrypt_key";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    /// The unpacked bytes in front of the player's JSON and after it.
    LearnTrue(Arc<(Vec<u8>, Vec<u8>)>),
    /// The container's bytes in front of the XML's length field and after the XML.
    TenTons(Arc<(Vec<u8>, Vec<u8>)>),
    TenTonsSecret,
    /// The file size.
    PaddedXml(usize),
    /// Whether the last line ends in a line break.
    JsonLines { newline_at_end: bool },
    BareKeys,
    PunchClub2,
    /// The CRC-32 of everything before it, at the end.
    CrcAtEnd,
    /// Everything in front of the text's length.
    NetText(Arc<Vec<u8>>),
    /// The whole message, so that texts nobody changed stay as they are.
    NetTexts(Arc<Vec<u8>>),
    /// The whole file.
    GothamKnights(Arc<Vec<u8>>),
    /// `CMTA` in front, the CRC-32 of the rest at the end.
    Cmta,
    /// The SHA-1 and the size in front.
    Sha1Size,
    /// The bytes after the end of the gzip stream.
    GzipLeftover(Arc<Vec<u8>>),
    /// The whole file.
    TwoPoint(Arc<Vec<u8>>),
    /// The whole file.
    DisneyInfinity(Arc<Vec<u8>>),
    /// The whole file.
    Mercenaries2(Arc<Vec<u8>>),
    /// The whole file.
    Neverend(Arc<Vec<u8>>),
    /// The whole file.
    DeepSky(Arc<Vec<u8>>),
    /// The whole file.
    LostCastle(Arc<Vec<u8>>),
    /// The whole file.
    ForceUnleashed2(Arc<Vec<u8>>),
    Constance,
    /// The whole file.
    /// The whole file.
    SizeLz4(Arc<Vec<u8>>),
    /// The whole file.
    Plague(Arc<Vec<u8>>),
    /// The whole file.
    Pathless(Arc<Vec<u8>>),
    /// The file size.
    PaddedText(usize),
    /// The version in front of the text, and the file size.
    VersionedText(Arc<Vec<u8>>, usize),
    SizedJson,
    /// Everything up to the JSON's size, and the file size.
    SettingJson(Arc<Vec<u8>>, usize),
    /// The whole file, and where the file that was opened sits in it.
    SwitchBlob { file: Arc<Vec<u8>>, at: usize, len: usize },
    /// The whole file, and where the save's list of bytes sits in it.
    FileList { file: Arc<Vec<u8>>, from: usize, to: usize },
    /// What follows the JSON.
    JsonLeftover(Arc<Vec<u8>>),
    /// The whole file.
    RoguePrince(Arc<Vec<u8>>),
    GameMakerText,
    /// The lines in front.
    InfraSpace(Arc<Vec<u8>>),
    /// What is in front of the packed world and after it.
    Xenonauts2(Arc<(Vec<u8>, Vec<u8>)>),
    /// The whole file.
    Sandustry(Arc<Vec<u8>>),
    /// The whole file.
    CodeVein(Arc<Vec<u8>>),
    Grindstone(Arc<Vec<u8>>),
    Caveblazers(Arc<Vec<u8>>),
    RescueTeam(Arc<Vec<u8>>),
    SeriousSam2,
}

impl Frame {
    pub fn label(&self) -> &'static str {
        match self {
            Frame::LearnTrue(_) => "while True: learn() save (LZF, MD5)",
            Frame::TenTons(_) => "10tons save container (zlib)",
            Frame::TenTonsSecret => "10tons save encoding",
            Frame::PaddedXml(_) => "XML padded to a fixed size",
            Frame::JsonLines { .. } => "One JSON document per line",
            Frame::BareKeys => "JSON with unquoted keys",
            Frame::PunchClub2 => "Punch Club 2 save encryption (XOR)",
            Frame::CrcAtEnd => "CRC-32 at the end (written again)",
            Frame::NetText(_) => "Text in a .NET message",
            Frame::NetTexts(_) => ".NET dictionary of JSON texts",
            Frame::GothamKnights(_) => "Gotham Knights save (CRC-32, written again)",
            Frame::Cmta => "CRC-32 at the end (written again)",
            Frame::Sha1Size => "SHA-1 and size in front (written again)",
            Frame::GzipLeftover(_) => "gzip with old bytes after it",
            Frame::TwoPoint(_) => "Two Point save container (LZ4)",
            Frame::DisneyInfinity(_) => "Disney Infinity save (zlib, checksums written again)",
            Frame::Mercenaries2(_) => "Mercenaries 2 save (zlib, CRC-32 written again)",
            Frame::Neverend(_) => "Neverend save (zlib)",
            Frame::DeepSky(_) => "Deep Sky Derelicts save (gzip)",
            Frame::LostCastle(_) => "Lost Castle save (JSON and more)",
            Frame::ForceUnleashed2(_) => "The Force Unleashed II save (XOR)",
            Frame::Constance => "Constance save (XOR)",
            Frame::SizeLz4(_) => "LZ4",
            Frame::Pathless(_) => "The Pathless save (SHA-1, zlib)",
            Frame::Plague(_) => "Base64 LZF",
            Frame::PaddedText(_) => "Text with its length, padded to a fixed size",
            Frame::VersionedText(..) => "Text with its length, padded to a fixed size",
            Frame::SizedJson => "JSON with its size in front",
            Frame::SettingJson(..) => "Base64 JSON among the game's settings",
            Frame::SwitchBlob { .. } => "Switch save file holding the game's files",
            Frame::JsonLeftover(_) => "JSON with old bytes after it",
            Frame::FileList { .. } => "Switch save file holding the game's files",
            Frame::RoguePrince(_) => "Text in parts, padded to a fixed size",
            Frame::GameMakerText => "GameMaker list of one text",
            Frame::InfraSpace(_) => "InfraSpace header",
            Frame::Xenonauts2(_) => "World packed inside JSON (gzip)",
            Frame::SeriousSam2 => "Serious Sam 2 profile (CRC-32)",
            Frame::RescueTeam(_) => "Rescue Team save (zlib, CRC-32 written again)",
            Frame::Caveblazers(_) => "Caveblazers save (Base64)",
            Frame::Grindstone(_) => "Grindstone save (XOR, LZ4, checksum written again)",
            Frame::CodeVein(_) => "Code Vein save (XOR)",
            Frame::Sandustry(_) => "Sandustry save (gzip)",
        }
    }
}

pub fn open(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    // Its text can fill the length in front of it, and it has a reader of its own.
    if super::counted_texts::looks_picto(d) {
        return None;
    }
    if let Some(found) = switch_blob(d).or_else(|| padded_text(d)) {
        return Some(found);
    }
    match d {
        [4, b'0'..=b'9', b'.', ..] => {
            let (Frame::PaddedText(size), text) = padded_text(d.get(5..)?)? else { return None };
            Some((Frame::VersionedText(Arc::new(d[..5].to_vec()), size + 5), text))
        }
        [_, _, _, _, b'{', b'"', b'm', b'P', b'l', b'a', b'y', b'e', b'r', b'"', ..] => {
            let text = &d[4..];
            (size_at(d, 0)? == text.len() && text.ends_with(b"}") && std::str::from_utf8(text).is_ok()).then(|| (Frame::SizedJson, text.to_vec()))
        }
        [0, _, _, 0, 0, 0, _, 0, _, b'C', b'G', b'_', ..] => setting_json(d),
        [b'{', b'"', b'b', b'o', b'n', b'u', b's', b'_', ..] => json_leftover(d),
        [_, _, _, _, 0x78, 0xDA, ..] if u32_at(d, 0)? == crc32_msb(0, &d[4..]) => {
            let mut json = unzlib_up_to(&d[4..], 1 << 24)?;
            (json.pop()? == 0 && json.starts_with(b"{\n")).then_some((Frame::RescueTeam(Arc::new(d.to_vec())), json))
        }
        [b'0', b'O', b'T', b'I', b'w', b'M', ..] => super::caveblazers::open(d).map(|x| (Frame::Caveblazers(Arc::new(d.to_vec())), x)),
        [2, 0, 0, 0, 0, _, _, _, _, _, _, _, _, ..] | [b'{', b'\n', b' ', b' ', b'"', b'F', b'i', b'l', b'e', b's', b'"', ..] => {
            super::grindstone::open(d).map(|x| (Frame::Grindstone(Arc::new(d.to_vec())), x))
        }
        [4, 0, 0, 0, 0, 0x20, 0, 0, ..] => super::serious_sam2::open(d).map(|x| (Frame::SeriousSam2, x)),
        [b'G', b'V', b'A', b'S', ..] => super::code_vein::open(d).map(|x| (Frame::CodeVein(Arc::new(d.to_vec())), x)),
        [b'{', b'"', b'i', b'd', b'"', ..] => match super::sandustry::open(d) {
            Some(world) => Some((Frame::Sandustry(Arc::new(d.to_vec())), world)),
            None => json_lines(d).or_else(|| bare_keys(d)),
        },
        [b'{', b'"', b'v', b'e', b'r', b's', b'i', b'o', b'n', b'"', b':', ..] => match super::xenonauts2::open(d) {
            Some((front, world, rest)) => Some((Frame::Xenonauts2(Arc::new((front, rest))), world)),
            None => json_lines(d).or_else(|| bare_keys(d)),
        },
        [b'{', b'"', b'_', b'f', b'i', b'l', b'e', b's', ..] => file_list(d),
        [b'1', b'0', b't', b'c', ..] => ten_tons(d),
        [b'2', b'F', b'0', b'1', .., 0] => gamemaker_text(d).map(|x| (Frame::GameMakerText, x)),
        [b'I', b'n', b'f', b'r', b'a', b'S', b'p', b'a', b'c', b'e', b'\n', ..] => {
            let at = d.get(..d.len().min(400))?.windows(2).position(|w| w == b"\n{")? + 1;
            Some((Frame::InfraSpace(Arc::new(d[..at].to_vec())), d[at..].to_vec()))
        }
        [b'1', b'0', b'T', b'O', ..] => Some((Frame::TenTonsSecret, super::tentons::open(d)?)),
        // One or two closing NULs are a terminator, not a block of a fixed size.
        [b'<', b'?', b'x', b'm', b'l', ..] if d.ends_with(&[0; 16]) => {
            let end = text_end(d);
            Some((Frame::PaddedXml(d.len()), d[..end].to_vec()))
        }
        [1, 0, 0, 0, 5, 0, 0, 0, b'G', b'u', b'i', b'd', 0, ..] => {
            let (body, crc) = d.split_last_chunk::<4>()?;
            (crc32(body) == *crc).then(|| (Frame::CrcAtEnd, body.to_vec()))
        }
        [0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, ..] => net_text(d).or_else(|| net_table(d)).or_else(|| net_texts(d)),
        [b'C', b'M', b'T', b'A', b'G', b'V', b'A', b'S', ..] => {
            let (body, crc) = d[4..].split_last_chunk::<4>()?;
            (crc32(body) == *crc).then(|| (Frame::Cmta, body.to_vec()))
        }
        [b'g', b'K', b's', b'G', ..] => gotham(d),
        [b't', b'p', b'c' | b'h', b'l' | b'm' | b'p', ..] => super::two_point::open(d).map(|x| (Frame::TwoPoint(Arc::new(d.to_vec())), x)),
        [0x1F, 0x8B, 8, ..] => gzip_leftover(d),
        [0xE3, 0x7B, 0xCF, 0x18, ..] => super::neverend::open(d).map(|x| (Frame::Neverend(Arc::new(d.to_vec())), x)),
        [0xD0, 0xE4, 0xF0, 0xF0, ..] => super::force_unleashed::open(d).map(|x| (Frame::ForceUnleashed2(Arc::new(d.to_vec())), x)),
        [0x10, 0x53, 0x67, 0x08, 0x02, 0x89, 0x26, 0xB0, ..] => pathless(d).map(|x| (Frame::Pathless(Arc::new(d.to_vec())), x)),
        [_, _, b'Z', b'l', ..] if super::plague::looks(d) => super::plague::open(d).map(|x| (Frame::Plague(Arc::new(d.to_vec())), x)),
        [b'X', b'o', b'r', b'n', ..] => super::constance::open(d).map(|x| (Frame::Constance, x)),
        [b'S', b'D', b'S', b'D', ..] => super::deep_sky::open(d).map(|x| (Frame::DeepSky(Arc::new(d.to_vec())), x)),
        _ if d.len() == super::lenjson::LOST_CASTLE => super::lenjson::open_first(d).map(|x| (Frame::LostCastle(Arc::new(d.to_vec())), x)),
        _ if d.get(64..68) == Some(b"CMP1") => super::disney_infinity::open(d).map(|x| (Frame::DisneyInfinity(Arc::new(d.to_vec())), x)),
        _ if d.len() == super::mercenaries2::SIZE => super::mercenaries2::open(d).map(|x| (Frame::Mercenaries2(Arc::new(d.to_vec())), x)),
        _ if d.get(24..28) == Some(b"GVAS") => sha1_size(d),
        [b'{', ..] => json_lines(d).or_else(|| bare_keys(d)),
        _ if d.len() > PC2_KEY.len() * 4 && d[4..16] == PC2_KEY[4..16] => {
            let plain = xor(d);
            super::gk::looks(&plain).then_some((Frame::PunchClub2, plain))
        }
        _ => super::rogue_prince::open(d).map(|x| (Frame::RoguePrince(Arc::new(d.to_vec())), x)).or_else(|| learn_true(d)).or_else(|| size_lz4(d)),
    }
}

pub fn pack(f: &Frame, d: &[u8]) -> Result<Vec<u8>, String> {
    match f {
        Frame::PaddedText(size) => {
            let mut out = Vec::with_capacity(*size);
            write_seven_bit(d.len(), &mut out);
            out.extend_from_slice(d);
            // At least one zero stays after the text, which is how the file is told apart.
            if out.len() >= *size {
                return Err(problem!(WontFit, "The save no longer fits in its file").into());
            }
            out.resize(*size, 0);
            Ok(out)
        }
        Frame::VersionedText(version, size) => {
            let text = pack(&Frame::PaddedText(size.saturating_sub(version.len())), d)?;
            Ok([&version[..], &text].concat())
        }
        Frame::SizedJson => {
            let size = u32::try_from(d.len()).map_err(|_| problem!(WontFit))?;
            Ok([&size.to_le_bytes()[..], d].concat())
        }
        Frame::SettingJson(front, size) => {
            use base64::Engine;
            let text = base64::engine::general_purpose::STANDARD.encode(d);
            let long = u32::try_from(SETTING_JSON.len() + text.len()).map_err(|_| problem!(WontFit))?;
            let mut out = [&front[..], &long.to_le_bytes(), SETTING_JSON, text.as_bytes()].concat();
            if out.len() > *size {
                return Err(problem!(WontFit, "The save no longer fits in its file").into());
            }
            out.resize(*size, 0);
            Ok(out)
        }
        Frame::SwitchBlob { file, at, len } => {
            if d.len() != *len {
                return Err(problem!(WontFit, "The save no longer fits in its file").into());
            }
            let mut out = file.to_vec();
            out[*at..*at + *len].copy_from_slice(d);
            Ok(out)
        }
        Frame::FileList { file, from, to } => {
            let data = d.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
            Ok([&file[..*from], data.as_bytes(), &file[*to..]].concat())
        }
        Frame::JsonLeftover(left) => Ok([d, &left[..]].concat()),
        Frame::RoguePrince(old) => super::rogue_prince::pack(old, d),
        Frame::GameMakerText => {
            let size = u32::try_from(d.len()).map_err(|_| problem!(WontFit))?;
            let list = [&GAMEMAKER_LIST[..], &size.to_le_bytes(), d].concat();
            let mut out: Vec<u8> = list.iter().flat_map(|b| [b >> 4, b & 15]).map(|n| b"0123456789ABCDEF"[usize::from(n)]).collect();
            out.push(0);
            Ok(out)
        }
        Frame::Xenonauts2(parts) => Ok(super::xenonauts2::pack(parts, d)),
        Frame::SeriousSam2 => Ok(super::serious_sam2::pack(d)),
        Frame::RescueTeam(old) => {
            // A save that was not changed stays as the game packed it.
            if unzlib_up_to(&old[4..], 1 << 24).is_some_and(|x| x.split_last() == Some((&0, d))) {
                return Ok(old.to_vec());
            }
            let packed = zlib(&[d, &[0]].concat(), 9);
            Ok([&crc32_msb(0, &packed).to_le_bytes(), &packed[..]].concat())
        }
        Frame::Caveblazers(old) => super::caveblazers::pack(old, d),
        Frame::Grindstone(old) => super::grindstone::pack(old, d),
        Frame::CodeVein(old) => super::code_vein::pack(old, d),
        Frame::Sandustry(old) => super::sandustry::pack(old, d),
        Frame::InfraSpace(head) => Ok([&head[..], d].concat()),
        Frame::LearnTrue(parts) => {
            let packed = lzf_compress(&[&parts.0, d, &parts.1].concat());
            Ok([&Md5::digest(&packed)[..], &packed].concat())
        }
        Frame::TenTons(parts) => {
            let (before, after) = &**parts;
            let n = u32::try_from(d.len()).map_err(|_| problem!(WontFit))?;
            let mut c = before[..before.len() - 8].to_vec();
            c.extend((n + 4).to_le_bytes());
            c.extend_from_slice(XML_TAG);
            c.extend(n.to_le_bytes());
            c.extend_from_slice(d);
            c.extend_from_slice(after);
            let z = zlib(&c, 9);
            let mut out = b"10tc".to_vec();
            out.extend((c.len() as u32).to_le_bytes());
            out.extend((z.len() as u32).to_le_bytes());
            out.extend(z);
            Ok(out)
        }
        Frame::TenTonsSecret => super::tentons::pack(d),
        Frame::PaddedXml(size) => pad(d.to_vec(), *size),
        Frame::JsonLines { newline_at_end } => {
            let mut out = Vec::with_capacity(d.len());
            for (i, e) in elements(d)?.into_iter().enumerate() {
                if i > 0 {
                    out.extend_from_slice(b"\r\n");
                }
                one_line(e, &mut out);
            }
            if *newline_at_end {
                out.extend_from_slice(b"\r\n");
            }
            Ok(out)
        }
        Frame::BareKeys => Ok(drop_key_quotes(d)),
        Frame::PunchClub2 => Ok(xor(d)),
        Frame::CrcAtEnd => Ok([d, &crc32(d)].concat()),
        Frame::NetText(head) => {
            let mut out = (**head).clone();
            put_text(&mut out, d);
            out.push(NET_END);
            Ok(out)
        }
        Frame::GothamKnights(old) => pack_gotham(old, d),
        Frame::Cmta => Ok([b"CMTA", d, &crc32(d)].concat()),
        Frame::Sha1Size => pack_sha1_size(d),
        Frame::TwoPoint(old) => super::two_point::pack(old, d),
        Frame::DisneyInfinity(old) => super::disney_infinity::pack(old, d),
        Frame::Mercenaries2(old) => super::mercenaries2::pack(old, d),
        Frame::Neverend(old) => super::neverend::pack(old, d),
        Frame::DeepSky(old) => super::deep_sky::pack(old, d),
        Frame::LostCastle(old) => super::lenjson::pack_first(old, d),
        Frame::ForceUnleashed2(old) => super::force_unleashed::pack(old, d),
        Frame::Constance => Ok(super::constance::pack(d)),
        Frame::Pathless(old) => pack_pathless(old, d),
        // A file that was not changed stays as the game packed it.
        Frame::Plague(old) => Ok(if super::plague::open(old).is_some_and(|x| x == d) { old.to_vec() } else { super::plague::pack(d) }),
        Frame::SizeLz4(old) => Ok(if size_lz4(old).is_some_and(|(_, x)| x == d) { old.to_vec() } else { lz4_flex::block::compress_prepend_size(d) }),
        Frame::GzipLeftover(left) => {
            let mut out = gzip(d, 6);
            out.extend_from_slice(left);
            Ok(out)
        }
        Frame::NetTexts(old) => {
            let edited: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(d).map_err(|e| e.to_string())?;
            let (mut out, mut from) = (vec![], 0);
            let pairs = net_pairs(old).ok_or(problem!(Damaged, "the message can't be read"))?;
            if edited.len() != pairs.len() {
                return Err(problem!(CantAdd, "parts of the save can't be added or removed").into());
            }
            for (key, at) in pairs {
                let new = edited.get(&key).ok_or(problem!(Missing, "a part of the save is missing"))?;
                if serde_json::from_slice::<serde_json::Value>(&old[at.text.clone()]).ok().as_ref() == Some(new) {
                    continue;
                }
                out.extend_from_slice(&old[from..at.start]);
                put_text(&mut out, new.to_string().as_bytes());
                from = at.text.end;
            }
            out.extend_from_slice(&old[from..]);
            Ok(out)
        }
    }
}

/// The heroes' part of a Gotham Knights save.
const HEROES: &[u8] = b"\x10\0\0\0MHeroSaveClient\0";

/// Where the table of the parts is, where the heroes' size is and where the heroes' part is.
struct Parts {
    table: usize,
    size_at: usize,
    part: std::ops::Range<usize>,
}

/// The Pathless: 41 bytes for the menu, the SHA-1 of the rest of the file, the plain size, four
/// bytes that say what is inside, a zlib stream.
fn pathless(d: &[u8]) -> Option<Vec<u8>> {
    let size = size_at(d, 61)?;
    if size > 256 << 20 || d[41..61] != sha1::Sha1::digest(&d[61..])[..] {
        return None;
    }
    let mut out = vec![];
    ZlibDecoder::new(d.get(69..)?).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

fn pack_pathless(old: &[u8], d: &[u8]) -> Result<Vec<u8>, String> {
    if pathless(old).is_some_and(|x| x == d) {
        return Ok(old.to_vec());
    }
    let rest = [&(d.len() as u32).to_le_bytes()[..], &old[65..69], &zlib(d, 6)].concat();
    Ok([&old[..41], &sha1::Sha1::digest(&rest)[..], &rest].concat())
}

/// The plain size and one LZ4 block of bitser data (Intravenous).
fn size_lz4(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let size = size_at(d, 0)?;
    // The first byte of the text comes after the one or two bytes that say how much is not packed.
    if size > 64 << 20 || size / 255 > d.len() || !d.get(5..7)?.contains(&240) {
        return None;
    }
    let text = lz4_flex::block::decompress(&d[4..], size).ok()?;
    (text.len() == size && super::bitser::parse(&text).is_some()).then(|| (Frame::SizeLz4(Arc::new(d.to_vec())), text))
}

fn gotham_parts(d: &[u8]) -> Option<Parts> {
    let first = memchr::memmem::find(d.get(..1 << 16).unwrap_or(d), HEROES)?;
    let table = first.checked_sub(4).filter(|t| *t > 8)?;
    let (mut at, mut heroes, mut sizes) = (first, None, vec![]);
    for _ in 0..size_at(d, table).filter(|n| (1..100).contains(n))? {
        let end = at.checked_add(4 + size_at(d, at)?)?;
        if d.get(at..end)? == HEROES {
            heroes = Some((sizes.len(), end));
        }
        sizes.push(size_at(d, end).filter(|n| *n <= d.len())?);
        at = end + 4;
    }
    let (nth, size_at) = heroes?;
    let start = at + sizes[..nth].iter().sum::<usize>();
    let all = at + sizes.iter().sum::<usize>();
    let part = start..start + sizes[nth];
    (all == d.len() && d[part.clone()].ends_with(&NO_MORE)).then_some(Parts { table, size_at, part })
}

/// The empty number after an Unreal property list.
const NO_MORE: [u8; 4] = [0; 4];

fn gotham(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let p = gotham_parts(d)?;
    if d[4..8] != crc32(&d[8..]) {
        return None;
    }
    let save = [b"GVAS", &d[8..p.table], HEROES, &d[p.part]].concat();
    Some((Frame::GothamKnights(Arc::new(d.to_vec())), save))
}

fn pack_gotham(old: &[u8], d: &[u8]) -> Result<Vec<u8>, String> {
    let p = gotham_parts(old).ok_or(problem!(Damaged, "the parts of the save can't be read"))?;
    let front = [b"GVAS", &old[8..p.table], HEROES].concat();
    let part = d.strip_prefix(&front[..]).ok_or("the header of the save can't be changed")?;
    let size = u32::try_from(part.len()).map_err(|_| problem!(WontFit))?;
    let rest = [&old[8..p.size_at], &size.to_le_bytes(), &old[p.size_at + 4..p.part.start], part, &old[p.part.end..]].concat();
    Ok([b"gKsG", &crc32(&rest)[..], &rest].concat())
}

fn pack_sha1_size(d: &[u8]) -> Result<Vec<u8>, String> {
    let size = u32::try_from(d.len()).map_err(|_| problem!(WontFit))?;
    Ok([&sha1::Sha1::digest(d)[..], &size.to_le_bytes(), d].concat())
}

fn sha1_size(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let save = &d[24..];
    (pack_sha1_size(save).ok()? == d).then(|| (Frame::Sha1Size, save.to_vec()))
}

/// Games that write over an older, longer file leave its last bytes behind. Those are kept.
fn gzip_leftover(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let mut z = flate2::bufread::GzDecoder::new(d);
    let mut text = vec![];
    z.by_ref().take(MAX_SIZE as u64).read_to_end(&mut text).ok()?;
    let left = z.into_inner();
    // Two gzip streams in a row are one longer text, and zeros fill a file up to a fixed size.
    // Both are opened elsewhere.
    let xml = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text).starts_with(b"<") && text.trim_ascii_end().ends_with(b">");
    (xml && left.iter().any(|&b| b != 0) && !left.starts_with(&[0x1F, 0x8B])).then(|| (Frame::GzipLeftover(Arc::new(left.to_vec())), text))
}

/// Splits the number .NET writes in front of a string: (the number, the bytes it took).
pub(super) fn seven_bit(d: &[u8]) -> Option<(usize, usize)> {
    let mut n = 0usize;
    for (i, &b) in d.iter().take(4).enumerate() {
        n |= usize::from(b & 0x7F) << (7 * i);
        if b & 0x80 == 0 {
            return Some((n, i + 1));
        }
    }
    None
}

pub(super) fn write_seven_bit(mut n: usize, out: &mut Vec<u8>) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// A list, one entry in it, a text.
const GAMEMAKER_LIST: [u8; 12] = [0x2F, 1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];

fn gamemaker_text(d: &[u8]) -> Option<Vec<u8>> {
    let digit = |b: u8| if b.is_ascii_lowercase() { None } else { char::from(b).to_digit(16).map(|n| n as u8) };
    let (pairs, []) = d.strip_suffix(&[0])?.as_chunks::<2>() else { return None };
    let list = pairs.iter().map(|[a, b]| Some(digit(*a)? << 4 | digit(*b)?)).collect::<Option<Vec<u8>>>()?;
    let text = list.strip_prefix(&GAMEMAKER_LIST)?;
    let json = text.get(4..).filter(|t| size_at(text, 0) == Some(t.len()))?;
    (json.starts_with(b"{\"") || json.starts_with(b"[{\"")).then(|| json.to_vec())
}

/// What Cozy Grove writes in front of the Base64 text.
const SETTING_JSON: &[u8] = b"35x,";

fn setting_json(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    use base64::Engine;
    let at = d.get(..d.len().min(4096))?.windows(SETTING_JSON.len()).position(|w| w == SETTING_JSON)?;
    let front = at.checked_sub(4)?;
    let end = at.checked_add(size_at(d, front)?)?;
    let text = d.get(at + SETTING_JSON.len()..end)?;
    let json = base64::engine::general_purpose::STANDARD.decode(text).ok()?;
    (json.starts_with(b"{") && d[end..].iter().all(|&b| b == 0)).then(|| (Frame::SettingJson(Arc::new(d[..front].to_vec()), d.len()), json))
}

/// JSON, or a Base64 .NET message, written as one string in a file filled up with zeros.
fn padded_text(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let (n, head) = seven_bit(d)?;
    let end = head.checked_add(n)?;
    let text = d.get(head..end)?;
    let json = text.starts_with(b"{\"") && text.ends_with(b"}");
    let dotnet = text.starts_with(b"AAEAAAD/////");
    ((json || dotnet) && end < d.len() && d[end..].iter().all(|&b| b == 0) && std::str::from_utf8(text).is_ok()).then(|| (Frame::PaddedText(d.len()), text.to_vec()))
}

/// The file in a `BLOB` that holds the character: its place and length.
fn blob_entry(d: &[u8]) -> Option<(usize, usize)> {
    if d.get(4..13)? != *b"\0\0\0\0BLOB\x01" {
        return None;
    }
    let count = size_at(d, 13)?;
    let mut at = 17;
    let (mut found, mut autosave) = (None, None);
    for _ in 0..count {
        let n = usize::from(*d.get(at)?);
        let name = d.get(at + 1..at + 1 + n)?;
        let len = size_at(d, at + 1 + n + 8)?;
        let start = at + 1 + n + 12;
        at = start.checked_add(len).filter(|e| *e <= d.len())?;
        let salt = name.starts_with(b"dat") && name.ends_with(b".slv");
        if found.is_none() && (salt || name == b"Profile1/RogueLegacyPlayer.rcdat") {
            found = Some((start, len));
        }
        // Rogue Legacy loads the automatic save when there is one.
        if name == b"Profile1/AutoSave_RogueLegacyPlayer.rcdat" {
            autosave = Some((start, len));
        }
    }
    autosave.or(found)
}

fn switch_blob(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let (at, len) = blob_entry(d)?;
    Some((Frame::SwitchBlob { file: Arc::new(d.to_vec()), at, len }, d[at..at + len].to_vec()))
}

fn json_leftover(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let mut all = serde_json::Deserializer::from_slice(d).into_iter::<serde::de::IgnoredAny>();
    all.next()?.ok()?;
    let end = all.byte_offset();
    let left = &d[end..];
    (!left.iter().all(|b| b.is_ascii_whitespace() || *b == 0)).then(|| (Frame::JsonLeftover(Arc::new(left.to_vec())), d[..end].to_vec()))
}

fn file_list(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    const START: &[u8] = b"\"_fullPath\":\"/SaveFile.gwsave\",\"_data\":[";
    let from = crate::fmt::find_bytes(d, START)? + START.len();
    let to = from + d[from..].iter().position(|&b| b == b']')?;
    let data = std::str::from_utf8(&d[from..to]).ok()?.split(',').map(|n| n.parse().ok()).collect::<Option<Vec<u8>>>()?;
    Some((Frame::FileList { file: Arc::new(d.to_vec()), from, to }, data))
}

/// The record that closes a .NET message.
const NET_END: u8 = 11;

fn net_text(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    if d.get(9..18)? != [1, 0, 0, 0, 0, 0, 0, 0, 6] {
        return None;
    }
    last_text(d, 22)
}

/// A `Hashtable` with the one key `Data`: a list of one key, then a list of one text.
fn net_table(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    const KEY: &[u8] = b"\x04Data\x10\x03\0\0\0\x01\0\0\0\x06";
    if !d.get(22..)?.starts_with(b"\x1CSystem.Collections.Hashtable") {
        return None;
    }
    let at = memchr::memmem::find(d.get(..512)?, KEY)? + KEY.len();
    last_text(d, at + 4)
}

/// The text whose length is at this place, when the message ends right after it. Only XML and
/// JSON texts are opened: anything else is shown as the message it is.
fn last_text(d: &[u8], len_at: usize) -> Option<(Frame, Vec<u8>)> {
    let (head, rest) = d.split_at_checked(len_at)?;
    let (n, at) = text_len(rest)?;
    let (text, end) = rest[at..].split_at_checked(n)?;
    let open = text.trim_ascii_start();
    if end != [NET_END] || !(open.starts_with(b"<") || open.starts_with(b"{") || open.starts_with(b"[\"")) {
        return None;
    }
    let frame = Frame::NetText(Arc::new(head.to_vec()));
    (pack(&frame, text).ok()? == d).then(|| (frame, text.to_vec()))
}

/// A text's length, and how many bytes the length itself takes.
fn text_len(d: &[u8]) -> Option<(usize, usize)> {
    let mut n = 0;
    for (i, b) in d.iter().take(5).enumerate() {
        n |= usize::from(b & 0x7F) << (7 * i);
        if *b < 0x80 {
            return Some((n, i + 1));
        }
    }
    None
}

fn put_text(out: &mut Vec<u8>, text: &[u8]) {
    let mut n = text.len();
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend_from_slice(text);
}

/// Where a text's length starts and where the text is.
struct TextAt {
    start: usize,
    text: std::ops::Range<usize>,
}

/// The pairs of a `Dictionary<string, string>` whose value is a JSON object or list.
fn net_pairs(d: &[u8]) -> Option<Vec<(String, TextAt)>> {
    const FIRST: &[u8] = b"\x02\0\0\0\x03key\x05value\x01\x01";
    let mut at = memchr::memmem::find(d.get(..2000.min(d.len()))?, FIRST)? + FIRST.len();
    // A text of its own, or none when the place points to another one or is empty.
    let text = |at: &mut usize| -> Option<Option<TextAt>> {
        match d.get(*at)? {
            6 => {
                let start = *at + 5;
                let (n, len) = text_len(d.get(start..)?)?;
                let text = start + len..(start + len).checked_add(n)?;
                d.get(text.clone())?;
                *at = text.end;
                Some(Some(TextAt { start, text }))
            }
            9 => {
                *at += 5;
                Some(None)
            }
            10 => {
                *at += 1;
                Some(None)
            }
            _ => None,
        }
    };
    let mut out: Vec<(String, TextAt)> = vec![];
    loop {
        let (key, value) = (text(&mut at)?, text(&mut at)?);
        if let (Some(key), Some(value)) = (key, value) {
            let name = std::str::from_utf8(&d[key.text]).ok()?;
            let json = &d[value.text.clone()];
            if matches!(json.first(), Some(b'{' | b'[')) && serde_json::from_slice::<serde::de::IgnoredAny>(json).is_ok() {
                if out.iter().any(|(n, _)| n == name) {
                    return None;
                }
                out.push((name.to_string(), value));
            }
        }
        // The game writes over an older, longer file, so more may follow the end.
        match d.get(at)? {
            1 => at += 9,
            &NET_END => return Some(out),
            _ => return None,
        }
    }
}

fn net_texts(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    if !d.get(22..)?.starts_with(b"\xE2\x01System.Collections.Generic.Dictionary`2[[System.String,") {
        return None;
    }
    let pairs = net_pairs(d)?;
    if pairs.is_empty() {
        return None;
    }
    let mut out = vec![b'{'];
    for (i, (key, at)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend(serde_json::to_vec(key).ok()?);
        out.push(b':');
        out.extend_from_slice(&d[at.text.clone()]);
    }
    out.push(b'}');
    let frame = Frame::NetTexts(Arc::new(d.to_vec()));
    (pack(&frame, &out).ok()? == d).then_some((frame, out))
}

fn crc32(d: &[u8]) -> [u8; 4] {
    super::crc32(d).to_le_bytes()
}

fn xor(d: &[u8]) -> Vec<u8> {
    d.iter().zip(PC2_KEY.iter().cycle()).map(|(a, b)| a ^ b).collect()
}

fn text_end(d: &[u8]) -> usize {
    d.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1)
}

fn pad(mut d: Vec<u8>, size: usize) -> Result<Vec<u8>, String> {
    if d.len() > size {
        return Err(problem!(WontFit, fmt "The save no longer fits: the game's file holds {size} bytes and this needs {}", d.len()));
    }
    d.resize(size, 0);
    Ok(d)
}

fn learn_true(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    // An LZF stream starts with a run of plain bytes, and the text starts with `{"`.
    if d.len() < 24 || d[16] >= 32 || d[17..19] != *b"{\"" || Md5::digest(&d[16..])[..] != d[..16] {
        return None;
    }
    let plain = lzf_inflate(&d[16..], MAX_SIZE).ok()?;
    // Byte 3 cannot be inside a JSON text, so it always parts two documents.
    let mut start = 0;
    for doc in plain.split(|b| *b == 3) {
        if super::find_bytes(doc, b"\"Money\":").is_some() && super::find_bytes(doc, b"\"ActionPoints\":").is_some() {
            let (before, after) = (plain[..start].to_vec(), plain[start + doc.len()..].to_vec());
            return Some((Frame::LearnTrue(Arc::new((before, after))), doc.to_vec()));
        }
        start += doc.len() + 1;
    }
    None
}

const XML_TAG: &[u8] = b"xml\0";

fn ten_tons(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let at = |d: &[u8], i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize);
    let raw = at(d, 4)?;
    if at(d, 8)? != d.len() - 12 || raw > MAX_SIZE {
        return None;
    }
    let mut c = Vec::with_capacity(raw.min(1 << 24));
    ZlibDecoder::new(&d[12..]).take(raw as u64 + 1).read_to_end(&mut c).ok()?;
    if c.len() != raw || !c.starts_with(b"10TONS_CONTAINER\0") {
        return None;
    }
    // The XML is the first segment: "SEGMENT", its size, "xml", the text's size, the text.
    let seg = crate::fmt::find_bytes(&c[..c.len().min(256)], b"SEGMENT\0")?;
    let text = seg + 20;
    let n = at(&c, seg + 16)?;
    if c.get(seg + 12..seg + 16)? != XML_TAG || at(&c, seg + 8)? != n.checked_add(4)? || !c.get(text.checked_add(n)?..)?.starts_with(b"SEGMENT_END\0") {
        return None;
    }
    let xml = c[text..text + n].to_vec();
    Some((Frame::TenTons(Arc::new((c[..seg + 16].to_vec(), c[text + n..].to_vec()))), xml))
}

/// Two or more JSON documents, one to a CRLF line.
fn json_lines(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let first = crate::fmt::find_bytes(d, b"\r\n")?;
    if d.get(first.wrapping_sub(1)) != Some(&b'}') || !matches!(d.get(first + 2), Some(b'{' | b'[')) {
        return None;
    }
    let newline_at_end = d.ends_with(b"\r\n");
    let body = std::str::from_utf8(d.strip_suffix(b"\r\n").unwrap_or(d)).ok()?;
    let mut out = String::with_capacity(d.len() + 2);
    for (i, line) in body.split("\r\n").enumerate() {
        out.push_str(if i == 0 { "[" } else { ",\n" });
        serde_json::from_str::<serde::de::IgnoredAny>(line).ok()?;
        out.push_str(line);
    }
    out.push(']');
    let frame = Frame::JsonLines { newline_at_end };
    (pack(&frame, out.as_bytes()).ok()? == d).then(|| (frame, out.into_bytes()))
}

/// The end of the JSON string that starts at `i`.
fn string_end(d: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < d.len() && d[i] != b'"' {
        i += 1 + usize::from(d[i] == b'\\');
    }
    (i + 1).min(d.len())
}

/// The elements of a JSON array, as written.
fn elements(d: &[u8]) -> Result<Vec<&[u8]>, String> {
    let d = d.trim_ascii();
    let body = d.strip_prefix(b"[").and_then(|d| d.strip_suffix(b"]")).ok_or(problem!(Kind, "The save must stay a list of documents"))?;
    let (mut out, mut depth, mut start, mut i) = (vec![], 0usize, 0, 0);
    while i < body.len() {
        match body[i] {
            b'"' => {
                i = string_end(body, i);
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(body[start..i].trim_ascii());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(body[start..].trim_ascii());
    Ok(out)
}

/// Copies a JSON document without line breaks and the indent after them.
fn one_line(e: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < e.len() {
        match e[i] {
            b'"' => {
                let end = string_end(e, i);
                out.extend_from_slice(&e[i..end]);
                i = end;
            }
            b'\r' | b'\n' => {
                while i < e.len() && e[i].is_ascii_whitespace() {
                    i += 1;
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
}

fn key_len(d: &[u8]) -> usize {
    match d.first() {
        Some(c) if c.is_ascii_alphabetic() || *c == b'_' => d.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count(),
        _ => 0,
    }
}

/// JSON whose keys are plain words without quotes: they get quotes while editing.
fn bare_keys(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    if d.get(1 + key_len(&d[1..])) != Some(&b':') {
        return None;
    }
    let mut out = Vec::with_capacity(d.len() + d.len() / 4);
    let mut i = 0;
    while i < d.len() {
        if d[i] == b'"' {
            let end = string_end(d, i);
            out.extend_from_slice(&d[i..end]);
            i = end;
            continue;
        }
        out.push(d[i]);
        i += 1;
        if matches!(d[i - 1], b'{' | b',') {
            let n = key_len(&d[i..]);
            if n > 0 && d.get(i + n) == Some(&b':') {
                out.push(b'"');
                out.extend_from_slice(&d[i..i + n]);
                out.push(b'"');
                i += n;
            }
        }
    }
    // A file with both kinds of keys could not be written back as it was.
    (serde_json::from_slice::<serde::de::IgnoredAny>(&out).is_ok() && drop_key_quotes(&out) == d).then_some((Frame::BareKeys, out))
}

fn drop_key_quotes(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(d.len());
    let mut i = 0;
    while i < d.len() {
        if d[i] == b'"' {
            let end = string_end(d, i);
            let word = d.get(i + 1..end - 1).unwrap_or_default();
            let key = d.get(end) == Some(&b':') && !word.is_empty() && key_len(word) == word.len();
            out.extend_from_slice(if key { word } else { &d[i..end] });
            i = end;
        } else {
            out.push(d[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_behind_a_version_a_size_or_the_settings() {
        let json = br#"{"mPlayer":{"mMoney":100}}"#;
        let sized = [&(json.len() as u32).to_le_bytes()[..], json].concat();
        let mut versioned = [b"\x040.41", &[json.len() as u8][..], json].concat();
        versioned.resize(100, 0);
        let mut settings = b"\0\xAD\x01\0\0\0\x08\0\x03CG_ab`\0\0\x0035x,".to_vec();
        settings[14] = 40;
        settings.extend(b"eyJtUGxheWVyIjp7Im1Nb25leSI6MTAwfX0=");
        settings.resize(100, 0);
        for d in [&sized, &versioned, &settings] {
            let (f, inner) = round(d);
            assert_eq!((&inner[..], &pack(&f, &inner).unwrap()), (&json[..], d));
            let more = pack(&f, br#"{"mPlayer":{"mMoney":9999999}}"#).unwrap();
            assert_eq!(open(&more), Some((f, br#"{"mPlayer":{"mMoney":9999999}}"#.to_vec())));
        }
        assert!(pack(&open(&settings).unwrap().0, &[b' '; 200]).is_err());
        assert!(open(&sized[..sized.len() - 1]).is_none_or(|(f, _)| f != Frame::SizedJson));
    }

    fn round(d: &[u8]) -> (Frame, Vec<u8>) {
        let (f, inner) = open(d).expect("opens");
        let back = pack(&f, &inner).unwrap();
        assert_eq!(open(&back), Some((f.clone(), inner.clone())), "{}", f.label());
        (f, inner)
    }

    #[test]
    fn switch_texts_keep_their_file_size() {
        let mut d = vec![8];
        d.extend(br#"{"a": 1}"#);
        d.resize(64, 0);
        assert_eq!(round(&d).1, br#"{"a": 1}"#);
        let (f, _) = round(&d);
        assert_eq!(pack(&f, br#"{"a": 123}"#).unwrap().len(), 64);
        assert!(pack(&f, &[b'x'; 80]).is_err());
    }

    #[test]
    fn switch_save_files_open_the_character() {
        let mut d = [&[1, 2, 3, 4, 0, 0, 0, 0][..], b"BLOB\x01", &1u32.to_le_bytes(), &[8]].concat();
        d.extend(b"dat0.slv");
        d.extend([0; 8]);
        d.extend(3u32.to_le_bytes());
        d.extend(b"abc");
        let (f, inner) = round(&d);
        assert_eq!(inner, b"abc");
        assert_eq!(pack(&f, b"abd").unwrap().last(), Some(&b'd'));
        assert!(pack(&f, b"abcd").is_err());
    }

    #[test]
    fn file_lists_and_old_bytes_after_json() {
        let list = br#"{"_files":[{"_fullPath":"/SaveFile.gwsave","_data":[1,2,3]}]}"#;
        let (f, inner) = round(list);
        assert_eq!(inner, [1, 2, 3]);
        assert_eq!(pack(&f, &[9]).unwrap(), br#"{"_files":[{"_fullPath":"/SaveFile.gwsave","_data":[9]}]}"#);
        let left = br#"{"bonus_prerequisites":[]}
nt":1}"#;
        assert_eq!(round(left).1, br#"{"bonus_prerequisites":[]}"#);
    }

    #[test]
    fn the_pathless_gets_a_new_sum() {
        let plain = b"properties ".repeat(40);
        let old = [&[0x10, 0x53, 0x67, 0x08, 0x02, 0x89, 0x26, 0xB0][..], &[1; 33], &[0; 28]].concat();
        let saved = pack_pathless(&old, &plain).unwrap();
        assert_eq!(round(&saved).1, plain);
        let new = pack_pathless(&saved, &plain[1..]).unwrap();
        assert_eq!(pathless(&new).unwrap(), &plain[1..]);
        for n in 0..saved.len() {
            assert!(pathless(&saved[..n]).is_none());
        }
    }

    #[test]
    fn lz4_with_its_size() {
        let mut plain = vec![240, 27, 27 + 4];
        for name in ["health", "money", "level", "kills"] {
            plain.push(192 + name.len() as u8);
            plain.extend(name.as_bytes());
            plain.push(27 + 5);
        }
        let saved = lz4_flex::block::compress_prepend_size(&plain);
        assert_eq!(round(&saved).1, plain);
        assert!(size_lz4(&saved[..saved.len() - 3]).is_none());
        let mut huge = saved;
        huge[..4].copy_from_slice(&[255; 4]);
        assert!(size_lz4(&huge).is_none());
    }

    #[test]
    fn learn_true_keeps_its_header_and_sum() {
        let plain = b"{\"m\":\"WTL!\"}\x03{\"Money\":50,\"ActionPoints\":6}\x03{\"Quests\":{}}";
        let packed = lzf_compress(plain);
        let file = [&Md5::digest(&packed)[..], &packed].concat();
        let (f, inner) = round(&file);
        assert_eq!(inner, b"{\"Money\":50,\"ActionPoints\":6}");
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let mut bad = file;
        *bad.last_mut().unwrap() ^= 1;
        assert!(open(&bad).is_none());
    }

    #[test]
    fn ten_tons_container_follows_a_longer_text() {
        let xml = b"<?xml version=\"1.0\"?><root/>";
        let mut c = b"10TONS_CONTAINER\0VERSION\0\x01\0\0\0FILE_SIZE\0\0\0\0\0SEGMENT\0".to_vec();
        c.extend((xml.len() as u32 + 4).to_le_bytes());
        c.extend_from_slice(b"xml\0");
        c.extend((xml.len() as u32).to_le_bytes());
        c.extend_from_slice(xml);
        c.extend_from_slice(b"SEGMENT_END\0CONTAINER_END\0");
        let z = zlib(&c, 9);
        let mut file = b"10tc".to_vec();
        file.extend((c.len() as u32).to_le_bytes());
        file.extend((z.len() as u32).to_le_bytes());
        file.extend(z);
        let (f, inner) = round(&file);
        assert_eq!(inner, xml);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let longer = b"<?xml version=\"1.0\"?><root><a/></root>";
        assert_eq!(open(&pack(&f, longer).unwrap()).unwrap().1, longer);
    }

    #[test]
    fn a_padded_file_keeps_its_size() {
        let mut xml = b"<?xml version=\"1.0\"?><a>1</a>".to_vec();
        xml.resize(64, 0);
        let (f, inner) = round(&xml);
        assert_eq!(pack(&f, &inner).unwrap(), xml);
        assert_eq!(pack(&f, b"<?xml version=\"1.0\"?><a>12</a>").unwrap().len(), 64);
        assert!(pack(&f, &[b'x'; 65]).is_err());
    }

    #[test]
    fn a_sum_at_the_end_is_written_again() {
        let list = [&[1u8, 0, 0, 0, 5, 0, 0, 0][..], b"Guid\0", &[7; 40]].concat();
        let file = [&list[..], &crc32(&list)].concat();
        let (f, inner) = round(&file);
        assert_eq!(inner, list);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let mut bad = file;
        bad[20] ^= 1;
        assert!(open(&bad).is_none());
    }

    #[test]
    fn json_lines_become_a_list() {
        let file = b"{\"a\":\"x, ]\\\"\"}\r\n[-2, 3]\r\n{\"b\":[1,2]}\r\n";
        let (f, inner) = round(file);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let v: serde_json::Value = serde_json::from_slice(&inner).unwrap();
        assert_eq!(v[2]["b"][1], 2);
        assert_eq!(pack(&f, &serde_json::to_vec_pretty(&v).unwrap()).unwrap().iter().filter(|b| **b == b'\n').count(), 3);
        assert!(open(b"{\"a\":1,\r\n\"b\":2}").is_none());
    }

    #[test]
    fn bare_keys_lose_their_quotes_again() {
        let file = b"{Version:177,Money:{Coins:5},Lines:[{Id:\"a:{b,c:\"}],Off:\"false\"}";
        let (f, inner) = round(file);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        assert!(open(b"{Version:1,\"Other\":2}").is_none());
    }

    #[test]
    fn a_text_in_a_net_message() {
        let text = format!("<gameData cookies=\"5\">{}</gameData>", " ".repeat(300));
        let mut head = [0; 22];
        head[1] = 1;
        head[5..10].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 1]);
        head[17..19].copy_from_slice(&[6, 1]);
        let d = pack(&Frame::NetText(Arc::new(head.to_vec())), text.as_bytes()).unwrap();
        let (frame, opened) = open(&d).unwrap();
        assert_eq!(opened, text.as_bytes());
        let edited = pack(&frame, b"{\"a\":1}").unwrap();
        assert_eq!(open(&edited).unwrap().1, b"{\"a\":1}");
        assert!(open(&d[..d.len() - 1]).is_none());
        assert!(open(&pack(&Frame::NetText(Arc::new(head.to_vec())), b"plain words").unwrap()).is_none());
    }

    #[test]
    fn json_texts_in_a_net_dictionary() {
        let mut d = vec![0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 0, 0, 0, 0, 4, 1, 0, 0, 0, 0xE2, 1];
        d.extend(b"System.Collections.Generic.Dictionary`2[[System.String, mscorlib]]\x02\0\0\0\x03key\x05value\x01\x01");
        for (i, (key, value)) in [("bag", "{\"Money\":12,\"x\":1.50}"), ("map", "iVBORw0"), ("list", "[0.0, 3]")].iter().enumerate() {
            if i > 0 {
                d.extend([1, 9, 0, 0, 0, 8, 0, 0, 0]);
            }
            for text in [key, value] {
                d.extend([6, 5, 0, 0, 0]);
                put_text(&mut d, text.as_bytes());
            }
        }
        d.extend(b"\x0Bold bytes");
        let (frame, text) = open(&d).unwrap();
        assert_eq!(text, br#"{"bag":{"Money":12,"x":1.50},"list":[0.0, 3]}"#);
        assert_eq!(pack(&frame, &text).unwrap(), d);
        let edited = String::from_utf8(text).unwrap().replace("12", "99999");
        let new = pack(&frame, edited.as_bytes()).unwrap();
        assert_eq!(open(&new).unwrap().1, br#"{"bag":{"Money":99999,"x":1.50},"list":[0.0, 3]}"#);
        assert!(new.ends_with(b"[0.0, 3]\x0Bold bytes"));
        assert!(pack(&frame, b"{}").is_err());
        assert!(pack(&frame, br#"{"bag":{},"list":[],"new":1}"#).is_err());
        for end in 0..d.len() - 10 {
            assert!(open(&d[..end]).is_none());
        }
    }

    #[test]
    fn json_in_a_net_table() {
        let head = [&[0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 0, 0, 0, 0, 4, 1, 0, 0, 0][..], b"\x1CSystem.Collections.Hashtable", b"\x04Data\x10\x03\0\0\0\x01\0\0\0\x06\x05\0\0\0"].concat();
        let text = format!("{{\"Money\":{}}}", "9".repeat(500));
        let d = pack(&Frame::NetText(Arc::new(head.clone())), text.as_bytes()).unwrap();
        let (f, open) = round(&d);
        assert_eq!(open, text.as_bytes());
        assert_eq!(pack(&f, b"{}").unwrap(), [&head[..], b"\x02{}\x0B"].concat());
        assert!(super::open(&d[..d.len() - 1]).is_none());
    }

    #[test]
    fn gotham_knights_part_gets_a_new_size_and_sum() {
        let other = b"\x03\0\0\0Bs\0";
        let rest = [b"\x03\0\0\0header", &2u32.to_le_bytes()[..], HEROES, &9u32.to_le_bytes(), other, &3u32.to_le_bytes(), b"None\0\0\0\0\0", b"end"].concat();
        let d = [b"gKsG", &crc32(&rest)[..], &rest].concat();
        let (f, save) = round(&d);
        assert_eq!(save, [b"GVAS\x03\0\0\0header", HEROES, b"None\0\0\0\0\0"].concat());
        let longer = [b"GVAS\x03\0\0\0header", HEROES, b"More\0None\0\0\0\0\0"].concat();
        let new = pack(&f, &longer).unwrap();
        assert_eq!(new.len(), d.len() + 5);
        assert!(new.ends_with(b"end"));
        assert_eq!(super::open(&new).unwrap().1, longer);
        assert!(pack(&f, b"GVAS").is_err());
        let mut broken = d.clone();
        broken[4] ^= 1;
        assert!(super::open(&broken).is_none());
        for end in 0..d.len() {
            assert!(super::open(&d[..end]).is_none());
        }
    }

    #[test]
    fn sha1_and_size_are_written_again() {
        let d = pack(&Frame::Sha1Size, b"GVAS and the rest").unwrap();
        assert_eq!(round(&d).1, b"GVAS and the rest");
        assert!(super::open(&d[..d.len() - 1]).is_none());
    }

    #[test]
    fn tokyo_xtreme_racer_gets_its_sum_again() {
        let d = pack(&Frame::Cmta, b"GVAS and the rest").unwrap();
        assert_eq!(super::open(&d), Some((Frame::Cmta, b"GVAS and the rest".to_vec())));
        assert!(super::open(&d[..d.len() - 1]).is_none() && super::open(b"CMTAGVAS").is_none());
    }

    #[test]
    fn bytes_after_a_gzip_stream_are_kept() {
        let f = Frame::GzipLeftover(Arc::new(b"old\" />".to_vec()));
        let d = pack(&f, b"<SaveData coins=\"5\" />").unwrap();
        assert_eq!(super::open(&d), Some((f.clone(), b"<SaveData coins=\"5\" />".to_vec())));
        assert!(d.ends_with(b"old\" />"));
        assert!(super::open(&d[..d.len() - 7]).is_none());
        // A text that starts with a byte order mark is XML too.
        let d = pack(&f, b"\xEF\xBB\xBF<SaveData />").unwrap();
        assert_eq!(super::open(&d), Some((f, b"\xEF\xBB\xBF<SaveData />".to_vec())));
        let zeros = Frame::GzipLeftover(Arc::new(vec![0; 9]));
        assert!(super::open(&pack(&zeros, b"<SaveData />").unwrap()).is_none());
    }

    #[test]
    fn one_text_in_a_gamemaker_list() {
        let json = br#"[{"obj":"Player","ink":3.0}]"#;
        let d = pack(&Frame::GameMakerText, json).unwrap();
        assert!(d.starts_with(b"2F01000001000000010000001C0000005B7B22") && d.ends_with(&[0]));
        assert_eq!(round(&d).1, json);
        for end in 0..d.len() {
            assert!(super::open(&d[..end]).is_none());
        }
    }

    #[test]
    fn rescue_team_gets_its_sum_again() {
        let json = b"{\n   \"score\" : 1358150\n}\n";
        let packed = zlib(&[&json[..], &[0]].concat(), 9);
        let d = [&crc32_msb(0, &packed).to_le_bytes(), &packed[..]].concat();
        let (frame, text) = open(&d).unwrap();
        assert_eq!(text, json);
        assert_eq!(pack(&frame, &text).unwrap(), d);
        let more = b"{\n   \"score\" : 99\n}\n";
        assert_eq!(open(&pack(&frame, more).unwrap()).unwrap().1, more);
        let mut bad = d;
        bad[0] ^= 1;
        assert!(open(&bad).is_none());
    }

    #[test]
    fn lines_in_front_of_the_json_stay() {
        let d = b"InfraSpace\nInfraSpace 1.55.454\nCampaignMap\n01/01/2026 08:37:39\n{\n  \"mapSeed\": -1\n}\n";
        assert!(round(d).1.starts_with(b"{\n  \"mapSeed\""));
    }
}
