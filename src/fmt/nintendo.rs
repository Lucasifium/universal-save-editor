//! Small Nintendo saves with fixed offsets, after marcrobledo/savegame-editors (MIT, see
//! THIRD_PARTY_NOTICES.md): Super Smash Bros. Ultimate `system_data.bin` (Switch, 5,982,968 bytes),
//! Mario Kart 7 `system0.dat` (3DS, 20,692 bytes, CRC-32 in the last four bytes), Super Kirby
//! Clash `savedata.dat` (3DS, 54,344 bytes), Kid Icarus: Uprising `0x.sav` (3DS, 66,296 bytes)
//! and Team Kirby Clash Deluxe `savedata.dat` (3DS, 8,464 bytes).


use super::bytes::le32;
use super::crc32;
use super::fields::{open_to, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const SMASH_KIND: &str = "Super Smash Bros. Ultimate save";
pub const MK7_KIND: &str = "Mario Kart 7 save";
pub const SKC_KIND: &str = "Super Kirby Clash save";
pub const KI_KIND: &str = "Kid Icarus: Uprising save";
pub const TKC_KIND: &str = "Team Kirby Clash Deluxe save";
const KI_SIZE: usize = 66_296;
const TKC_SIZE: usize = 8_464;
const SMASH_SIZE: usize = 5_982_968;
const MK7_SIZE: usize = 20_692;
const SKC_SIZE: usize = 54_344;

/// The fighters to unlock by their place in the save's list (from 0x53ff40, 8 bytes each: unlocked, and which
/// challenger it was). The place is the game's own number for the fighter. The eight fighters every save starts
/// with are left out, as are the Mii Fighters (71 to 73) and the added ones (74 on).
const FIGHTERS: &[(usize, &str)] = &[
    (4, "Dark Samus"), (9, "Luigi"), (10, "Ness"), (11, "Captain Falcon"), (12, "Jigglypuff"), (13, "Peach"), (14, "Daisy"), (15, "Bowser"),
    (16, "Ice Climbers"), (17, "Sheik"), (18, "Zelda"), (19, "Dr. Mario"), (20, "Pichu"), (21, "Falco"), (22, "Marth"), (23, "Lucina"),
    (24, "Young Link"), (25, "Ganondorf"), (26, "Mewtwo"), (27, "Roy"), (28, "Chrom"), (29, "Mr. Game & Watch"), (30, "Meta Knight"), (31, "Pit"),
    (32, "Dark Pit"), (33, "Zero Suit Samus"), (34, "Wario"), (35, "Snake"), (36, "Ike"), (37, "Pokémon Trainer"), (38, "Diddy Kong"), (39, "Lucas"),
    (40, "Sonic"), (41, "King Dedede"), (42, "Olimar"), (43, "Lucario"), (44, "R.O.B."), (45, "Toon Link"), (46, "Wolf"), (47, "Villager"),
    (48, "Mega Man"), (49, "Wii Fit Trainer"), (50, "Rosalina & Luma"), (51, "Little Mac"), (52, "Greninja"), (53, "Palutena"), (54, "PAC-MAN"),
    (55, "Robin"), (56, "Shulk"), (57, "Bowser Jr."), (58, "Duck Hunt"), (59, "Ryu"), (60, "Ken"), (61, "Cloud"), (62, "Corrin"), (63, "Bayonetta"),
    (64, "Richter"), (65, "Inkling"), (66, "Ridley"), (67, "King K. Rool"), (68, "Simon"), (69, "Isabelle"), (70, "Incineroar"),
];

/// The most Gold, and the most SP, the game lets a player hold.
const SMASH_MONEY: u32 = 9_999_999;

pub fn smash_looks(d: &[u8]) -> bool {
    // Other files can have this size, so the amounts must look like a game's.
    d.len() == SMASH_SIZE && d[0x5506cc] <= 99 && d[0x555e5c] <= 9 && le32(d, 0x5506dc) <= SMASH_MONEY && le32(d, 0x4831e4) <= SMASH_MONEY
}
pub fn mk7_looks(d: &[u8]) -> bool {
    d.len() == MK7_SIZE && crc32(&d[..MK7_SIZE - 4]).to_le_bytes() == d[MK7_SIZE - 4..]
}
pub fn skc_looks(d: &[u8]) -> bool {
    // Other files can have this size, so the amounts must look like a game's.
    let shards = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]) <= 9999;
    d.len() == SKC_SIZE && le32(d, 0x3ef0) <= 99_999 && [0x3f20, 0x3f24, 0x3f28, 0x3f2c].into_iter().all(shards)
}

