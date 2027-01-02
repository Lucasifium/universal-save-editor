//! City Interactive's shooters on the F.E.A.R. engine (`Slot01.sav`): Terrorist Takedown 2 and 3,
//! Code of Honor 2, Armed Forces Corp., Wolfschanze 2 and others. The save is packed like that of
//! F.E.A.R., with other weapons and no medkits. Every soldier in a level has an ammo list too;
//! the player's is the one the display holds a copy of.

use super::fear::{bits, list, put_bits, text, values, MARK, VIEW};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

struct Game {
    kind: &'static str,
    /// How many kinds of ammo the game knows, and one that no other game with as many has.
    kinds: usize,
    own: &'static str,
    /// The game's name for the ammo, the name shown, and the most the game hands out.
    ammo: &'static [(&'static str, &'static str, i64)],
}

const GAMES: [Game; 8] = [
    Game {
        kind: "Terrorist Takedown 2 save",
        kinds: 35,
        own: "_Knife_M9_Bayonet_Stab",
        ammo: &[
            ("_45_ACP_x12", "HK SOCOM", 120),
            ("_5_45x39_M74_x30", "AKS-74", 240),
            ("_5_56x45_NATO_x30", "5.56x45 mm NATO", 240),
            ("_7_62x39_x30", "7.62x39 mm", 240),
            ("_9_19_Luger_x15", "9x19 mm", 150),
            ("_Pistol_MP-444_Bagira_9x18_x15", "MP-444 Bagira", 240),
            ("_Rifle_Famas_5_56x45_NATO_x30", "FAMAS", 240),
            ("_Rifle_HK_G36K_5_56x45_NATO_x30", "HK G36K", 240),
            ("_SMG_Calico_M950_9_19_Luger_x50", "Calico M950", 250),
            ("_SMG_HK_MP5SD_9_19_Luger_x30", "HK MP5SD", 360),
            ("_SMG_PP-19_Bizon_9x18_x64", "PP-19 Bizon", 240),
            ("_Knife_M9_Bayonet_Throw", tx("Throwing knives"), 10),
            ("_Grenade_Offensive_M67", tx("Grenades"), 10),
            ("_Grenade_Stun_Flashbang", tx("Flashbangs"), 10),
        ],
    },
    Game {
        kind: "Terrorist Takedown 3 save",
        kinds: 66,
        own: "ZombieBoss_Melee",
        ammo: &[
            ("_Sig_Sauer_9_19_Parabellum_x15", "SIG Sauer", 165),
            ("_M4_5_56x45_NATO_x30", "M4", 330),
            ("_M4_Sniper_5_56x45_NATO_x30", tx("M4 with scope"), 330),
            ("_L96_7_62x51_NATO_x5", "L96", 35),
            ("_SMG_HK_MP5SD_9_19_Luger_x30", "HK MP5SD", 390),
            ("_SMG_HK_MP5SD_9_19_Luger_x30_sil", tx("HK MP5SD with silencer"), 390),
            ("_Grenade_M67_halfdmg", tx("Grenades"), 10),
            ("_Grenade_Flashbang", tx("Flashbangs"), 5),
        ],
    },
    Game {
        kind: "Code of Honor 2 save",
        kinds: 29,
        own: "_136_Luncher_Eryx",
        ammo: &[
            ("_Pistol_Beretta_92Fs_9x19_Luger_x15", "Beretta 92FS", 150),
            ("_Rifle_Famas_5_56x45_NATO_x30", "FAMAS", 300),
            ("_5_56x45_NATO_x30", "5.56x45 mm NATO", 300),
            ("_7_62x51_NATO_x20", "FN FAL", 180),
            ("_SMG_HK_MP5SD_9_19_Luger_x30", "HK MP5SD", 360),
            ("_SMG_PP-19_Bizon_9x18_x64", "PP-19 Bizon", 384),
            ("_12_Gauge_Buckshot_Shells_x8", tx("Shotgun shells"), 120),
            ("_Grenade_Offensive_M67", tx("Grenades"), 15),
        ],
    },
    Game {
        kind: "Armed Forces Corp. save",
        kinds: 34,
        own: "_SMG_HK_MP5N_9_19_Luger_x30_uber",
        ammo: &[
            ("_Sig_Sauer_9_19_Parabellum_x15", "SIG Sauer", 150),
            ("_Devil_357_Magnum_x6", ".357 Magnum", 250),
            ("_M4_5_56x45_NATO_x30", "M4", 300),
            ("_5_45x39_M74_x30", "AKS-74", 240),
            ("_5_56x45_NATO_x30", "5.56x45 mm NATO", 240),
            ("_Rifle_FN_Scar_5_56x45_NATO_x30", "FN SCAR", 240),
            ("_SMG_HK_MP5N_9_19_Luger_x30", "HK MP5N", 360),
            ("_SMG_HK_MP5SD_9_19_Luger_x30", "HK MP5SD", 360),
            ("_12_Gauge_Buckshot_Shells_x8", tx("Shotgun shells (8-round gun)"), 120),
            ("_12_Gauge_Buckshot_Shells_x10", tx("Shotgun shells (10-round gun)"), 120),
            ("_12_Gauge_Buckshot_Shells_x20", tx("Shotgun shells (20-round gun)"), 120),
            ("_Grenade_Offensive_M67", tx("Grenades"), 10),
            ("_Grenade_Flashbang", tx("Flashbangs"), 4),
        ],
    },
    Game {
        kind: "Wolfschanze 2 save",
        kinds: 29,
        own: "_7_92x33_x30",
        ammo: &[
            ("_9_19_Luger_x15", "Luger", 150),
            ("_5_56x45_x5", "Karabiner 98k", 250),
            ("_Kar98_ZF39_5_56x45_x5", tx("Karabiner 98k with scope"), 250),
            ("_9x19_x32", "MP 40", 300),
            ("_7_92x33_x30", "StG 44", 300),
            ("_60x150_x1", "Panzerfaust", 1),
            ("_sten_9x19_x32", "Sten", 300),
            ("_PPSh_7_62x25_x71", "PPSh-41", 321),
            ("_Tokariev_7_62x54_x10", "SVT-40", 250),
            ("_Nagant_7_62x54_x5", "Mosin-Nagant", 250),
            ("_Diektariew_7_62x54_x47", "DP-28", 250),
            ("_Grenade_Offensive_M67", tx("Grenades"), 10),
            ("_Grenade_Flashbang", tx("Flashbangs"), 5),
        ],
    },
    Game {
        kind: "The Royal Marines Commando save",
        kinds: 42,
        own: "_Webley_455x6",
        ammo: &[
            ("_Webley_455x6", "Webley Mk VI", 50),
            ("_Lee_Enfield_303_Mk_VII_SAA_Ballx10", "Lee-Enfield", 250),
            ("_Thompson_45_ACPx100", "Thompson", 300),
            ("_Winchester_44x40_x6", "Winchester", 100),
            ("_De_Lisle_45_ACPx11", "De Lisle", 100),
            ("_Bren_MKII_7_62x51_x30", "Bren", 300),
            ("_9_19_Luger_x15", "Luger", 60),
            ("_9x19_x32", "MP 40", 250),
            ("_5_56x45_x5", "Karabiner 98k", 200),
            ("_Kar98_ZF39_5_56x45_x5", tx("Karabiner 98k with scope"), 200),
            ("_60x150_x1", "Panzerfaust", 1),
            ("_Flammenwerfer", tx("Flamethrower"), 150),
            ("_Grenade_Enfield", tx("Rifle grenades"), 15),
            ("_Stiehlhandgranate", tx("Stick grenades"), 5),
            ("_Smoke_Grenade", tx("Smoke grenades"), 5),
        ],
    },
    Game {
        kind: "Operation Thunderstorm save",
        kinds: 28,
        own: "_Bajonett_S84_98_Stab",
        ammo: &[
            ("_9_19_Luger_x15", "Luger", 150),
            ("_5_56x45_x5", "Karabiner 98k", 250),
            ("_Kar98_ZF39_5_56x45_x5", tx("Karabiner 98k with scope"), 250),
            ("_9x19_x32", "MP 40", 250),
            ("_7_92x33_x30", "StG 44", 250),
            ("_60x150_x1", "Panzerfaust", 1),
            ("_sten_9x19_x32", "Sten", 250),
            ("_Stiehlhandgranate", tx("Stick grenades"), 10),
        ],
    },
    Game {
        kind: "Battlestrike: Shadow of Stalingrad save",
        kinds: 38,
        own: "_PPSh_7_62x25_x71",
        ammo: &[
            ("_9_19_Luger_x15", "Luger", 150),
            ("_PPSh_7_62x25_x71", "PPSh-41", 321),
            ("_Tokariev_7_62x54_x10", "SVT-40", 250),
            ("_Nagant_7_62x54_x5", "Mosin-Nagant", 250),
            ("_Diektariew_7_62x54_x47", "DP-28", 250),
            ("_9x19_x32", "MP 40", 250),
            ("_5_56x45_x5", "Karabiner 98k", 250),
            ("_Kar98_ZF39_5_56x45_x5", tx("Karabiner 98k with scope"), 250),
            ("_Stiehlhandgranate", tx("Stick grenades"), 10),
            ("_Smoke_Grenade", tx("Smoke grenades"), 15),
        ],
    },
];

