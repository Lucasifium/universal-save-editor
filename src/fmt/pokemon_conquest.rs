//! Pokémon Conquest (Nintendo DS): two copies of the save, each a run of thirteen blocks. A block
//! starts with the byte sum of its data, a word whose upper 23 bits are the length of the data,
//! how many times the game was saved, and "TWL-P-VPYT". The block of Pokémon holds 200 warriors
//! of 18 bytes (who it is, then which Pokémon they are linked with, 1000 for none) and after them
//! the Pokémon themselves, 12 bytes each.
//!
//! The order of the Pokémon and warriors and the link formula follow RanseiLink (GPL-3.0; see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::{le16, le32, put32};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Pokémon Conquest save";
/// The block of Pokémon in each of the two copies.
const PLACES: [usize; 2] = [0x78B6, 0x12E74];
const HEAD: usize = 0x18;
const WARRIORS: usize = 200;
const WARRIOR: usize = 18;
const POKEMON: usize = 12;
const NOBODY: usize = 1000;
/// Room for the Pokémon in a block.
const MOST: usize = 991;
/// The experience of a 100% link.
const FULL_LINK: i64 = 11_971;

const SPECIES: &str = "Eevee Vaporeon Jolteon Flareon Espeon Umbreon Leafeon Glaceon Ralts Kirlia Gardevoir Gallade \
    Magikarp Gyarados Pichu Pikachu Raichu Wooper Quagsire Igglybuff Jigglypuff Wigglytuff Zubat Golbat \
    Crobat Starly Staravia Staraptor Bidoof Bibarel Venipede Whirlipede Scolipede Shinx Luxio Luxray \
    Litwick Lampent Chandelure Roggenrola Boldore Gigalith Petilil Lilligant Mareep Flaaffy Ampharos \
    Cottonee Whimsicott Riolu Lucario Chingling Chimecho Ekans Arbok Pineco Forretress Meowth Persian \
    Spheal Sealeo Walrein Gothita Gothorita Gothitelle Sandile Krokorok Krookodile Duskull Dusclops \
    Dusknoir Munna Musharna Blitzle Zebstrika Dratini Dragonair Dragonite Larvitar Pupitar Tyranitar \
    Beldum Metang Metagross Gible Gabite Garchomp Croagunk Toxicroak Deino Zweilous Hydreigon Snorunt \
    Glalie Froslass Minccino Cinccino Machop Machoke Machamp Timburr Gurdurr Conkeldurr Cubchoo Beartic \
    Oshawott Dewott Samurott Charmander Charmeleon Charizard Gastly Haunter Gengar Chimchar Monferno \
    Infernape Snivy Servine Serperior Tepig Pignite Emboar Sewaddle Swadloon Leavanny Abra Kadabra \
    Alakazam Treecko Grovyle Sceptile Piplup Prinplup Empoleon Pansage Simisage Pansear Simisear Panpour \
    Simipour Darumaka Darmanitan Axew Fraxure Haxorus Joltik Galvantula Aron Lairon Aggron Drilbur \
    Excadrill Zorua Zoroark Skorupi Drapion Pawniard Bisharp Rhyhorn Rhydon Rhyperior Shieldon Bastiodon \
    Scraggy Scrafty Drifloon Drifblim Rufflet Braviary Anorith Armaldo Larvesta Volcarona Onix Steelix \
    Beedrill Munchlax Snorlax Emolga Sneasel Weavile Misdreavus Mismagius Audino Carnivine Spiritomb \
    Scyther Scizor Lapras Terrakion Articuno Registeel Groudon Dialga Mewtwo Reshiram Zekrom Arceus \
    Rayquaza";