pub fn parse_smash(d: &[u8]) -> Result<TreeDoc, String> {
    if !smash_looks(d) {
        return Err(problem!(OtherFile, "not a Super Smash Bros. Ultimate system_data.bin").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Main", "Tickets"], 0x5506cc, Kind::U8, 0, open_to(99));
    b.ranged(&["Main", "Gold"], 0x5506dc, Kind::U32, 0, SMASH_MONEY.into());
    b.ranged(&["Main", "Hammers"], 0x555e5c, Kind::U8, 0, 9);
    b.ranged(&["Spirits", "Snacks (S)"], 0x4831ce, Kind::U16, 0, 999);
    b.ranged(&["Spirits", "Snacks (M)"], 0x4831d0, Kind::U16, 0, 999);
    b.ranged(&["Spirits", "Snacks (L)"], 0x4831d2, Kind::U16, 0, 999);
    b.ranged(&["Spirits", "SP"], 0x4831e4, Kind::U32, 0, SMASH_MONEY.into());
    let items = [
        ("Shuffle all", 0x4831c0), ("All primaries", 0x4831c1), ("All supports", 0x4831c2), ("Filler", 0x4831c3), ("Rematch", 0x4831c4),
        ("50% damage", 0x4831c6), ("Slow FS charging", 0x4831c7), ("Weaken minions", 0x4831c8), ("Health drain", 0x4831c9),
        ("Disable items", 0x4831ca), ("Shield spacer", 0x4831cb), ("Sluggish shield", 0x4831cc),
    ];
    for (name, at) in items {
        b.ranged(&["Spirit board items", name], at, Kind::U8, 0, OPEN);
    }
    for &(i, name) in FIGHTERS {
        b.tick(&["Fighters", name, "Unlocked"], 0x53_ff40 + 8 * i, Kind::U8, 0);
    }
    Ok(b.finish(SMASH_KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first. The save is the decrypted system_data.bin.")))
}

pub fn parse_mk7(d: &[u8]) -> Result<TreeDoc, String> {
    if !mk7_looks(d) {
        return Err(problem!(OtherFile, "not a Mario Kart 7 system0.dat").into());
    }
    let mut b = Builder::new(d);
    let name: String = d[0x22..0x36].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).filter_map(|u| char::from_u32(u.into())).collect();
    b.info(&["Player", "Name"], name);
    b.bits(&["Player", "Coins"], 0x4c28, Kind::U32, 0, 24, 0, 0, OPEN);
    b.bits(&["Player", "StreetPass"], 0x4e24, Kind::U32, 0, 24, 0, 0, OPEN);
    b.ranged(&["Player", "Online wins"], 0x4e34, Kind::U16, 0, OPEN);
    b.ranged(&["Player", "Online losses"], 0x4e38, Kind::U16, 0, OPEN);
    b.ranged(&["Player", "VR points"], 0x4e3c, Kind::U16, 0, OPEN);
    Ok(b.finish(MK7_KIND, Checksum::Custom(fix_mk7)).with_note(crate::i18n::tx("Close the emulator first. The save is a decrypted system file (system0.dat or another number). Where the folder holds several, make the same change in each.")))
}

fn fix_mk7(d: &mut Vec<u8>) {
    if d.len() == MK7_SIZE {
        let crc = crc32(&d[..MK7_SIZE - 4]);
        d[MK7_SIZE - 4..].copy_from_slice(&crc.to_le_bytes());
    }
}

pub fn parse_skc(d: &[u8]) -> Result<TreeDoc, String> {
    if !skc_looks(d) {
        return Err(problem!(OtherFile, "not a Super Kirby Clash savedata.dat").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Resources", "Apple gems"], 0x3ef0, Kind::U32, 0, open_to(99_999));
    b.ranged(&["Resources", "Apple gems bought"], 0x3f00, Kind::U16, 0, 5000);
    b.ranged(&["Resources", "Red shards"], 0x3f20, Kind::U16, 0, 9999);
    b.ranged(&["Resources", "Blue shards"], 0x3f24, Kind::U16, 0, 9999);
    b.ranged(&["Resources", "Yellow shards"], 0x3f28, Kind::U16, 0, 9999);
    b.ranged(&["Resources", "Rare shards"], 0x3f2c, Kind::U16, 0, 9999);
    Ok(b.finish(SKC_KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first. The save is the decrypted savedata.dat.")))
}

const KI_STATS: [(usize, &str, bool); 20] = [
    (0, "Times played", false),
    (1, "Total play time", false),
    (2, "Total Solo play time", false),
    (3, "Hearts acquired", false),
    (4, "Weapons acquired", false),
    (5, "Powers acquired", false),
    (7, "Enemies defeated", false),
    (8, "Bosses defeated", false),
    (9, "Ranged attacks", false),
    (10, "Melee attacks", false),
    (11, "Attacks evaded", false),
    (12, "Knockback recoveries", false),
    (13, "Shots narrowly avoided", false),
    (14, "Special Attacks used", false),
    (15, "Times finished", false),
    (16, "Powers used", false),
    (17, "Items used", false),
    (18, "Times eggplanted", false),
    (19, "Times tempuraed", false),
    (20, "Centurions summoned", false),
];

/// The weapon list: 32-byte entries from 0x670, ended by one whose type (u16 at +5) is 0. The
/// type holds the weapon class (bits 2-5, nine classes) and the weapon within it (bits 7-10,
/// twelve per class), as KIUEdit reads them (facts only).
const KI_WEAPONS: usize = 0x670;
const KI_WEAPON_SIZE: usize = 0x20;
/// The hearts and the offerings stop at 9,999,999 in the game.
const KI_HEART_CAP: u32 = 9_999_999;

/// A decrypted Kid Icarus: Uprising save: the size alone is shared by any file, so the hearts
/// must be within the game's cap, the solo play time within the total play time, and every
/// weapon in the list a weapon the game has.
pub fn ki_looks(d: &[u8]) -> bool {
    if d.len() != KI_SIZE || [0x1e8, 0x1ec, 0x1f0].iter().any(|&at| le32(d, at) > KI_HEART_CAP) {
        return false;
    }
    if le32(d, 0x101b8 + 2 * 4) > le32(d, 0x101b8 + 4) {
        return false;
    }
    // KIUEdit reads at most 999 entries; a list that long is taken as full.
    for i in 0..999 {
        let at = KI_WEAPONS + i * KI_WEAPON_SIZE;
        let kind = u16::from_le_bytes([d[at + 5], d[at + 6]]);
        if kind == 0 {
            break;
        }
        if (kind >> 2) & 0xf > 8 || (kind >> 7) & 0xf > 11 {
            return false;
        }
    }
    true
}

pub fn parse_ki(d: &[u8]) -> Result<TreeDoc, String> {
    if !ki_looks(d) {
        return Err(problem!(OtherFile, "not a Kid Icarus: Uprising save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Hearts", "Hearts"], 0x1e8, Kind::U32, 0, 9_999_999);
    b.ranged(&["Hearts", "Offered to Palutena"], 0x1ec, Kind::U32, 0, 9_999_999);
    b.ranged(&["Hearts", "Offered to Viridi"], 0x1f0, Kind::U32, 0, 9_999_999);
    for (i, name, float) in KI_STATS {
        let at = 0x101b8 + i * 4;
        if float {
            b.ranged(&["Statistics", name], at, Kind::F32, 0, 9);
        } else {
            b.ranged(&["Statistics", name], at, Kind::U32, 0, u32::MAX.into());
        }
    }
    let mut doc = b.finish(KI_KIND, Checksum::None);
    // The solo time is part of the total.
    let time = |i: usize| format!("/Statistics/{}", KI_STATS[i].1);
    doc.rule(std::sync::Arc::new(crate::tree::Within(vec![(time(2), time(1))])));
    Ok(doc.with_note(crate::i18n::tx("Close the emulator first. The save is the decrypted 0x.sav. Weapons are not edited yet.")))
}

pub fn tkc_looks(d: &[u8]) -> bool {
    // Other files can have this size: the shards must be within the game's cap and the profile
    // must have a name.
    let u = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]);
    d.len() == TKC_SIZE
        && u(0x199c) != 0xffff
        && u(0x19b9) <= 3000
        && [0x19bc, 0x19c0, 0x19c4, 0x19c8].iter().all(|&at| u(at) <= 999)
        && u(0x1bb4) != 0
        && (0x1bb4..0x1bd4).step_by(2).map(u).take_while(|&c| c != 0).all(|c| c >= 0x20)
}

pub fn parse_tkc(d: &[u8]) -> Result<TreeDoc, String> {
    if !tkc_looks(d) {
        return Err(problem!(OtherFile, "not a Team Kirby Clash Deluxe save").into());
    }
    let mut b = Builder::new(d);
    let name: String = d[0x1bb4..0x1bd4].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).filter_map(|u| char::from_u32(u.into())).collect();
    b.info(&["Profile", "Name"], name);
    b.ranged(&["Profile", "Play time (seconds)"], 0x1b74, Kind::U32, 0, 4_294_967_295);
    b.ranged(&["Profile", "Missions completed"], 0x1b90, Kind::U32, 0, 4_294_967_295);
    b.ranged(&["Profile", "Multiplayer battles"], 0x1b94, Kind::U32, 0, 4_294_967_295);
    b.ranged(&["Profile", "Multiplayer encounters"], 0x1b64, Kind::U32, 0, 65_535);
    b.ranged(&["Resources", "Apple gems"], 0x199c, Kind::U16, 0, 9_999);
    b.ranged(&["Resources", "Apple gems bought"], 0x19b9, Kind::U16, 0, 3000);
    b.ranged(&["Resources", "Red shards"], 0x19bc, Kind::U16, 0, 999);
    b.ranged(&["Resources", "Blue shards"], 0x19c0, Kind::U16, 0, 999);
    b.ranged(&["Resources", "Yellow shards"], 0x19c4, Kind::U16, 0, 999);
    b.ranged(&["Resources", "Rare shards"], 0x19c8, Kind::U16, 0, 999);
    Ok(b.finish(TKC_KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first. The save is the decrypted savedata.dat.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mk7_keeps_its_crc() {
        let mut d = vec![0u8; MK7_SIZE];
        d[0x4c28] = 100;
        fix_mk7(&mut d);
        assert!(mk7_looks(&d));
        let mut doc = parse_mk7(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Coins", 20000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32::from_le_bytes([out[0x4c28], out[0x4c29], out[0x4c2a], 0]), 20000);
        assert!(mk7_looks(&out));
    }

    #[test]
    fn smash_and_kirby_edit_in_place() {
        let mut d = vec![0u8; SMASH_SIZE];
        d[0x5506dc] = 5;
        let mut doc = parse_smash(&d).unwrap();
        doc.set("/Main/Gold", 9_999_999.into()).unwrap();
        doc.set("/Main/Hammers", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32::from_le_bytes([out[0x5506dc], out[0x5506dd], out[0x5506de], out[0x5506df]]), 9_999_999);
        assert!(smash_looks(&out));
        // The places are the game's own fighter numbers: Richter 64, King K. Rool 67, Incineroar 70.
        for (name, at) in [("Ness", 0x53_ff90), ("Bayonetta", 0x54_0138), ("Richter", 0x54_0140), ("King K. Rool", 0x54_0158), ("Incineroar", 0x54_0170)] {
            let mut doc = parse_smash(&d).unwrap();
            assert_eq!(doc.view["Fighters"][name]["Unlocked"], false);
            doc.set(&format!("/Fighters/{name}/Unlocked"), true.into()).unwrap();
            let mut want = d.clone();
            want[at] = 1;
            assert!(doc.to_bytes().unwrap() == want, "{name}");
        }
        let d = vec![0u8; SKC_SIZE];
        let mut doc = parse_skc(&d).unwrap();
        doc.set("/Resources/Red shards", 9999.into()).unwrap();
        assert_eq!(u16::from_le_bytes([doc.to_bytes().unwrap()[0x3f20], doc.to_bytes().unwrap()[0x3f21]]), 9999);
    }

    /// A blank save with two weapons (a First Blade and an Arm, the last class), hearts and
    /// play times like a real save's.
    fn ki_save() -> Vec<u8> {
        let mut d = vec![0u8; KI_SIZE];
        d[0x1e8..0x1ec].copy_from_slice(&9_852_023u32.to_le_bytes());
        d[0x1ec..0x1f0].copy_from_slice(&KI_HEART_CAP.to_le_bytes());
        d[0x101bc..0x101c0].copy_from_slice(&28_691_542u32.to_le_bytes());
        d[0x101c0..0x101c4].copy_from_slice(&2_510_210u32.to_le_bytes());
        d[KI_WEAPONS + 5..KI_WEAPONS + 7].copy_from_slice(&0x0800u16.to_le_bytes());
        d[KI_WEAPONS + 0x25..KI_WEAPONS + 0x27].copy_from_slice(&(8u16 << 2 | 11 << 7).to_le_bytes());
        d
    }

    #[test]
    fn kid_icarus_needs_more_than_the_size() {
        let d = ki_save();
        assert!(ki_looks(&d));
        let doc = parse_ki(&d).unwrap();
        assert_eq!(doc.view.pointer("/Hearts/Hearts"), Some(&serde_json::Value::from(9_852_023)));
        assert_eq!(doc.to_bytes().unwrap(), d);
        let mut doc = parse_ki(&d).unwrap();
        let solo = "/Statistics/Total Solo play time";
        assert!(doc.set(solo, u32::MAX.into()).is_err(), "past the total play time");
        doc.set("/Statistics/Total play time", 5.into()).unwrap();
        assert_eq!(doc.view.pointer(solo), Some(&5.into()), "the solo time comes down with it");
        assert!(ki_looks(&doc.to_bytes().unwrap()));
        doc.set("/Statistics/Total play time", u32::MAX.into()).unwrap();
        assert!(ki_looks(&doc.to_bytes().unwrap()));
        // Over the hearts cap, solo time above the total, or a weapon class the game lacks.
        let mut bad = d.clone();
        bad[0x1f0..0x1f4].copy_from_slice(&10_000_000u32.to_le_bytes());
        assert!(!ki_looks(&bad));
        let mut bad = d.clone();
        bad[0x101c0..0x101c4].copy_from_slice(&30_000_000u32.to_le_bytes());
        assert!(!ki_looks(&bad));
        let mut bad = d.clone();
        bad[KI_WEAPONS + 0x25..KI_WEAPONS + 0x27].copy_from_slice(&(9u16 << 2).to_le_bytes());
        assert!(!ki_looks(&bad));
        let mut bad = d;
        bad[KI_WEAPONS + 0x25..KI_WEAPONS + 0x27].copy_from_slice(&(12u16 << 7).to_le_bytes());
        assert!(!ki_looks(&bad));
    }

    #[test]
    fn a_text_file_of_the_same_size_is_not_a_kirby_save() {
        let text = |n: usize| b"<game><clock hours=\"5\"/></game>\n".iter().copied().cycle().take(n).collect::<Vec<u8>>();
        assert!(!tkc_looks(&text(TKC_SIZE)) && !skc_looks(&text(SKC_SIZE)) && !smash_looks(&text(SMASH_SIZE)));
        let mut d = vec![0u8; TKC_SIZE];
        assert!(!tkc_looks(&d), "no profile name");
        d[0x1bb4] = b'A';
        assert!(tkc_looks(&d));
        // The gems bought follow a byte of their own, and stop at 3,000.
        d[0x19b9..0x19bb].copy_from_slice(&3000u16.to_le_bytes());
        let mut doc = parse_tkc(&d).unwrap();
        assert_eq!(doc.view.pointer("/Resources/Apple gems bought"), Some(&3000.into()));
        doc.set("/Resources/Apple gems bought", 7.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0x19b8..0x19bc], [0, 7, 0, 0]);
    }

    #[test]
    fn kid_icarus_does_not_claim_random_files_of_its_size() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..200 {
            let d: Vec<u8> = (0..KI_SIZE)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    (x >> 24) as u8
                })
                .collect();
            assert!(!ki_looks(&d));
            assert!(parse_ki(&d).is_err());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ki_save", &ki_save(), 30);
    }
}
