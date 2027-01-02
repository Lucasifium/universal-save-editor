//! PC games with a small binary save of their own: a list of named or fixed values, read in one
//! short file each.

use super::Format;
use serde_json::Value;
use std::sync::Arc;

mod abuse;
pub mod abyss_odyssey;
mod airline_tycoon;
mod assassins_creed_2;
mod auryn_quest;
mod avatar;
mod awe_adventures;
mod behind_the_frame;
mod blake_stone;
mod blazblue_cf;
mod blood_omen_2;
mod carmageddon_2;
mod castles2;
mod city_car_driving2;
mod conspiracy_wmd;
mod constantine;
mod cthulhu_wasted_land;
mod cybermage;
mod deaths_gambit;
mod deathwatch;
pub mod deus_ex_hr;
mod dinner_with_an_owl;
mod doom_legacy;
mod dreadout2;
mod fantasy_general;
mod first_light;
mod flatout;
mod ghost_recon;
mod gris;
mod gta_london;
mod heretic;
mod heroes1;
mod hidden_dangerous2;
mod hunting_unlimited;
mod jaws_unleashed;
mod journeyman_project;
mod king_of_fighters_13;
mod lands_of_lore;
mod little_big_adventure;
mod lzhuf;
mod mad_riders;
mod mad_trax;
mod magicka;
mod mayhem_brawler;
mod mechcommander;
mod doom3_bfg;
mod aliens_vs_predator;
mod forgive_me_father2;
mod gabriel_knight3;
mod mega_man_x8;
mod moria;
mod most_wanted_ten;
mod naruto_storm;
mod blood_knights;
mod darkness2;
mod pvz_replanted;
mod the_surge;
mod nascar_heat3;
mod ninja_gaiden_4;
mod one_piece_uwr;
mod operation_matriarchy;
mod outlast;
mod panzer_general;
mod privateer;
mod rage;
mod raptor;
mod raven_shield;
mod blur;
mod flatout_4;
mod worms_teams;
mod hardwar;
mod red_faction_guerrilla;
mod the_summoning;
mod rise_of_the_triad;
mod river_city_ransom;
mod sanguo_lizhi_zhuan_2;
mod serpent_isle;
mod skulls_of_the_shogun;
mod star_control2;
mod steamworld_dig2;
mod story_flags;
mod strahds_possession;
mod sudden_strike_4;
mod thea;
mod thea_2;
mod theos;
mod transport_tycoon;
pub mod two_worlds_2;
mod vip;
mod virtual_city;
mod virus_the_game;
mod walking_dead_si;
mod wild_eight;
mod wizardry7;
mod world_racing;
mod xin_shenqi_3;
mod zorro;