const NAMES: &str = "Hero Hero Hero Heroine Heroine Heroine Nobunaga Nobunaga Oichi Oichi Hideyoshi Hideyoshi Hideyoshi \
    Motochika Motochika Ginchiyo Ginchiyo Motonari Motonari Mitsuhide Mitsuhide Yoshihiro Yoshihiro Nene \
    Nene Shingen Shingen Masamune Masamune Kenshin Kenshin Yoshimoto Yoshimoto Ujiyasu Ujiyasu Nō Nō \
    Kotaro Kotaro Ieyasu Ieyasu Hanbei Hanbei Kanbei Kanbei Muneshige Muneshige Gracia Gracia Hanzo \
    Hanzo Kunoichi Kunoichi Yukimura Yukimura Magoichi Magoichi Kanetsugu Kanetsugu Aya Aya Kai Kai \
    Okuni Okuni Ranmaru Ranmaru Tadakatsu Tadakatsu Ina Ina Keiji Keiji Mitsunari Mitsunari Kiyomasa \
    Kiyomasa Masanori Masanori Tsunehisa Naoie Harutaka Takanobu Naoshige Ujisato Chacha Go Hatsu \
    Kazumasu Nagahide Yoshitaka Urakusai Narimasa Tomonori Murashige Masahide Nagayoshi Kitsuno Gotoku \
    Hidenaga Koroku Takatora Yoshitsugu Yukinaga Rikyu Hideyori Asahi Kazutoyo Nagayasu Harunaga Hideaki \
    Naka Tatsuko Maa Chiyo Hatsume Nobuchika Chikayasu Morichika Chikamasa Norishige Takayori Tadasumi \
    Dosetsu Shoun Sorin Sekiso Akizane Takatane Kiyo Motoharu Takakage Terumoto Takeyoshi Ekei Takamoto \
    Sadatoshi Hidemitsu Toshimitsu Shigemoto Mitsutada Yukimasa Tadaoki Fujitaka Hiroko Tadamoto \
    Tadatsune Takahisa Hisaaki Masatoshi Kanemori Tokitaka Sandayu Morikiyo Kashinkoji Yasunaga Seikuro \
    Katsuyori Haruyuki Masakage Masatoyo Nobufusa Masayuki Yukitaka Ume Chiyome Kei Kagetsuna Shigezane \
    Tsunamoto Tsunenaga Munetoki Munezane Yoshi Iroha Kagekatsu Yoshikiyo Tomonobu Kageie Takahiro \
    Sadamitsu Yataro Saneyori Hana Sen Ujichika Ujizane Sessai Masatsuna Yasutomo Ujihiro Motozane Sena \
    Soun Tsunashige Genan Ujimasa Ujiteru Ujikuni Ujinao Shizuka Madoka Dosan Yoshitatsu Ittetsu Bokuzen \
    Morinari Omi Asa Shimoyama Genba Danzo Yazaemon Isuke Tadatsugu Naomasa Yasumasa Masanobu Hidetada \
    Kazumasa Choan Tenkai Munenori Kame Toku Saizo Sasuke Katsu Juzo Tsuru Ise Jinpachi Kamanosuke \
    Seikai Isa Yoshiteru Yoshiaki Hisahide Jubei Nobutsuna Bokuden Otsu Merchant Merchant Captain Chief \
    Counselor Underling Henchman Minion Mob Mob";

/// The data of the block at `at`: where it starts and how long it is.
fn block(d: &[u8], at: usize) -> Option<(usize, usize)> {
    if d.get(at + 12..at + 22)? != b"TWL-P-VPYT" {
        return None;
    }
    let len = (le32(d, at + 4) >> 9) as usize;
    let pokemon = len.checked_sub(WARRIORS * WARRIOR)?;
    (pokemon % POKEMON == 0 && pokemon / POKEMON <= MOST && at + HEAD + len <= d.len()).then_some((at + HEAD, len))
}

fn sum(d: &[u8], (at, len): (usize, usize)) -> u32 {
    d[at..at + len].iter().fold(0, |s, b| s.wrapping_add(u32::from(*b)))
}

/// The block the game reads: the newer of the two that are whole.
fn newest(d: &[u8]) -> Option<usize> {
    let whole = |at: &usize| block(d, *at).is_some_and(|b| b.1 > WARRIORS * WARRIOR && sum(d, b) == le32(d, *at));
    PLACES.into_iter().rev().filter(whole).max_by_key(|at| le32(d, at + 8))
}

pub fn looks(d: &[u8]) -> bool {
    newest(d).is_some()
}