/// The engine's version is 301 to 304 in these games and 2002 in F.E.A.R. itself.
pub fn looks(d: &[u8]) -> bool {
    let mark = MARK.to_le_bytes();
    d.len() > 13 && (0x2D..=0x30).contains(&d[0]) && d[1..4] == [1, 0, 0] && d[4..8] == mark && d[8] == 1 && d[9..13] == mark
}

/// Where the player's state is, in bits from the start of the file.
#[derive(PartialEq, Debug)]
struct Player {
    game: usize,
    /// Health beside the gear, then in the level; the most of it follows the latter.
    gear: usize,
    body: usize,
    /// The display's health, damage, armor, most health, most armor and ammo.
    view: usize,
    ammo: Vec<(String, usize)>,
}

fn game_of(ammo: &[(String, usize)]) -> Option<usize> {
    GAMES.iter().position(|g| g.kinds == ammo.len() && ammo.iter().any(|a| a.0 == g.own))
}

fn lengths(v: &[Range<usize>], from: usize, want: &[usize]) -> bool {
    v.get(from..from + want.len()).is_some_and(|v| v.iter().zip(want).all(|(r, n)| r.len() == *n))
}

fn find(d: &[u8]) -> Option<Player> {
    let v = values(d);
    let word = |r: &Range<usize>| bits(d, r.start, 32);
    let float = |r: &Range<usize>| f32::from_bits(word(r));
    for (at, r) in v.iter().enumerate() {
        let screen = r.start + VIEW;
        if r.len() < 16_000 || bits(d, r.start, 16) as usize + 16 != r.len() || at < 29 {
            continue;
        }
        // The gear ends with a name, then slow motion, a flag, the most of it, its rate, two
        // more, and health and armor.
        if text(d, &v[at - 29]).as_deref() != Some("Default") || !lengths(&v, at - 28, &[32, 1, 32, 32, 1, 8, 32, 32]) {
            continue;
        }
        let ammo = (at..v.len()).find_map(|i| list(d, &v, i, 32).filter(|l| game_of(l).is_some()))?;
        let same = ammo.iter().enumerate().all(|(k, a)| bits(d, screen + 32 * (5 + k), 32) == bits(d, a.1, 32));
        let [now, most] = [0, 3].map(|k| bits(d, screen + 32 * k, 32));
        let body = (at + 1..at + 80).find(|&k| lengths(&v, k, &[32; 4]) && float(&v[k + 1]) == most as f32 && (float(&v[k]) - now as f32).abs() <= 2.0)?;
        if !same || (float(&v[at - 22]) - now as f32).abs() > 2.0 {
            return None;
        }
        return Some(Player { game: game_of(&ammo)?, gear: v[at - 22].start, body: v[body].start, view: screen, ammo });
    }
    None
}