pub const READERS: &[Format] = &[
    (abuse::looks, abuse::parse),
    (airline_tycoon::looks, airline_tycoon::parse),
    (assassins_creed_2::looks, assassins_creed_2::parse),
    (auryn_quest::looks, auryn_quest::parse),
    (avatar::looks, avatar::parse),
    (awe_adventures::looks, awe_adventures::parse),
    (behind_the_frame::looks, behind_the_frame::parse),
    (blood_omen_2::looks, blood_omen_2::parse),
    (carmageddon_2::looks, carmageddon_2::parse),
    (city_car_driving2::looks, city_car_driving2::parse),
    (conspiracy_wmd::looks, conspiracy_wmd::parse),
    (constantine::looks, constantine::parse),
    (cthulhu_wasted_land::looks, cthulhu_wasted_land::parse),
    (cybermage::looks, cybermage::parse),
    (deaths_gambit::looks, deaths_gambit::parse),
    (deathwatch::looks, deathwatch::parse),
    (abyss_odyssey::looks, abyss_odyssey::parse),
    (blazblue_cf::looks, blazblue_cf::parse),
    (deus_ex_hr::looks, deus_ex_hr::parse),
    (dinner_with_an_owl::looks, dinner_with_an_owl::parse),
    (dreadout2::looks, dreadout2::parse),
    (doom_legacy::looks, doom_legacy::parse),
    (fantasy_general::looks, fantasy_general::parse),
    (flatout::looks, flatout::parse),
    (ghost_recon::looks, ghost_recon::parse),
    (gris::looks, gris::parse),
    (gta_london::looks, gta_london::parse),
    (heretic::looks, heretic::parse),
    (heroes1::looks, heroes1::parse),
    (hidden_dangerous2::looks, hidden_dangerous2::parse),
    (hunting_unlimited::looks, hunting_unlimited::parse),
    (jaws_unleashed::looks, jaws_unleashed::parse),
    (journeyman_project::looks, journeyman_project::parse),
    (king_of_fighters_13::looks, king_of_fighters_13::parse),
    (lands_of_lore::looks, lands_of_lore::parse),
    (blood_knights::looks, blood_knights::parse),
    (darkness2::looks, darkness2::parse),
    (pvz_replanted::looks, pvz_replanted::parse),
    (the_surge::looks, the_surge::parse),
    (naruto_storm::looks, naruto_storm::parse),
    (little_big_adventure::looks, little_big_adventure::parse),
    (mad_riders::looks, mad_riders::parse),
    (mad_trax::looks, mad_trax::parse),
    (magicka::looks, magicka::parse),
    (mayhem_brawler::looks, mayhem_brawler::parse),
    (doom3_bfg::looks, doom3_bfg::parse),
    (aliens_vs_predator::looks, aliens_vs_predator::parse),
    (forgive_me_father2::looks, forgive_me_father2::parse),
    (gabriel_knight3::looks, gabriel_knight3::parse),
    (mega_man_x8::looks, mega_man_x8::parse),
    (moria::looks, moria::parse),
    (most_wanted_ten::looks, most_wanted_ten::parse),
    (nascar_heat3::looks, nascar_heat3::parse),
    (ninja_gaiden_4::looks, ninja_gaiden_4::parse),
    (one_piece_uwr::looks, one_piece_uwr::parse),
    (operation_matriarchy::looks, operation_matriarchy::parse),
    (outlast::looks, outlast::parse),
    (panzer_general::looks, panzer_general::parse),
    (privateer::looks, privateer::parse),
    (rage::looks, rage::parse),
    (raven_shield::looks, raven_shield::parse),
    (blur::looks, blur::parse),
    (flatout_4::looks, flatout_4::parse),
    (worms_teams::looks, worms_teams::parse),
    (hardwar::looks, hardwar::parse),
    (red_faction_guerrilla::looks, red_faction_guerrilla::parse),
    (the_summoning::looks, the_summoning::parse),
    (rise_of_the_triad::looks, rise_of_the_triad::parse),
    (river_city_ransom::looks, river_city_ransom::parse),
    (sanguo_lizhi_zhuan_2::looks, sanguo_lizhi_zhuan_2::parse),
    (serpent_isle::looks, serpent_isle::parse),
    (skulls_of_the_shogun::looks, skulls_of_the_shogun::parse),
    (steamworld_dig2::looks, steamworld_dig2::parse),
    (story_flags::looks, story_flags::parse),
    (strahds_possession::looks, strahds_possession::parse),
    (sudden_strike_4::looks, sudden_strike_4::parse),
    (thea::looks, thea::parse),
    (thea_2::looks, thea_2::parse),
    (theos::looks, theos::parse),
    (transport_tycoon::looks, transport_tycoon::parse),
    (two_worlds_2::looks, two_worlds_2::parse),
    (vip::looks, vip::parse),
    (virtual_city::looks, virtual_city::parse),
    (virus_the_game::looks, virus_the_game::parse),
    (walking_dead_si::looks, walking_dead_si::parse),
    (wild_eight::looks, wild_eight::parse),
    (wizardry7::looks, wizardry7::parse),
    (world_racing::looks, world_racing::parse),
    (xin_shenqi_3::looks, xin_shenqi_3::parse),
    (zorro::looks, zorro::parse),
    (blake_stone::looks, blake_stone::parse),
    (castles2::looks, castles2::parse),
    (mechcommander::looks, mechcommander::parse),
    (raptor::looks, raptor::parse),
    (star_control2::looks, star_control2::parse),
    (first_light::looks, first_light::parse),
];

const ODD: &str = "This save has a layout that is not known yet.";

/// The letters a DOS game has above ASCII, from 0x80 on.
const DOS_LETTERS: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑ";

/// Text up to its zero, in the letters DOS used. None when it is empty or holds anything else.
fn dos_text(d: &[u8]) -> Option<String> {
    let own = d.split(|b| *b == 0).next().filter(|t| !t.is_empty())?;
    let letter = |b: &u8| match b {
        0x20..=0x7E => Some(char::from(*b)),
        0xE1 => Some('ß'),
        0x80.. => DOS_LETTERS.chars().nth(usize::from(b - 0x80)),
        _ => None,
    };
    own.iter().map(letter).collect::<Option<String>>().map(|t| t.trim_end().to_string())
}

/// Walks through a save one value after the other.
struct Walk<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Walk<'a> {
    fn new(d: &'a [u8]) -> Self {
        Walk { d, at: 0 }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// A whole number in groups of seven bits, the lowest first.
    fn varint(&mut self) -> Option<u64> {
        let mut out = 0;
        for shift in (0..63).step_by(7) {
            let b = self.u8()?;
            out |= u64::from(b & 0x7F) << shift;
            if b < 0x80 {
                return Some(out);
            }
        }
        None
    }

    fn utf8(&mut self, n: usize) -> Option<&'a str> {
        std::str::from_utf8(self.take(n)?).ok()
    }

    /// Text the way .NET writes it: its length in groups of seven bits first.
    fn net_text(&mut self) -> Option<&'a str> {
        let n = self.varint()?;
        self.utf8(usize::try_from(n).ok()?)
    }

    /// Text after its length in four bytes.
    fn long_text(&mut self) -> Option<&'a str> {
        let n = self.u32()?;
        self.utf8(n as usize)
    }
}

/// The last step for a save whose content is a JSON text: every tag is the pointer to a value.
/// All other values keep the text the game wrote.
fn set_json(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let text = std::str::from_utf8(d).map_err(|_| ODD)?;
    let mut v: Value = serde_json::from_str(text).map_err(|_| ODD)?;
    for (at, now) in changes {
        *v.pointer_mut(at).ok_or(ODD)? = serde_json::from_str(now).map_err(|_| ODD)?;
    }
    *d = crate::json_text::rewrite(text, &v).ok_or(ODD)?.into_bytes();
    Ok(())
}