fn fix(d: &mut Vec<u8>, before: &[u8]) {
    if let Some((at, b)) = newest(before).and_then(|at| Some((at, block(d, at)?))) {
        let s = sum(d, b);
        put32(d, at, s);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (start, len) = newest(d).and_then(|at| block(d, at)).ok_or(problem!(Missing, "no whole copy of this save"))?;
    let species = Choices::new(&SPECIES.split(' ').zip(0..).map(|(n, i)| (n.to_string(), i)).collect::<Vec<_>>());
    let names: Vec<&str> = NAMES.split(' ').collect();
    let first = start + WARRIORS * WARRIOR;
    let there = (start + len - first) / POKEMON;
    let mut b = Builder::new(d);
    let mut row = 0;
    for warrior in (0..WARRIORS).map(|i| start + i * WARRIOR) {
        let name = names.get(usize::from(d[warrior])).copied().unwrap_or("Unknown");
        for i in 1..WARRIOR / 2 {
            let link = usize::from(le16(d, warrior + 2 * i));
            if link >= NOBODY || link >= there {
                continue;
            }
            row += 1;
            let (key, at) = (row.to_string(), first + link * POKEMON);
            b.info(&["Pokémon", &key, "Warrior"], name);
            b.pick_from(&["Pokémon", &key, "Species"], at, Kind::U32, &species);
            b.bits(&["Pokémon", &key, "Link"], at + 4, Kind::U32, 0, 15, 0, 0, FULL_LINK);
            for (stat, word, shift) in [("HP", 4, 15), ("Attack", 4, 20), ("Defense", 4, 25), ("Speed", 8, 0)] {
                b.bits(&["Pokémon", &key, stat], at + word, Kind::U32, shift, 5, 0, 0, 31);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 0x40000];
        for (at, saves) in PLACES.into_iter().zip([4u32, 3]) {
            let len = WARRIORS * WARRIOR + 2 * POKEMON;
            put32(&mut d, at + 4, (len as u32) << 9);
            put32(&mut d, at + 8, saves);
            d[at + 12..at + 22].copy_from_slice(b"TWL-P-VPYT");
            let start = at + HEAD;
            for w in 0..WARRIORS {
                d[start + w * WARRIOR] = 252;
                for i in 1..9 {
                    d[start + w * WARRIOR + 2 * i..][..2].copy_from_slice(&1000u16.to_le_bytes());
                }
            }
            d[start] = 0;
            d[start + 2..start + 4].copy_from_slice(&0u16.to_le_bytes());
            d[start + WARRIOR] = 8;
            d[start + WARRIOR + 2..start + WARRIOR + 4].copy_from_slice(&1u16.to_le_bytes());
            for (i, (kind, link)) in [(0u32, 915u32), (0x14, 795)].into_iter().enumerate() {
                let p = start + WARRIORS * WARRIOR + i * POKEMON;
                put32(&mut d, p, kind);
                put32(&mut d, p + 4, link | 0x1EF7_8000);
                put32(&mut d, p + 8, 0x90F);
            }
            let s = sum(&d, (start, len));
            put32(&mut d, at, s);
        }
        d
    }

    #[test]
    fn links_and_ivs_of_the_newer_copy() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold(KIND, &d, 30);
        let oichi = &doc.view["Pokémon"]["2"];
        assert_eq!((&oichi["Warrior"], &oichi["Species"], &oichi["Link"], &oichi["Speed"]), (&json!("Oichi"), &json!("Jigglypuff"), &json!(795), &json!(15)));
        for (key, v) in [("Species", json!("Rayquaza")), ("Link", json!(FULL_LINK)), ("Defense", json!(31)), ("Speed", json!(0))] {
            doc.view["Pokémon"]["2"][key] = v;
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!((newest(&out), &out[PLACES[1]..]), (Some(PLACES[0]), &d[PLACES[1]..]));
        let again = &parse(&out).unwrap().view["Pokémon"]["2"];
        assert_eq!((&again["Species"], &again["Link"], &again["HP"], &again["Defense"], &again["Speed"]), (&json!("Rayquaza"), &json!(FULL_LINK), &json!(15), &json!(31), &json!(0)));
        doc.view["Pokémon"]["2"]["Link"] = json!(FULL_LINK + 1);
        assert!(doc.to_bytes().is_err());
    }

    #[test]
    fn a_broken_copy_leaves_the_other() {
        let mut d = sample();
        d[PLACES[0] + 100] ^= 1;
        assert_eq!(newest(&d), Some(PLACES[1]));
        d[PLACES[1] + 100] ^= 1;
        assert!(!looks(&d) && parse(&d).is_err());
        assert!(!looks(&d[..PLACES[0] + 20]));
    }
}