/// The player's values on their own: health, then the ammo.
fn take(d: &[u8], p: &Player) -> Vec<u8> {
    [p.gear].into_iter().chain(p.ammo.iter().map(|a| a.1)).flat_map(|at| bits(d, at, 32).to_le_bytes()).collect()
}

/// Writes the values that changed back to every place the game keeps them.
fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    let mut o = d.to_vec();
    let Some(p) = find(d) else { return o };
    for (k, (a, b)) in take(d, &p).chunks_exact(4).zip(new.chunks_exact(4)).enumerate() {
        let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if a == b {
            continue;
        }
        if k == 0 {
            put_bits(&mut o, p.gear, 32, v);
            put_bits(&mut o, p.body, 32, v);
            put_bits(&mut o, p.view, 32, f32::from_bits(v) as u32);
        } else {
            put_bits(&mut o, p.ammo[k - 1].1, 32, v);
            put_bits(&mut o, p.view + 32 * (4 + k), 32, v);
        }
    }
    o
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = find(d).ok_or(problem!(NoPlayer, "The player was not found in this save"))?;
    let game = &GAMES[p.game];
    let inner = take(d, &p);
    let mut b = Builder::new(&inner);
    let most = i64::from(bits(d, p.view + 32 * 3, 32));
    b.ranged(&[tx("Player"), tx("Health")], 0, Kind::F32, 1, most);
    b.info(&[tx("Player"), tx("Max health")], most);
    for (id, name, cap) in game.ammo {
        if let Some(k) = p.ammo.iter().position(|a| a.0 == *id) {
            b.ranged(&[tx("Ammo"), name], 4 + 4 * k, Kind::I32, 0, *cap);
        }
    }
    b.inside(d, put);
    Ok(b.finish(game.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::super::fear::tests::Packed;
    use super::*;
    use serde_json::json;

    /// A save with a soldier's ammo list, then the player's gear, display, body and ammo.
    fn sample(game: &Game) -> Vec<u8> {
        let mut p = Packed::default();
        p.value(32, 0x130);
        p.value(8, 1);
        let mut names: Vec<String> = game.ammo.iter().map(|a| a.0.to_string()).collect();
        if !names.iter().any(|n| n == game.own) {
            names.push(game.own.into());
        }
        (names.len()..game.kinds).for_each(|k| names.push(format!("Melee_{k}")));
        let ammo = |p: &mut Packed, held: &dyn Fn(usize) -> u32| {
            p.value(8, names.len() as u32);
            for (k, n) in names.iter().enumerate() {
                p.text(n);
                p.value(32, held(k));
            }
        };
        ammo(&mut p, &|_| 500);
        p.text("Default");
        p.floats(&[10.0]);
        p.value(1, 0);
        p.floats(&[10.0, 0.35]);
        p.value(1, 1);
        p.value(8, 0);
        p.floats(&[84.02, 0.0]);
        (0..20).for_each(|_| p.value(8, 0));
        let held = |k: usize| k as u32 % 4;
        let len = 17_000;
        p.bits(16, len - 16);
        p.bits(8, 3);
        [84, 0, 0, 160, 0].iter().for_each(|v| p.bits(32, *v));
        (0..names.len()).for_each(|k| p.bits(32, held(k)));
        (VIEW + 32 * (5 + names.len())..len as usize).for_each(|_| p.bits(1, 0));
        p.bits(32, MARK);
        p.value(8, 0);
        p.floats(&[84.85, 160.0, 0.0, 0.0]);
        ammo(&mut p, &held);
        p.0.truncate(p.1.div_ceil(8));
        p.0
    }

    #[test]
    fn every_game_is_told_apart_and_writes_every_copy() {
        for (g, game) in GAMES.iter().enumerate() {
            let d = sample(game);
            assert!(looks(&d) && !super::super::fear::looks(&d));
            let mut doc = reader::fmt::parse_binary(&d).unwrap();
            assert_eq!(doc.kind_name, game.kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            let (_, name, cap) = game.ammo[1];
            assert_eq!(doc.view["Ammo"][name], 1);
            doc.set("/Player/Health", json!(160)).unwrap();
            let path = format!("/Ammo/{name}");
            assert!(doc.set(&path, json!(cap + 1)).is_err() && doc.set("/Player/Health", json!(161)).is_err());
            doc.set(&path, json!(cap)).unwrap();
            let o = doc.to_bytes().unwrap();
            let p = find(&o).unwrap();
            assert_eq!((p.game, o.len()), (g, d.len()));
            assert_eq!([p.gear, p.body].map(|at| f32::from_bits(bits(&o, at, 32))), [160.0; 2]);
            assert_eq!([0, 6].map(|k| i64::from(bits(&o, p.view + 32 * k, 32))), [160, cap]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Slot01.sav", &sample(&GAMES[2]), 20);
    }

    #[test]
    fn a_save_without_a_player_is_refused() {
        let d = sample(&GAMES[0]);
        assert!(parse(&d[..2000]).is_err());
    }
}
