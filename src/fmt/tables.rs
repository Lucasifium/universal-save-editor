//! Console saves that are one plain table of values, described whole by a text file in `tables/`:
//! how to know the save, how its checksum is made, and every value. Adding a game is adding its
//! file to the folder and to `TEXTS`.
//!
//! Lines that start with `!` tell the save apart. Numbers are hexadecimal unless noted.
//! - `!kind|Name save`: the kind of the save, as the game's screen asks for it.
//! - `!size|1dc0`: how long the save is (several lines: any of them). `!size|1000|20000`: from 0x1000 to 0x20000.
//! - `!find|1111bbaa`: the values count from where these bytes are, which must be one place only. The checks
//!   still count from the start of the save, and there are no slots, copies or sums.
//! - `!big`: numbers are big-endian.
//! - `!slots|400|3|80`: three (decimal) equal slots of 0x400 bytes, the first at 0x80 (0 when left
//!   out); everything below counts from the start of each, and a slot that doesn't pass the
//!   checks is empty. `|28,24` names two places the first can be at, by the game's edition.
//! - `!part|4`: another set of slots in the same save, laid out by the lines below it; the first is
//!   shown as slot 4 (decimal).
//! - `!used|808|ac`: a slot is empty when the u32 at 0x808, 0xac further on for each next slot
//!   and counted from the start of the file, is 0. A last `|u16` or `|u8` reads less.
//! - `!copy|2000|400`: a second copy of the save's (or slot's) first 0x400 bytes, 0x2000 bytes on.
//!   A copy that was the same before an edit is the same after it. `|9|100` after it says that there
//!   are nine (decimal) such copies, each as far on again, and that they start 0x100 into the save.
//! - `!newest|14|u32|2|2b40`: the save (or each slot) is kept two (decimal) times, 0x2b40 bytes apart, and
//!   the games write them in turn. The one to go by is the good one with the highest number at 0x14, and only
//!   that one is changed. Everything else counts from its start.
//! - `!game`: played without an emulator, so the note says to close the game.
//! - `!mask|5a`: every byte is kept combined (XOR) with 0x5a. Checks and checksums go by the bytes
//!   in the file, values by what they stand for.
//! - `!minus|bf`: the same for a save whose bytes are kept as 0xbf minus what they stand for.
//! - `!cipher|tekken`: the save is scrambled the way `ciphers` describes, with its own checksum.
//!   Everything below it, checks included, is about the plain save. It goes with none of the
//!   mask, slot, copy and sum lines.
//! - `!pak|NDN`: a Nintendo 64 game whose save is a note on a Controller Pak, with the start of its
//!   game code (several with commas). `!size` is that of the note.
//! - `!any|4|80`: something from 4 to 0x80 isn't zero.
//! - `!text|0|AC04` and `!is|0|00ff0100`: what must be at an offset.
//! - `!cartridge`: the save of a cartridge, which never starts like a block of a PlayStation memory card.
//! - `!le|1008|u32|99|8|40`: 40 (decimal) numbers, 8 bytes apart, that must be at most 99 (decimal).
//! - `!not|62a|u16`: a number that can't be 0. `!has|ACT`: a text that must be somewhere in the save.
//! - `!sum|u32|u8|10|4b10|c`: the sum of all bytes from 0x10 to 0x4b10, kept as a u32 at 0xc. `!negsum`
//!   makes the total zero instead, `!xor` combines without adding, and a last `|1234` is added
//!   (or combined) at the end. `!signed` adds the bytes as numbers from -128 to 127.
//! - `!skip|284|4`: bytes that the sums above leave out.
//! - `!placesum|u16|u8|0|2540|2540`: the sum of all numbers, each times its place (the first counts 0 times).
//! - `!crc16arc|0|ffe|ffe|ffff`: the CRC-16 of ARC archives that starts at 0xffff, as a u16. Its own place counts as zero.
//! - `!ip|0|13fe|13fe`: the checksum of internet packets, a u16 of the u16s from 0 to 0x13fe. Its own place counts as zero.
//!   `!ipraw|a|1000|8|494b` starts from 0x494b and leaves the bits of the result as they are.
//! - `!crc16|2|9400|0`: a CRC-16 (0x1021, all bits set at the start and turned over at the end), a u16.
//!   `!x25` is the same with the lowest bit first.
//! - `!crc16r|1017|0|13618|1a88`: the CRC-16 that takes the lowest bit first (0xA001), started from
//!   0x1017 and with its own two bytes counted as zero.
//! - `!adler|10|11b8|0`: zlib's Adler-32, a u32.
//! - `!crc32|20|d6b0|c`, `!md5|20|d6b0|10`: the same for these two, `!crc32n` with every bit turned
//!   over (`!crc32|20|d6b0|c|1234` combined with 0x1234, and
//!   a last `|fffffff8` starts from there) and `!md5r` with its 16 bytes in reverse. Checksums are written in the order given.
//!   `!crc32z|40|2340|2088` starts from 0 too, ends with every bit turned over and counts its own
//!   place as zero.
//!   `!md5z` is an MD5 that also counts its own place as zero.
//! - `!turnxor|a|4e|0|30f`: starts from 0x30f, and for each byte turns a u16 left by one bit and then
//!   combines it (XOR) with the byte.
//! - `!xorplace|0|1c4|10`: for each byte, combines a u32 (XOR) with it and then adds the byte's place.
//!   Its own four bytes count as zero.
//! - `!xorshift|10|a4c|a4c`: every byte, moved up by its place from 0 to 23 bits (then from 0 again),
//!   combined (XOR) into a u32.
//! - `!carrysum|0|7fa|7fc`: a u16 for which the two bytes from each place on are added as one number,
//!   and what goes over 65,535 counts as 1 in the next step.
//! - `!twinsum|4|944|0`: the sum of the bytes as numbers from -128 to 127, a u16, and behind it
//!   the same with every bit turned over. Its own four bytes count as -2, as they add up to that.
//! - `!pagesum|0|1600|80`: from 0 to 0x1600, the last byte of every 0x80 is the sum of the others.
//! - `!roadrash|4|a0|0`: Road Rash's u32: the sum of the bytes, that of the odd places less that of the even ones,
//!   and the sum of each byte times how many are left.
//! - `!u16bytes|48|16880|40`: the sum of all u16s, kept as two u32s at 0x40: its second byte, then its first.
//! - `!mc02|20b4|67c9|20a4`: the sum in EA's MC02 files, a u32.
//! - `!crc32?|…`: with a `?` after its name, a checksum that some saves go without. It is made again only
//!   where it was right.
//!   `!crc16b` is a CRC-16 that goes from the last byte to the first, and `!evermore` the checksum of
//!   Secret of Evermore. `!crc32m` takes the highest bit first and starts from 0. `!sha1|38|1ce4|24` is a SHA-1
//!   and `!crc8|1|4c4|0` a CRC-8 (0x07), one byte.
//!   `!ccitt` is `!crc16` without the turning over, and a last `|3a3a` starts it from there. These two and the CRC-32s can count the end and
//!   the checksum's place from the end of the save: `-4`, or `-0` for the end itself.
//! - `!whole`: the checks and checksums below this line are of the whole file, not of each slot.
//!   The checksums are written after those of the slots.
//!
//! The values follow as in `layouts`: `@list|0=Off|1=On` and `Group>Name|offset|type|limits`, where
//! a fifth part names further offsets that hold a copy (`2150/8`: an eighth of it). `%Characters|3b58|188|Ann=0|Bob=4` starts a
//! block that is read once for each name, at 0x3b58 + 0x188 × its number (decimal); `%` ends it.
//! `|@who:0:u32` before the names calls a record after the list `who` when the number at its start
//! is in it, and `|$38` after the names calls it after the UTF-16 text at 0x38 (`$8:38` for UTF-8) and leaves
//! out one without. `?4|u32|4` right after leaves out the ones where the number at 4 is 0 or more than 4.
//! Two more types: `u8?2` is a yes or no where anything but 0 is a yes and 2 is what a yes writes,
//! and `u32*1ff` is a set of flags that can be emptied or filled as one.
//! `&Items|abe0|8|500|items|0|u16|2|u16|1..99` is a bag of up to 500 (decimal) entries, 8 bytes
//! apart: the id at 0 is named by the list `items` and the count at 2 can be 1 to 99. An entry
//! with no name in the list or no count is left out. With `#` for a list, items are named after
//! their id. A last `|1` says that the counts are 1 byte apart when they are in a list of their own.
//! Limits come from a published source. Without one the upper limit is `*`, or `*9999` when a higher number
//! would fail the checks above. `-` is shown, but not changed.

use std::borrow::Cow;
use std::collections::HashMap;

use super::bytes::le16_or_0;
use super::ciphers::Cipher;
use super::fields::{Builder, Checksum, Kind};
use super::layouts::{hex, value, Lists};
use super::mpk;
use super::sums::{adler32, crc16_arc, crc16_ccitt, crc16_x25, crc32_msb, crc32_raw};
use crate::tree::TreeDoc;

const TEXTS: &[&str] = &[
    include_str!("tables/ace_combat_2.txt"),
    include_str!("tables/activision_anthology.txt"),
    include_str!("tables/airforce_delta.txt"),
    include_str!("tables/alon_dar.txt"),
    include_str!("tables/alone_in_the_dark.txt"),
    include_str!("tables/alone_in_the_dark_2.txt"),
    include_str!("tables/alone_in_the_dark_3.txt"),
    include_str!("tables/alter_echo.txt"),
    include_str!("tables/ape_escape.txt"),
    include_str!("tables/arc_the_lad.txt"),
    include_str!("tables/armored_core.txt"),
    include_str!("tables/armored_core_2.txt"),
    include_str!("tables/armored_core_2_another_age.txt"),
    include_str!("tables/armored_core_master_of_arena.txt"),
    include_str!("tables/armored_core_project_phantasma.txt"),
    include_str!("tables/asterix_xxl_2.txt"),
    include_str!("tables/azure_dreams.txt"),
    include_str!("tables/bakugan.txt"),
    include_str!("tables/baten_kaitos.txt"),
    include_str!("tables/baten_kaitos_hd.txt"),
    include_str!("tables/baten_kaitos_origins.txt"),
    include_str!("tables/battlestar_galactica.txt"),
    include_str!("tables/beat_down.txt"),
    include_str!("tables/bladestorm_nightmare.txt"),
    include_str!("tables/blue_dragon_awakened_shadow.txt"),
    include_str!("tables/blue_stinger.txt"),
    include_str!("tables/boktai.txt"),
    include_str!("tables/boktai_2.txt"),
    include_str!("tables/bounty_hunter.txt"),
    include_str!("tables/bowsers_inside_story.txt"),
    include_str!("tables/brain_lord.txt"),
    include_str!("tables/breath_of_fire.txt"),
    include_str!("tables/breath_of_fire_2.txt"),
    include_str!("tables/breath_of_fire_2_gba.txt"),
    include_str!("tables/breath_of_fire_dragon_quarter.txt"),
    include_str!("tables/breath_of_fire_gba.txt"),
    include_str!("tables/budokai_tenkaichi_3.txt"),
    include_str!("tables/bujingai.txt"),
    include_str!("tables/c_12.txt"),
    include_str!("tables/cabelas_big_game_hunter.txt"),
    include_str!("tables/caesar_2.txt"),
    include_str!("tables/champions_of_norrath.txt"),
    include_str!("tables/chaos_legion.txt"),
    include_str!("tables/chibi_robo.txt"),
    include_str!("tables/chibi_robo_zip_lash.txt"),
    include_str!("tables/children_of_mana.txt"),
    include_str!("tables/code_geass.txt"),
    include_str!("tables/cool_boarders_2001.txt"),
    include_str!("tables/covert_ops.txt"),
    include_str!("tables/custom_robo_arena.txt"),
    include_str!("tables/dark_cloud_2.txt"),
    include_str!("tables/dave_mirra_bmx.txt"),
    include_str!("tables/days_358.txt"),
    include_str!("tables/ddr_supernova.txt"),
    include_str!("tables/dead_aim.txt"),
    include_str!("tables/dead_to_rights_gc.txt"),
    include_str!("tables/dead_to_rights_ps2.txt"),
    include_str!("tables/def_jam_vendetta.txt"),
    include_str!("tables/desperados.txt"),
    include_str!("tables/devil_kings.txt"),
    include_str!("tables/devil_survivor.txt"),
    include_str!("tables/devil_survivor_2.txt"),
    include_str!("tables/digimon_dawn_and_dusk.txt"),
    include_str!("tables/digimon_ds.txt"),
    include_str!("tables/digital_devil_saga.txt"),
    include_str!("tables/digital_devil_saga_2.txt"),
    include_str!("tables/disgaea_5.txt"),
    include_str!("tables/dinosaur_king.txt"),
    include_str!("tables/donkey_konga.txt"),
    include_str!("tables/donkey_konga_2.txt"),
    include_str!("tables/donkey_konga_3.txt"),
    include_str!("tables/dragon_ball_heroes.txt"),
    include_str!("tables/dragon_quest_4.txt"),
    include_str!("tables/dragon_quest_4_nes.txt"),
    include_str!("tables/dragon_quest_5.txt"),
    include_str!("tables/dragon_view.txt"),
    include_str!("tables/dragon_warrior.txt"),
    include_str!("tables/dragon_warrior_2.txt"),
    include_str!("tables/dragonbone_staff.txt"),
    include_str!("tables/driv3r_pc.txt"),
    include_str!("tables/drone_tactics.txt"),
    include_str!("tables/duelists_of_the_roses.txt"),
    include_str!("tables/duke_nukem_64.txt"),
    include_str!("tables/dynasty_warriors_3_xl.txt"),
    include_str!("tables/dynasty_warriors_4_xl.txt"),
    include_str!("tables/dynasty_warriors_5.txt"),
    include_str!("tables/dynasty_warriors_5_empires.txt"),
    include_str!("tables/dynasty_warriors_5_xl.txt"),
    include_str!("tables/dynasty_warriors_5_xl_japan.txt"),
    include_str!("tables/earthbound.txt"),
    include_str!("tables/earthbound_beginnings.txt"),
    include_str!("tables/elemental_gimmick_gear.txt"),
    include_str!("tables/evolution_2_dreamcast.txt"),
    include_str!("tables/evolution_dreamcast.txt"),
    include_str!("tables/extermination.txt"),
    include_str!("tables/fatal_frame_2.txt"),
    include_str!("tables/feda.txt"),
    include_str!("tables/ff4_ds.txt"),
    include_str!("tables/fifa_street.txt"),
    include_str!("tables/final_fantasy_1_and_2.txt"),
    include_str!("tables/final_fantasy_4.txt"),
    include_str!("tables/final_fantasy_4_advance.txt"),
    include_str!("tables/final_fantasy_6_advance.txt"),
    include_str!("tables/final_fantasy_explorers.txt"),
    include_str!("tables/fire_emblem_warriors.txt"),
    include_str!("tables/force_unleashed.txt"),
    include_str!("tables/fist_of_mars.txt"),
    include_str!("tables/forbidden_memories.txt"),
    include_str!("tables/four_heroes_of_light.txt"),
    include_str!("tables/from_russia_with_love.txt"),
    include_str!("tables/from_the_abyss.txt"),
    include_str!("tables/front_mission_4.txt"),
    include_str!("tables/futurama_extras.txt"),
    include_str!("tables/galerians.txt"),
    include_str!("tables/genji.txt"),
    include_str!("tables/giga_zombie.txt"),
    include_str!("tables/gitaroo_man.txt"),
    include_str!("tables/global_defence_force.txt"),
    include_str!("tables/grand_prix_manager.txt"),
    include_str!("tables/grandia_3.txt"),
    include_str!("tables/great_greed.txt"),
    include_str!("tables/gta_2_dreamcast.txt"),
    include_str!("tables/gta_chinatown_wars.txt"),
    include_str!("tables/gungrave.txt"),
    include_str!("tables/harvest_moon_ds_cute.txt"),
    include_str!("tables/harvest_moon_fomt.txt"),
    include_str!("tables/harvest_moon_mfomt.txt"),
    include_str!("tables/herdy_gerdy.txt"),
    include_str!("tables/hoshigami.txt"),
    include_str!("tables/hot_shots_golf_3.txt"),
    include_str!("tables/hoyle_casino.txt"),
    include_str!("tables/hyrule_warriors.txt"),
    include_str!("tables/hyrule_warriors_definitive.txt"),
    include_str!("tables/hyrule_warriors_legends.txt"),
    include_str!("tables/illusion_of_gaia.txt"),
    include_str!("tables/inazuma_eleven.txt"),
    include_str!("tables/infamous.txt"),
    include_str!("tables/inuyasha_divine_jewel.txt"),
    include_str!("tables/jade_cocoon.txt"),
    include_str!("tables/jojo_all_star_battle.txt"),
    include_str!("tables/journey_to_jaburo.txt"),
    include_str!("tables/katamari_damacy.txt"),
    include_str!("tables/king_of_route_66.txt"),
    include_str!("tables/kings_field.txt"),
    include_str!("tables/kirby_64.txt"),
    include_str!("tables/kirbys_blowout_blast.txt"),
    include_str!("tables/klonoa_2.txt"),
    include_str!("tables/konung_2.txt"),
    include_str!("tables/kurukuru_kururin_a.txt"),
    include_str!("tables/kurukuru_kururin_b.txt"),
    include_str!("tables/lagoon.txt"),
    include_str!("tables/lagrange_point.txt"),
    include_str!("tables/last_bible.txt"),
    include_str!("tables/last_bible_2.txt"),
    include_str!("tables/layton_unwound_future.txt"),
    include_str!("tables/legaia_2.txt"),
    include_str!("tables/legend_of_korra.txt"),
    include_str!("tables/legacy_of_darkness.txt"),
    include_str!("tables/lego_racers.txt"),
    include_str!("tables/lego_star_wars_2.txt"),
    include_str!("tables/lego_star_wars_2_gc.txt"),
    include_str!("tables/lego_star_wars_gc.txt"),
    include_str!("tables/lego_star_wars_ps2.txt"),
    include_str!("tables/live_a_live.txt"),
    include_str!("tables/looney_tunes_collector_alert.txt"),
    include_str!("tables/looney_tunes_collector_revenge.txt"),
    include_str!("tables/lost_child.txt"),
    include_str!("tables/lost_in_blue.txt"),
    include_str!("tables/lost_kingdoms.txt"),
    include_str!("tables/lost_kingdoms_2.txt"),
    include_str!("tables/lost_kingdoms_2_japan.txt"),
    include_str!("tables/lufia_1.txt"),
    include_str!("tables/lufia_curse.txt"),
    include_str!("tables/luigis_mansion_2.txt"),
    include_str!("tables/luigis_mansion_2_hd.txt"),
    include_str!("tables/lunar_dragon_song.txt"),
    include_str!("tables/lunar_knights.txt"),
    include_str!("tables/mad_maestro.txt"),
    include_str!("tables/majoras_mask_3d.txt"),
    include_str!("tables/mario_and_luigi_paper_jam.txt"),
    include_str!("tables/maximo.txt"),
    include_str!("tables/mechwarrior_1989.txt"),
    include_str!("tables/medal_of_honor.txt"),
    include_str!("tables/medal_of_honor_frontline.txt"),
    include_str!("tables/medal_of_honor_underground.txt"),
    include_str!("tables/medievil.txt"),
    include_str!("tables/medievil_2.txt"),
    include_str!("tables/mega_man_11.txt"),
    include_str!("tables/mega_man_8.txt"),
    include_str!("tables/mega_man_battle_network.txt"),
    include_str!("tables/mega_man_x4.txt"),
    include_str!("tables/mega_man_x4_pc.txt"),
    include_str!("tables/mega_man_x5.txt"),
    include_str!("tables/mega_man_x6.txt"),
    include_str!("tables/mega_man_x8.txt"),
    include_str!("tables/mega_man_x_command_mission_gc.txt"),
    include_str!("tables/mega_man_x_command_mission_ps2.txt"),
    include_str!("tables/mega_man_xtreme.txt"),
    include_str!("tables/mega_man_xtreme_2.txt"),
    include_str!("tables/mega_man_zx.txt"),
    include_str!("tables/metroid_2.txt"),
    include_str!("tables/metropolis_street_racer.txt"),
    include_str!("tables/mike_tyson_boxing.txt"),
    include_str!("tables/miracle_warriors.txt"),
    include_str!("tables/monster_hunter_ps2.txt"),
    include_str!("tables/monster_rancher_2.txt"),
    include_str!("tables/monster_rancher_4.txt"),
    include_str!("tables/monster_rancher_advance.txt"),
    include_str!("tables/monster_rancher_advance_2.txt"),
    include_str!("tables/mother_3.txt"),
    include_str!("tables/motogp_3.txt"),
    include_str!("tables/naruto_clash_of_ninja_2.txt"),
    include_str!("tables/naruto_path_of_the_ninja.txt"),
    include_str!("tables/naruto_path_of_the_ninja_2.txt"),
    include_str!("tables/naruto_un2.txt"),
    include_str!("tables/nba_street_vol_2.txt"),
    include_str!("tables/obscure.txt"),
    include_str!("tables/nostalgia.txt"),
    include_str!("tables/omega_boost.txt"),
    include_str!("tables/ocarina_of_time_3d.txt"),
    include_str!("tables/one_piece_burning_blood.txt"),
    include_str!("tables/one_piece_gigant_battle.txt"),
    include_str!("tables/onimusha_2.txt"),
    include_str!("tables/onimusha_blade_warriors.txt"),
    include_str!("tables/onimusha_warlords.txt"),
    include_str!("tables/onimusha_warlords_pc.txt"),
    include_str!("tables/pac_man_world_2.txt"),
    include_str!("tables/parasite_eve_2.txt"),
    include_str!("tables/partners_in_time.txt"),
    include_str!("tables/picross_3d_round_2.txt"),
    include_str!("tables/pn03.txt"),
    include_str!("tables/pokemon_shuffle.txt"),
    include_str!("tables/polar_express.txt"),
    include_str!("tables/pride_fc.txt"),
    include_str!("tables/raidou_soulless_army.txt"),
    include_str!("tables/raidou_soulless_army_japan.txt"),
    include_str!("tables/ratchet_clank_vita.txt"),
    include_str!("tables/re_coded.txt"),
    include_str!("tables/ready_2_rumble_boxing.txt"),
    include_str!("tables/resident_evil_survivor.txt"),
    include_str!("tables/reunion.txt"),
    include_str!("tables/rhapsody_of_zephyr.txt"),
    include_str!("tables/rhythm_heaven_megamix.txt"),
    include_str!("tables/road_rash.txt"),
    include_str!("tables/road_rash_64.txt"),
    include_str!("tables/robot_wars.txt"),
    include_str!("tables/rocket_slime.txt"),
    include_str!("tables/rogue_trooper.txt"),
    include_str!("tables/rhapsody.txt"),
    include_str!("tables/rondo_of_swords.txt"),
    include_str!("tables/rumble_racing.txt"),
    include_str!("tables/rygar.txt"),
    include_str!("tables/saboteur.txt"),
    include_str!("tables/saga_1.txt"),
    include_str!("tables/saga_2.txt"),
    include_str!("tables/saga_3.txt"),
    include_str!("tables/samurai_western.txt"),
    include_str!("tables/samurai_western_europe.txt"),
    include_str!("tables/samurai_western_japan.txt"),
    include_str!("tables/sands.txt"),
    include_str!("tables/scott_pilgrim.txt"),
    include_str!("tables/secret_of_evermore.txt"),
    include_str!("tables/secret_of_the_stars.txt"),
    include_str!("tables/seventh_cross.txt"),
    include_str!("tables/shadow_hearts.txt"),
    include_str!("tables/shaman_king_spirits.txt"),
    include_str!("tables/shaman_king_spirits_2.txt"),
    include_str!("tables/shantae_seven_sirens.txt"),
    include_str!("tables/shaun_palmer.txt"),
    include_str!("tables/shining_force_neo.txt"),
    include_str!("tables/shinobido_2.txt"),
    include_str!("tables/shining_soul_2.txt"),
    include_str!("tables/shox.txt"),
    include_str!("tables/shrek_2.txt"),
    include_str!("tables/skyward_sword_hd.txt"),
    include_str!("tables/skyward_sword_wii.txt"),
    include_str!("tables/sly_cooper_1.txt"),
    include_str!("tables/sly_cooper_1_vita.txt"),
    include_str!("tables/sly_cooper_2.txt"),
    include_str!("tables/sly_cooper_2_vita.txt"),
    include_str!("tables/sly_cooper_3.txt"),
    include_str!("tables/sonic_2006.txt"),
    include_str!("tables/sonic_cd.txt"),
    include_str!("tables/sonic_cd_sega_cd.txt"),
    include_str!("tables/sonic_frontiers.txt"),
    include_str!("tables/sonic_rush_adventure.txt"),
    include_str!("tables/soul_blazer.txt"),
    include_str!("tables/speed_devils.txt"),
    include_str!("tables/speed_kings.txt"),
    include_str!("tables/spyhunter.txt"),
    include_str!("tables/spyro_2.txt"),
    include_str!("tables/spyro_dragonfly.txt"),
    include_str!("tables/spyro_heros_tail.txt"),
    include_str!("tables/star_ocean_last_hope.txt"),
    include_str!("tables/spyro_year_of_the_dragon.txt"),
    include_str!("tables/ssx.txt"),
    include_str!("tables/ssx_3.txt"),
    include_str!("tables/ssx_3_gamecube.txt"),
    include_str!("tables/ssx_pal.txt"),
    include_str!("tables/ssx_tricky.txt"),
    include_str!("tables/ssx_tricky_gamecube.txt"),
    include_str!("tables/star_fox_command.txt"),
    include_str!("tables/star_ocean.txt"),
    include_str!("tables/startropics.txt"),
    include_str!("tables/state_of_emergency.txt"),
    include_str!("tables/sticker_star.txt"),
    include_str!("tables/strange_journey.txt"),
    include_str!("tables/stuntman.txt"),
    include_str!("tables/suikoden.txt"),
    include_str!("tables/suikoden_3.txt"),
    include_str!("tables/suikoden_5.txt"),
    include_str!("tables/suikoden_tactics.txt"),
    include_str!("tables/summoner_2.txt"),
    include_str!("tables/sunny_garcia_surfing.txt"),
    include_str!("tables/super_bomberman_r.txt"),
    include_str!("tables/super_meat_boy.txt"),
    include_str!("tables/super_mario_64_ds.txt"),
    include_str!("tables/super_robot_wars_alpha.txt"),
    include_str!("tables/sushi_striker_3ds.txt"),
    include_str!("tables/sushi_striker_switch.txt"),
    include_str!("tables/sw_racer_dreamcast.txt"),
    include_str!("tables/sword_of_hope_2.txt"),
    include_str!("tables/syphon_filter_2.txt"),
    include_str!("tables/syphon_filter_3.txt"),
    include_str!("tables/tales_of_the_abyss.txt"),
    include_str!("tables/tekken_4.txt"),
    include_str!("tables/tenchu_wrath_of_heaven.txt"),
    include_str!("tables/terminator_3_redemption.txt"),
    include_str!("tables/terranigma.txt"),
    include_str!("tables/test_drive_6.txt"),
    include_str!("tables/time_busters.txt"),
    include_str!("tables/time_stalkers.txt"),
    include_str!("tables/tobu_tobu_girl.txt"),
    include_str!("tables/tokyo_bus_guide.txt"),
    include_str!("tables/tokyo_mirage_sessions.txt"),
    include_str!("tables/tokyo_xtreme_racer.txt"),
    include_str!("tables/tokyo_xtreme_racer_2.txt"),
    include_str!("tables/tokyo_xtreme_racer_zero.txt"),
    include_str!("tables/tomb_raider_chronicles_dreamcast.txt"),
    include_str!("tables/tony_hawk_2_dreamcast.txt"),
    include_str!("tables/transformers_devastation.txt"),
    include_str!("tables/tricolore_crises.txt"),
    include_str!("tables/unleashed_recompiled.txt"),
    include_str!("tables/turok_3.txt"),
    include_str!("tables/turok_n64.txt"),
    include_str!("tables/twewy.txt"),
    include_str!("tables/vandal_hearts_2.txt"),
    include_str!("tables/vexx.txt"),
    include_str!("tables/viewtiful_joe_2_ps2.txt"),
    include_str!("tables/vigilante_8_2nd_offense.txt"),
    include_str!("tables/virtua_tennis.txt"),
    include_str!("tables/way_of_the_samurai_2.txt"),
    include_str!("tables/wild_arms_3.txt"),
    include_str!("tables/wild_arms_5.txt"),
    include_str!("tables/wild_arms_alter_code_f.txt"),
    include_str!("tables/xenoblade_wii.txt"),
    include_str!("tables/yanya_caballista.txt"),
    include_str!("tables/yugioh_reshef.txt"),
    include_str!("tables/yugioh_sacred_cards.txt"),
    include_str!("tables/yugioh_worldwide.txt"),
    include_str!("tables/zelda_ii.txt"),
    include_str!("tables/zoids_legacy.txt"),
    include_str!("tables/zone_of_the_enders.txt"),
    include_str!("tables/zx_advent.txt"),
];

/// Choices in the tables that no screen has a word for.
#[cfg(test)]
const CHOICES: [&str; 7] = [
    crate::i18n::tx("Unlocked (15)"),
    crate::i18n::tx("Unlocked (255)"),
    crate::i18n::tx("Not beaten"),
    crate::i18n::tx("Beaten, no A+"),
    crate::i18n::tx("Beaten with A+"),
    crate::i18n::tx("Beaten, warp zone found"),
    crate::i18n::tx("Beaten with A+, warp zone found"),
];

struct Table {
    kind: &'static str,
    text: &'static str,
    sizes: Vec<std::ops::RangeInclusive<usize>>,
    /// Bytes that the values are counted from.
    find: Option<Vec<u8>>,
    big: bool,
    /// Bytes, how many, and where the first one can be.
    slots: Option<(usize, usize, Vec<usize>)>,
    /// The number the first slot is shown with.
    number: usize,
    /// Where each slot's own word about being in use is, how far apart they are, and its size.
    used: Option<(usize, usize, usize)>,
    mask: Mask,
    cipher: Option<Cipher>,
    /// The game codes of its notes on a Controller Pak.
    pak: Vec<&'static str>,
    copy: Option<Copies>,
    newest: Option<Newest>,
    checks: Vec<Check>,
    sums: Vec<Sum>,
    /// The same for the whole file, for a save with slots.
    file_checks: Vec<Check>,
    file_sums: Vec<Sum>,
    /// Bytes no added up checksum counts.
    skip: std::ops::Range<usize>,
}

/// How the bytes of a file are kept.
#[derive(Clone, Copy, PartialEq)]
enum Mask {
    None,
    Xor(u8),
    /// This number minus the byte.
    Minus(u8),
}

#[derive(Clone)]
enum Check {
    Cartridge,
    Is(usize, Vec<u8>),
    /// Where the number is and its size.
    Not(usize, usize),
    Any(usize, usize),
    Has(&'static str),
    Le { at: usize, size: usize, max: u64, stride: usize, count: usize },
}

#[derive(Clone)]
enum How {
    Add { unit: usize, negative: bool, signed: bool, plus: u32 },
    Places { unit: usize },
    Xor { unit: usize, plus: u32 },
    Crc16Arc { start: u16 },
    /// The u16s and `start` added up with every carry added back in, and each bit turned over or not.
    Ip { start: u16, turned: bool },
    Crc32 { start: u32, with: u32, high_first: bool },
    Crc8,
    Sha1,
    Crc16,
    Crc16Low { start: u16 },
    X25,
    Adler,
    /// From the last byte to the first, and starting from their number.
    Crc16Back,
    Evermore,
    Mc02,
    /// The sum of all u16s, its two lowest bytes written as a u32 each, the higher one first.
    U16Bytes,
    /// Started from 0 and turned over, with the checksum's own place as zero.
    Crc32Zero,
    /// Like `Crc16`, with the bits left as they are.
    Ccitt { start: u16 },
    /// Reversed, or with the checksum's own place as zero.
    Md5 { reversed: bool, zero: bool },
    /// Turned left by one bit before each byte is combined with it.
    TurnXor { start: u16 },
    /// Combined with each byte before that byte's place is added.
    XorPlace,
    XorShift,
    Twin,
    Carry,
    RoadRash,
}

/// Further copies of a part of the save, each `on` bytes after the one before it.
#[derive(Clone, Copy)]
struct Copies {
    on: usize,
    len: usize,
    times: usize,
    from: usize,
}

/// A save kept in several places that the game writes in turn: a number at `at` grows with each.
#[derive(Clone, Copy)]
struct Newest {
    at: usize,
    size: usize,
    times: usize,
    step: usize,
}

impl Copies {
    /// The part of the slot at `start` that is kept more than once.
    fn part(self, start: usize) -> std::ops::Range<usize> {
        start + self.from..start + self.from + self.len
    }

    /// Where the copies of a slot start that are the same as its own bytes.
    fn same(self, d: &[u8], start: usize) -> Vec<usize> {
        let part = self.part(start);
        let places = (1..=self.times).map(|i| part.start + i * self.on);
        places.filter(|&at| d.get(at..at + self.len).is_some_and(|c| d.get(part.clone()) == Some(c))).collect()
    }
}

#[derive(Clone)]
struct Sum {
    how: How,
    /// Some saves have no such checksum.
    optional: bool,
    from: usize,
    to: usize,
    at: usize,
    size: usize,
}

fn number(d: &[u8], at: usize, size: usize, big: bool) -> Option<u64> {
    let b = d.get(at..at.checked_add(size)?)?;
    let add = |n: u64, x: &u8| n << 8 | u64::from(*x);
    Some(if big { b.iter().fold(0, add) } else { b.iter().rev().fold(0, add) })
}

/// Bytes written as pairs of hexadecimal digits.
fn bytes(x: &str) -> Option<Vec<u8>> {
    (0..x.len()).step_by(2).map(|i| u8::from_str_radix(x.get(i..i + 2)?, 16).ok()).collect()
}

/// Where `mark` is in the save, when it's there once.
fn only_place(d: &[u8], mark: &[u8]) -> Option<usize> {
    let mut places = d.windows(mark.len()).enumerate().filter(|(_, w)| *w == mark).map(|(i, _)| i);
    places.next().filter(|_| places.next().is_none())
}

/// The UTF-16 text at a place, up to its end.
fn wide(d: &[u8], at: usize) -> Option<String> {
    let t = d.get(at..)?.chunks_exact(2).take(64).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0);
    Some(char::decode_utf16(t).map_while(Result::ok).filter(|c| !c.is_control()).collect::<String>()).filter(|t| !t.is_empty())
}

/// The same for a text in UTF-8.
fn narrow(d: &[u8], at: usize) -> Option<String> {
    let t = d.get(at..)?.iter().take(64).copied().take_while(|c| *c != 0).collect::<Vec<u8>>();
    String::from_utf8(t).ok().filter(|t| !t.is_empty() && !t.contains(char::is_control))
}

/// Every byte is added to the low half of the sum, which is then turned left by one bit.
fn evermore(d: &[u8]) -> u32 {
    let Some((first, rest)) = d.split_first() else { return 0 };
    let mut sum = 0x043F_u32;
    let mut low = (sum + u32::from(*first)) & 0xFF;
    for x in rest {
        sum = (sum & 0xFF00 | low) << 1;
        if sum > 0xFFFF {
            sum -= 0xFFFF;
        }
        low = (sum + u32::from(*x)) & 0xFF;
    }
    sum & 0xFF00 | low
}

impl Sum {
    fn bytes(&self, d: &[u8], big: bool, skip: &std::ops::Range<usize>) -> Option<Vec<u8>> {
        let part = d.get(self.from..self.to)?;
        let n = match self.how {
            How::Md5 { reversed, zero } => {
                use md5::{Digest, Md5};
                let mut part = Cow::Borrowed(part);
                if zero {
                    part.to_mut().get_mut(self.at.checked_sub(self.from)?..)?.get_mut(..self.size)?.fill(0);
                }
                let mut b = Md5::digest(&part).to_vec();
                if reversed {
                    b.reverse();
                }
                return Some(b);
            }
            How::U16Bytes => {
                let sum = (self.from..self.to).step_by(2).filter_map(|i| number(d, i, 2, big)).sum::<u64>();
                return Some([(sum >> 8) as u8, 0, 0, 0, sum as u8, 0, 0, 0].to_vec());
            }
            How::Crc8 => part.iter().fold(0u8, |c, b| (0..8).fold(c ^ b, |c, _| c << 1 ^ if c & 0x80 == 0 { 0 } else { 7 })).into(),
            How::Sha1 => {
                use sha1::{Digest, Sha1};
                return Some(Sha1::digest(part).to_vec());
            }
            How::Crc16 => u32::from(!crc16_ccitt(u16::MAX, part)),
            How::Ccitt { start } => crc16_ccitt(start, part).into(),
            How::X25 => crc16_x25(part).into(),
            // The checksum's own place counts as zero.
            How::Crc16Low { start } => {
                let mut part = part.to_vec();
                part.get_mut(self.at.checked_sub(self.from)?..)?.get_mut(..2)?.fill(0);
                u32::from(crc16_arc(start, &part))
            }
            How::Adler => adler32(part),
            How::TurnXor { start } => part.iter().fold(start, |sum, x| sum.rotate_left(1) ^ u16::from(*x)).into(),
            How::XorPlace => {
                // The checksum's own place counts as zero.
                let own = self.at..self.at + self.size;
                let part = part.iter().zip(self.from..).map(|(b, i)| if own.contains(&i) { 0 } else { u32::from(*b) });
                part.zip(0..).fold(0, |sum: u32, (x, place)| (sum ^ x).wrapping_add(place))
            }
            How::XorShift => part.iter().zip((0..24).cycle()).fold(0, |sum, (x, by)| sum ^ (u32::from(*x) << by)),
            How::Carry => (self.from..self.to).fold(0, |sum: u32, i| (sum & 0xFFFF) + (sum >> 16) + u32::from(le16_or_0(d, i))),
            How::Twin => {
                let own = self.at..self.at + self.size;
                let inside = if own.start >= self.from && own.end <= self.to { -2i16 } else { 0 };
                let part = part.iter().zip(self.from..).filter(|(_, i)| !own.contains(i));
                let sum = part.fold(inside, |sum, (b, _)| sum.wrapping_add((*b as i8).into())) as u16;
                u32::from(sum) | u32::from(!sum) << 16
            }
            How::RoadRash => {
                let count = |f: fn(u32, u32) -> u32| part.iter().zip(0..).fold(0, |sum: u32, (b, i)| sum.wrapping_add(f(i, u32::from(*b))));
                let all = count(|_, b| b);
                let odd = count(|i, b| if i % 2 == 0 { b.wrapping_neg() } else { b });
                let placed = (part.len() as u32).wrapping_mul(all).wrapping_sub(count(|i, b| i * b));
                (odd << 16 | all & 0xFFFF) ^ placed
            }
            How::Crc16Back => {
                let start = (part.len() as u16 - 1) & 0xFF;
                let back: Vec<u8> = part.iter().rev().copied().collect();
                u32::from(crc16_ccitt(start * 0x101, &back))
            }
            How::Evermore => evermore(part),
            How::Crc32Zero => {
                let mut part = part.to_vec();
                if let Some(own) = self.at.checked_sub(self.from).and_then(|at| part.get_mut(at..at + 4)) {
                    own.fill(0);
                }
                !crc32_raw(0, &part)
            }
            How::Mc02 => super::deadspace2::mc02_sum(part),
            How::Crc32 { with, high_first: true, .. } => with ^ crc32_msb(0, part),
            How::Crc32 { start, with, .. } => with ^ !crc32_raw(start, part),
            How::Add { unit, negative, signed, plus } => {
                // The checksum's own place counts as zero.
                let own = self.at..self.at + self.size;
                let worth = |x: u64| if signed { x as u8 as i8 as u32 } else { x as u32 };
                let counted = (self.from..self.to).step_by(unit).filter(|i| !own.contains(i) && !skip.contains(i));
                let sum = counted.filter_map(|i| number(d, i, unit, big)).fold(plus, |a, x| a.wrapping_add(worth(x)));
                if negative { sum.wrapping_neg() } else { sum }
            }
            How::Places { unit } => part.chunks_exact(unit).enumerate().filter_map(|(i, b)| Some((i as u32).wrapping_mul(number(b, 0, unit, big)? as u32))).fold(0, u32::wrapping_add),
            How::Crc16Arc { start } => {
                // The checksum's own place counts as zero.
                let own = self.at..self.at + self.size;
                let part: Vec<u8> = part.iter().zip(self.from..).map(|(b, i)| if own.contains(&i) { 0 } else { *b }).collect();
                u32::from(crc16_arc(start, &part))
            }
            How::Ip { start, turned } => {
                let sum = u64::from(start) + (self.from..self.to).step_by(2).filter(|i| *i != self.at).filter_map(|i| number(d, i, 2, big)).sum::<u64>();
                // Adding the carries back is the rest of a division by 65,535, with 0 only for no bytes set.
                let sum = if sum == 0 { 0 } else { (sum - 1) % 0xFFFF + 1 } as u32;
                if turned { !sum } else { sum }
            }
            How::Xor { unit, plus } => {
                let own = self.at..self.at + self.size;
                (self.from..self.to).step_by(unit).filter(|i| !own.contains(i)).filter_map(|i| number(d, i, unit, big)).fold(plus, |a, x| a ^ x as u32)
            }
        };
        let b = n.to_le_bytes();
        let mut b = b[..self.size].to_vec();
        if big {
            b.reverse();
        }
        Some(b)
    }

    /// The same checksum with the places counted from the end worked out.
    fn placed(&self, len: usize) -> Sum {
        let place = |x: usize| if x > usize::MAX / 2 { len.saturating_sub(usize::MAX - x) } else { x };
        Sum { to: place(self.to), at: place(self.at), ..self.clone() }
    }

    fn holds(&self, d: &[u8], big: bool, skip: &std::ops::Range<usize>) -> bool {
        let sum = self.placed(d.len());
        sum.bytes(d, big, skip).is_some_and(|b| d.get(sum.at..sum.at + b.len()) == Some(&b[..]))
    }

    fn write(&self, d: &mut [u8], big: bool, skip: &std::ops::Range<usize>) {
        let sum = self.placed(d.len());
        if let Some(b) = sum.bytes(d, big, skip) {
            d[sum.at..sum.at + b.len()].copy_from_slice(&b);
        }
    }
}

impl Table {
    /// The tables of a text: one, and one more for each `!part`.
    fn read(text: &'static str) -> Option<Vec<Table>> {
        let mut parts: Vec<Table> = vec![];
        for (i, text) in text.split("!part|").enumerate() {
            let first = if i == 0 { 1 } else { text.lines().next()?.parse().ok()? };
            let part = Table::part(text, first, parts.first())?;
            parts.push(part);
        }
        Some(parts)
    }

    fn part(text: &'static str, number: usize, main: Option<&Table>) -> Option<Table> {
        // What the first part says about the whole save goes for the others too.
        let (kind, sizes, big, mask, cipher, pak) = main.map_or(("", vec![], false, Mask::None, None, vec![]), |m| (m.kind, m.sizes.clone(), m.big, m.mask, m.cipher, m.pak.clone()));
        let (file_checks, file_sums) = main.map_or((vec![], vec![]), |m| (m.file_checks.clone(), m.file_sums.clone()));
        let text = if main.is_some() { text.split_once('\n')?.1 } else { text };
        let mut t = Table { kind, text, sizes, big, find: None, slots: None, number, used: None, mask, cipher, pak, copy: None, newest: None, checks: vec![], sums: vec![], skip: 0..0, file_checks, file_sums };
        let mut whole = false;
        for line in text.lines().filter_map(|l| l.strip_prefix('!')) {
            // A place, which `-4` counts from the end.
            let end = |x: Option<&&str>| x.and_then(|x| x.strip_prefix('-').map_or_else(|| hex(Some(x)), |n| Some(usize::MAX - hex(Some(n))?)));
            let f: Vec<&'static str> = line.split('|').collect();
            let h = |i: usize| hex(f.get(i).copied());
            let n = |i: usize| f.get(i).and_then(|x| x.parse::<usize>().ok());
            let size = |i: usize| f.get(i).and_then(|t| width(t));
            let (name, optional) = f[0].strip_suffix('?').map_or((f[0], false), |n| (n, true));
            let checks = if whole { &mut t.file_checks } else { &mut t.checks };
            match name {
                "kind" => t.kind = f.get(1)?,
                "size" => t.sizes.push(h(1)?..=h(2).or(h(1))?),
                "find" => t.find = Some(bytes(f.get(1)?)?),
                "big" => t.big = true,
                "slots" => {
                    let first = f.get(3).map_or(Some(vec![0]), |x| x.split(',').map(|x| hex(Some(x))).collect())?;
                    t.slots = Some((h(1)?, n(2)?, first));
                }
                "used" => t.used = Some((h(1)?, h(2)?, size(3).unwrap_or(4))),
                "mask" => t.mask = Mask::Xor(h(1)? as u8),
                "minus" => t.mask = Mask::Minus(h(1)? as u8),
                "cipher" => t.cipher = Some(Cipher::named(f.get(1)?)?),
                "pak" => t.pak = f.get(1)?.split(',').collect(),
                "has" => checks.push(Check::Has(f.get(1)?)),
                "any" => checks.push(Check::Any(h(1)?, h(2)?)),
                "copy" => t.copy = Some(Copies { on: h(1)?, len: h(2)?, times: n(3).unwrap_or(1), from: h(4).unwrap_or(0) }),
                "newest" => t.newest = Some(Newest { at: h(1)?, size: size(2)?, times: n(3)?, step: h(4)? }),
                "text" => checks.push(Check::Is(h(1)?, f.get(2)?.as_bytes().to_vec())),
                "is" => checks.push(Check::Is(h(1)?, bytes(f.get(2)?)?)),
                "le" => checks.push(Check::Le { at: h(1)?, size: size(2)?, max: n(3)? as u64, stride: h(4).unwrap_or(1), count: n(5).unwrap_or(1) }),
                "not" => checks.push(Check::Not(h(1)?, size(2)?)),
                "game" => {}
                "cartridge" => t.file_checks.push(Check::Cartridge),
                "skip" => t.skip = h(1)?..h(1)? + h(2)?,
                "whole" => whole = true,
                "pagesum" => {
                    let page = h(3)?;
                    let how = How::Add { unit: 1, negative: false, signed: false, plus: 0 };
                    let sums = (h(1)?..h(2)?).step_by(page).map(|from| Sum { how: how.clone(), optional, from, to: from + page - 1, at: from + page - 1, size: 1 });
                    t.sums.extend(sums);
                }
                name => {
                    let sum = match name {
                        "sum" | "negsum" | "xor" | "signed" => {
                            let (unit, plus) = (size(2)?, h(6).unwrap_or(0) as u32);
                            let how = if name == "xor" { How::Xor { unit, plus } } else { How::Add { unit, plus, negative: name == "negsum", signed: name == "signed" } };
                            Sum { optional, how, size: size(1)?, from: h(3)?, to: h(4)?, at: h(5)? }
                        }
                        "u16bytes" => Sum { optional, how: How::U16Bytes, size: 8, from: h(1)?, to: h(2)?, at: h(3)? },
                        "mc02" => Sum { optional, how: How::Mc02, size: 4, from: h(1)?, to: h(2)?, at: h(3)? },
                        "crc32z" => Sum { optional, how: How::Crc32Zero, size: 4, from: h(1)?, to: h(2)?, at: h(3)? },
                        "placesum" => Sum { optional, how: How::Places { unit: size(2)? }, size: size(1)?, from: h(3)?, to: h(4)?, at: h(5)? },
                        "crc16arc" => Sum { optional, how: How::Crc16Arc { start: h(4).unwrap_or(0) as u16 }, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "ip" => Sum { optional, how: How::Ip { start: 0, turned: true }, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "ipraw" => Sum { optional, how: How::Ip { start: h(4)? as u16, turned: false }, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "crc16" => Sum { optional, how: How::Crc16, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "x25" => Sum { optional, how: How::X25, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "ccitt" => Sum { optional, how: How::Ccitt { start: h(4).unwrap_or(0xffff) as u16 }, size: 2, from: h(1)?, to: end(f.get(2))?, at: end(f.get(3))? },
                        "crc16r" => Sum { optional, how: How::Crc16Low { start: h(1)? as u16 }, size: 2, from: h(2)?, to: h(3)?, at: h(4)? },
                        "adler" => Sum { optional, how: How::Adler, size: 4, from: h(1)?, to: h(2)?, at: h(3)? },
                        "turnxor" => Sum { optional, how: How::TurnXor { start: h(4)? as u16 }, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "carrysum" => Sum { optional, how: How::Carry, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "roadrash" => Sum { optional, how: How::RoadRash, size: 4, from: h(1)?, to: h(2)?, at: h(3)? },
                        "twinsum" => Sum { optional, how: How::Twin, size: 4, from: h(1)?, to: h(2)?, at: h(3)? },
                        "xorshift" => Sum { optional, how: How::XorShift, size: 4, from: h(1)?, to: h(2)?, at: h(3)? },
                        "xorplace" => Sum { optional, how: How::XorPlace, size: 4, from: h(1)?, to: h(2)?, at: h(3)? },
                        "crc16b" => Sum { optional, how: How::Crc16Back, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "evermore" => Sum { optional, how: How::Evermore, size: 2, from: h(1)?, to: h(2)?, at: h(3)? },
                        "crc32" | "crc32n" | "crc32m" => {
                            let with = if name == "crc32n" { u32::MAX } else { h(4).unwrap_or(0) as u32 };
                            Sum { optional, how: How::Crc32 { start: h(5).map_or(u32::MAX, |x| x as u32), with, high_first: name == "crc32m" }, size: 4, from: h(1)?, to: end(f.get(2))?, at: end(f.get(3))? }
                        }
                        "md5" | "md5r" | "md5z" => Sum { optional, how: How::Md5 { reversed: name == "md5r", zero: name == "md5z" }, size: 16, from: h(1)?, to: h(2)?, at: h(3)? },
                        "crc8" => Sum { optional, how: How::Crc8, size: 1, from: h(1)?, to: h(2)?, at: h(3)? },
                        "sha1" => Sum { optional, how: How::Sha1, size: 20, from: h(1)?, to: h(2)?, at: h(3)? },
                        _ => return None,
                    };
                    if whole { &mut t.file_sums } else { &mut t.sums }.push(sum);
                }
            }
        }
        let alone = t.slots.is_none() && t.copy.is_none() && t.sums.is_empty() && t.mask == Mask::None;
        (!t.kind.is_empty() && !t.sizes.is_empty() && ((t.cipher.is_none() && t.find.is_none()) || alone)).then_some(t)
    }

    /// Whether the save (or one slot) is this game's, not counting its checksum.
    fn known(&self, checks: &[Check], s: &[u8]) -> bool {
        checks.iter().all(|c| match c {
            Check::Is(at, b) => s.get(*at..at + b.len()) == Some(b),
            Check::Not(at, size) => number(s, *at, *size, self.big).is_some_and(|x| x != 0),
            Check::Cartridge => !(s.starts_with(b"SC") && matches!(s.get(2), Some(0x11..=0x13))),
            Check::Has(t) => s.windows(t.len()).any(|w| w == t.as_bytes()),
            Check::Any(from, to) => s.get(*from..*to).is_some_and(|b| b.iter().any(|x| *x != 0)),
            Check::Le { at, size, max, stride, count } => (0..*count).all(|i| number(s, at + i * stride, *size, self.big).is_some_and(|x| x <= *max)),
        })
    }

    fn whole(&self, s: &[u8]) -> bool {
        self.known(&self.checks, s) && self.sums.iter().all(|x| x.optional || x.holds(s, self.big, &self.skip))
    }

    /// The save as the values are read from it, unless a scrambled one's own checksum is wrong.
    fn plain<'a>(&self, d: &'a [u8]) -> Option<Cow<'a, [u8]>> {
        match self.cipher {
            Some(c) => c.open(d).map(Cow::Owned),
            None => Some(Cow::Borrowed(d)),
        }
    }

    /// The save itself: the note on a Controller Pak for a game that keeps it there.
    fn unpacked<'a>(&self, d: &'a [u8]) -> Option<Cow<'a, [u8]>> {
        if self.pak.is_empty() { Some(d.into()) } else { mpk::note(d, &self.pak, *self.sizes[0].start()).map(Cow::Owned) }
    }

    /// Where the save or slot of `len` bytes at `at` is read from, when its checks and checksums pass.
    fn good(&self, d: &[u8], at: usize, len: usize) -> Option<usize> {
        let Some(newest) = self.newest else {
            return self.whole(d.get(at..at + len)?).then_some(at);
        };
        let places = (0..newest.times).rev().map(|i| at + i * newest.step);
        let good = places.filter(|&at| d.get(at..d.len().min(at + len)).is_some_and(|s| self.whole(s)));
        // The first of two with the same number.
        good.max_by_key(|at| number(d, at + newest.at, newest.size, self.big))
    }

    /// Where the slots in use start, with their number.
    fn starts(&self, d: &[u8]) -> Vec<(usize, usize)> {
        if !self.sizes.iter().any(|x| x.contains(&d.len())) || !self.known(&self.file_checks, d) || !self.file_sums.iter().all(|x| x.holds(d, self.big, &self.skip)) {
            return vec![];
        }
        match &self.slots {
            None => {
                let start = self.plain(d).and_then(|d| self.good(&d, 0, d.len()));
                let at = start.and_then(|at| self.find.as_ref().map_or(Some(at), |mark| only_place(d, mark)));
                at.map(|at| (1, at)).into_iter().collect()
            }
            Some((stride, count, first)) => {
                let found = |at: &usize| -> Vec<(usize, usize)> {
                    let used = |i: usize| self.used.is_none_or(|(at, apart, size)| number(d, at + i * apart, size, false).is_some_and(|x| x != 0));
                    let all = (0..*count).filter(|i| used(*i)).map(|i| (self.number + i, at + i * stride));
                    all.filter_map(|(i, at)| Some((i, self.good(d, at, *stride)?))).collect()
                };
                first.iter().map(found).find(|x| !x.is_empty()).unwrap_or_default()
            }
        }
    }

    fn values(&self, b: &mut Builder, slot: Option<&str>, start: usize) -> Result<(), String> {
        let mut lists: Lists = HashMap::new();
        // The records of the block that the lines are in.
        let mut block: Option<Vec<(String, usize)>> = None;
        for line in self.text.lines().filter(|l| !l.is_empty() && !l.starts_with('!')) {
            let bad = || format!("bad line: {line}");
            if let Some(l) = line.strip_prefix('@') {
                let mut it = l.split('|');
                let name = it.next().unwrap_or("");
                lists.insert(name, it.filter_map(|x| x.split_once('=')).filter_map(|(v, n)| Some((n.to_string(), v.parse().ok()?))).collect());
                continue;
            }
            let mut f = line.split('|');
            if let Some(l) = line.strip_prefix('&') {
                self.bag(b, slot, start, l, &lists).ok_or_else(bad)?;
                continue;
            }
            if let Some(l) = line.strip_prefix('?') {
                let f: Vec<&str> = l.split('|').collect();
                let [at, ty, max] = f[..] else { return Err(bad()) };
                let (Some(at), Some(size), Ok(max)) = (hex(Some(at)), width(ty), max.parse::<u64>()) else { return Err(bad()) };
                block.as_mut().ok_or_else(bad)?.retain(|(_, base)| number(b.d, start + base + at, size, self.big).is_some_and(|n| (1..=max).contains(&n)));
                continue;
            }
            if let Some(name) = line.strip_prefix('%') {
                let name = name.split('|').next().unwrap_or("");
                f.next();
                let (Some(at), Some(stride)) = (hex(f.next()), hex(f.next())) else {
                    block = None;
                    continue;
                };
                let (mut names, mut text_at, mut seen, mut records) = (None, None, vec![], vec![]);
                for part in f {
                    if let Some(place) = part.strip_prefix('$') {
                        let (read, place): (fn(&[u8], usize) -> Option<String>, _) = place.strip_prefix("8:").map_or((wide, place), |p| (narrow, p));
                        text_at = Some((read, hex(Some(place)).ok_or_else(bad)?));
                        continue;
                    }
                    if let Some((list, place)) = part.strip_prefix('@').and_then(|x| x.split_once(':')) {
                        let (at, ty) = place.split_once(':').ok_or_else(bad)?;
                        names = Some((lists.get(list).ok_or_else(bad)?, hex(Some(at)).ok_or_else(bad)?, width(ty).ok_or_else(bad)?));
                        continue;
                    }
                    let (who, i) = part.rsplit_once('=').ok_or_else(bad)?;
                    let from = at + stride * i.parse::<usize>().map_err(|_| bad())?;
                    let named = names.and_then(|(list, o, size)| {
                        let id = number(b.d, start + from + o, size, self.big)?;
                        list.iter().find(|x| x.1 == id)
                    });
                    let text = text_at.map(|(read, o)| read(b.d, start + from + o));
                    if text == Some(None) {
                        continue;
                    }
                    let who = text.flatten().unwrap_or_else(|| named.map_or(who, |x| &x.0).to_string());
                    let who = super::fields::unique(&mut seen, &who);
                    records.push((format!("{name}>{who}>"), from));
                }
                block = Some(records);
                continue;
            }
            let (Some(path), Some(at), Some(ty)) = (f.next(), hex(f.next()), f.next()) else { return Err(bad()) };
            let limits = f.next().unwrap_or("");
            let copy = |x: &str| match x.split_once('/') {
                Some((at, parts)) => Some((hex(Some(at))?, parts.parse().ok().filter(|n| *n > 0)?)),
                None => Some((hex(Some(x))?, 1)),
            };
            let copies = f.next().map(|c| c.split(',').map(copy).collect::<Option<Vec<_>>>().ok_or_else(bad)).transpose()?.unwrap_or_default();
            let one = [(String::new(), 0)];
            for (who, base) in block.as_deref().unwrap_or(&one) {
                let path = format!("{who}{path}");
                if ty.contains(['?', '*']) {
                    flags(b, slot, &path, start + base + at, ty, self.big).ok_or_else(bad)?;
                    continue;
                }
                value(b, slot, &path, start + base + at, ty, limits, &lists)?;
                for &(c, parts) in &copies {
                    let p: Vec<&str> = slot.into_iter().chain(path.split('>')).collect();
                    match parts {
                        1 => b.mirror(&p, start + base + c),
                        _ => b.mirror_part(&p, start + base + c, 0, parts),
                    }
                }
            }
        }
        Ok(())
    }

    fn bag(&self, b: &mut Builder, slot: Option<&str>, start: usize, line: &str, lists: &Lists) -> Option<()> {
        let f: Vec<&str> = line.split('|').collect();
        let [name, at, stride, count, list, id_at, id_type, n_at, n_type, limits, ref apart @ ..] = f[..] else { return None };
        let (at, stride, count) = (hex(Some(at))?, hex(Some(stride))?, count.parse::<usize>().ok()?);
        let (id_at, n_at) = (hex(Some(id_at))?, hex(Some(n_at))?);
        let list = if list == "#" { None } else { Some(lists.get(list)?) };
        let apart = apart.first().map_or(Some(stride), |x| hex(Some(x)))?;
        let mut seen = vec![];
        for (o, n_at) in (0..count).map(|i| (start + at + i * stride, start + at + n_at + i * apart)) {
            let raw = |at: usize, ty: &str| number(b.d, at, width(ty)?, self.big);
            let (Some(id), Some(n)) = (raw(o + id_at, id_type), raw(n_at, n_type)) else { break };
            let item = match list {
                Some(l) => l.iter().find(|x| x.1 == id).map(|x| x.0.clone()),
                None => (id > 0).then(|| format!("Item {id}")), // i18n-ok
            };
            let Some(item) = item.filter(|_| n > 0) else { continue };
            // The same item twice gets a number.
            let item = super::fields::unique(&mut seen, &item);
            value(b, slot, &format!("{name}>{item}"), n_at, n_type, limits, lists).ok()?;
        }
        Some(())
    }
}

/// A number that is a yes when it isn't 0 (`u8?2`), or a set of flags that go on and off together
/// (`u32*1ff`). What the save has stays as it is until another choice is made.
fn flags(b: &mut Builder, slot: Option<&str>, path: &str, at: usize, ty: &str, big: bool) -> Option<()> {
    let kind = |t: &str| Some(match width(t)? {
        1 => Kind::U8,
        2 => Kind::U16,
        3 => Kind::U24,
        _ => Kind::U32,
    });
    let p: Vec<&str> = slot.into_iter().chain(path.split('>')).collect();
    let (ty, full, set) = match ty.split_once('?') {
        Some((t, n)) => (t, n.parse().ok()?, false),
        None => ty.split_once('*').and_then(|(t, n)| Some((t, hex(Some(n))? as u64, true)))?,
    };
    let now = number(b.d, at, width(ty)?, big)?;
    let list: Vec<(&str, u64)> = match (set, now) {
        (false, 0) => vec![("No", 0), ("Yes", full)],
        (false, _) => vec![("No", 0), ("Yes", now)],
        (true, 0) => vec![("None", 0), ("All", full)],
        (true, _) if now & full == full => vec![("None", 0), ("All", now)],
        (true, _) => vec![("None", 0), (crate::i18n::tx("Some"), now), ("All", full)],
    };
    b.pick(&p, at, kind(ty)?, &list.iter().map(|(n, v)| (n.to_string(), *v)).collect::<Vec<_>>());
    Some(())
}

/// How many bytes a plain number type takes.
fn width(ty: &str) -> Option<usize> {
    match ty {
        "u8" => Some(1),
        "u16" => Some(2),
        "u24" => Some(3),
        "u32" => Some(4),
        _ => None,
    }
}

type Found = Vec<(&'static Table, Vec<(usize, usize)>)>;

fn all() -> &'static [Vec<Table>] {
    static ALL: std::sync::OnceLock<Vec<Vec<Table>>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Vec<Table>> = TEXTS.iter().filter_map(|t| Table::read(t)).collect();
        // A save with a name written in it is that game's before one that only fits by its numbers.
        all.sort_by_key(|parts| !parts[0].text.contains("\n!text|"));
        all
    })
}

/// Whether a game with this code (without the region) makes a note on the Controller Pak for each
/// save.
pub fn one_save_a_note(code: &[u8]) -> bool {
    all().iter().any(|t| t[0].pak.iter().any(|c| c.as_bytes() == code))
}

/// The parts of a game's save that are in use, with where their slots start.
fn found(parts: &'static [Table], d: &[u8]) -> Option<Found> {
    let d = parts[0].unpacked(d)?;
    let v: Found = parts.iter().map(|t| (t, t.starts(&d))).filter(|(_, s)| !s.is_empty()).collect();
    (!v.is_empty()).then_some(v)
}

/// The save, when it is one of these games'.
pub fn open(d: &[u8]) -> Option<TreeDoc> {
    all().iter().find_map(|t| parse(d, &found(t, d)?).ok())
}

/// What the bytes of a file stand for, or the other way around.
fn unmask(d: &[u8], mask: Mask) -> Vec<u8> {
    d.iter()
        .map(|x| match mask {
            Mask::None => *x,
            Mask::Xor(by) => x ^ by,
            Mask::Minus(from) => from.wrapping_sub(*x),
        })
        .collect()
}

/// The table a file is read by and the parts of it in use.
fn find(d: &[u8]) -> Option<Found> {
    all().iter().find_map(|t| found(t, d))
}

fn parse(d: &[u8], parts: &Found) -> Result<TreeDoc, String> {
    let main = parts[0].0;
    let file = d;
    let d = &main.unpacked(d).ok_or(problem!(Missing, "no note of the game"))?[..];
    let plain = if main.mask == Mask::None { main.plain(d).ok_or(problem!(Checksum, "bad checksum"))? } else { unmask(d, main.mask).into() };
    let mut b = Builder::new(&plain);
    if main.mask != Mask::None {
        b.inside(d, |file, plain| match find(file) {
            Some(parts) => {
                let mut out = unmask(plain, parts[0].0.mask);
                fix(&mut out, file);
                out
            }
            None => file.to_vec(),
        });
    }
    if main.cipher.is_some() {
        b.inside(d, |file, plain| match find(file).and_then(|parts| parts[0].0.cipher) {
            Some(c) => c.close(plain),
            None => file.to_vec(),
        });
    }
    if !main.pak.is_empty() {
        b.inside(file, |file, notes| {
            let Some(parts) = find(file) else { return file.to_vec() };
            let main = parts[0].0;
            let (mut out, before) = (notes.to_vec(), main.unpacked(file).unwrap_or_default());
            sums(&parts, &mut out, &before);
            mpk::put_note(file, &main.pak, *main.sizes[0].start(), &out)
        });
    }
    b.big_endian = main.big;
    if main.slots.is_some() {
        b.info(&["Info", "Slots in use"], parts.iter().map(|p| p.1.len()).sum::<usize>());
    }
    for (t, starts) in parts {
        for &(i, start) in starts {
            let slot = t.slots.as_ref().map(|_| format!("Slot {i}"));
            t.values(&mut b, slot.as_deref(), start)?;
        }
    }
    // A masked or scrambled file, or one on a pak, gets its checksums once it is that again.
    Ok(b.finish(main.kind, if main.mask == Mask::None && main.cipher.is_none() && main.pak.is_empty() { Checksum::Against(fix) } else { Checksum::None }).with_note(if main.text.lines().any(|l| l == "!game") { crate::i18n::tx("Close the game first.") } else { crate::i18n::tx("Close the emulator first.") }))
}

/// New checksums for the slots that had a good one before.
fn fix(d: &mut Vec<u8>, before: &[u8]) {
    sums(&find(before).unwrap_or_default(), d, before);
}

fn sums(parts: &Found, d: &mut [u8], before: &[u8]) {
    for (t, starts) in parts {
        if t.find.is_some() {
            continue;
        }
        let len = t.slots.as_ref().map_or(d.len(), |s| s.0);
        for &(_, at) in starts {
            let end = d.len().min(at + len);
            let s = &mut d[at..end];
            for x in &t.sums {
                if !x.optional || before.get(at..end).is_some_and(|s| x.holds(s, t.big, &t.skip)) {
                    x.write(s, t.big, &t.skip);
                }
            }
            if let Some(copy) = t.copy {
                copy.same(before, at).into_iter().for_each(|to| d.copy_within(copy.part(at), to));
            }
        }
        t.file_sums.iter().for_each(|x| x.write(d, t.big, &t.skip));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(checks: &[Check], d: &mut [u8]) {
        for c in checks {
            match c {
                Check::Is(at, b) => d[*at..at + b.len()].copy_from_slice(b),
                Check::Not(at, _) => d[*at] = 1,
                Check::Any(_, to) => d[*to - 1] = 1,
                Check::Has(t) => {
                    let at = d.len() - t.len();
                    d[at..].copy_from_slice(t.as_bytes());
                }
                Check::Le { .. } | Check::Cartridge => {}
            }
        }
    }

    /// A made up save with nothing done yet, all its slots in use.
    fn blank(parts: &[Table]) -> Vec<u8> {
        let mut d = vec![0; *parts[0].sizes[0].start()];
        for t in parts {
            let (len, count, first) = t.slots.clone().unwrap_or((d.len(), 1, vec![0]));
            if let Some((at, apart, _)) = t.used {
                (0..count).for_each(|i| d[at + i * apart] = 1);
            }
            for s in d[first[0]..].chunks_mut(len).take(count) {
                fill(&t.checks, s);
                let only_bags = t.text.lines().all(|l| l.is_empty() || l.starts_with(['!', '@', '&']));
                // Someone in the first record of a block that leaves out the empty ones.
                let mut block = 0;
                for line in t.text.lines() {
                    if let Some(l) = line.strip_prefix('%') {
                        block = hex(l.split('|').nth(1)).unwrap_or(0);
                        // A record that is called after a text in it.
                        if let Some(name) = l.split('|').find_map(|f| f.strip_prefix('$')) {
                            s[block + hex(name.strip_prefix("8:").or(Some(name))).unwrap()] = b'A';
                        }
                    } else if let Some(l) = line.strip_prefix('?') {
                        s[block + hex(l.split('|').next()).unwrap()] = 1;
                    } else if let Some(l) = line.strip_prefix('&').filter(|_| only_bags) {
                        // One of the item with the number 0.
                        let f: Vec<&str> = l.split('|').collect();
                        s[hex(Some(f[1])).unwrap() + hex(Some(f[7])).unwrap()] = 1;
                    }
                }
                t.sums.iter().for_each(|x| x.write(s, t.big, &t.skip));
            }
            fill(&t.file_checks, &mut d);
            if let Some(mark) = &t.find {
                d[0x200..0x200 + mark.len()].copy_from_slice(mark);
            }
            t.file_sums.iter().for_each(|x| x.write(&mut d, t.big, &t.skip));
        }
        if let Some(code) = parts[0].pak.first() {
            let code: [u8; 4] = format!("{code}E").as_bytes().try_into().unwrap();
            return mpk::build(&[(code, d)]);
        }
        parts[0].cipher.map_or(d.clone(), |c| c.close(&d))
    }

    #[test]
    fn every_table_opens_edits_and_saves() {
        assert_eq!(all().len(), TEXTS.len());
        assert!(CHOICES.iter().all(|c| TEXTS.iter().any(|t| t.contains(c))));
        // One after another they take minutes, so four at a time.
        std::thread::scope(|s| {
            for part in 0..4 {
                s.spawn(move || all().iter().skip(part).step_by(4).for_each(|t| opens_edits_and_saves(t)));
            }
        });
    }

    fn opens_edits_and_saves(t: &'static [Table]) {
        let (d, kind) = (blank(t), t[0].kind);
        parse(&d, &found(t, &d).unwrap_or_else(|| panic!("{kind}"))).unwrap();
        let doc = open(&d).unwrap_or_else(|| panic!("{kind}"));
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (kind, d.clone()));
        // An empty file of the same length is nobody's save, though its sum is right.
        // Nor is a cartridge that was only ever filled with one byte.
        for x in [0, 0x5F, 0x60, 0x80, 0xFF] {
            assert!(open(&vec![x; d.len()]).is_none(), "{kind} filled with {x}");
        }
        assert!(open(&d[1..]).is_none(), "{kind}");
        crate::edit_fuzz::edits_hold(kind, &d, if d.len() > 1 << 20 { 2 } else { 30 });
    }

    #[test]
    fn a_copy_can_be_an_eighth() {
        let t = all().iter().find(|t| t[0].kind == "Disgaea 5 save").unwrap();
        let mut doc = open(&blank(t)).unwrap();
        *doc.view.pointer_mut("/Characters/A/HP").unwrap() = 1_000.into();
        let d = t[0].cipher.unwrap().open(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&d[0x17c0 + 0x2110..][..2], &d[0x17c0 + 0x2150..][..2]), (&[0xe8, 3][..], &[125, 0][..]));
    }

    #[test]
    fn a_second_copy_follows_the_first() {
        for t in all() {
            let Some(copy) = t[0].copy else { continue };
            let at = t[0].slots.as_ref().map_or(0, |s| s.2[0]);
            let (part, middle) = (copy.part(at), copy.part(at).start + copy.len / 2);
            let last = part.start + copy.times * copy.on;
            let mut d = blank(t);
            (1..=copy.times).for_each(|i| d.copy_within(part.clone(), part.start + i * copy.on));
            let mut new = d.clone();
            new[middle] ^= 1;
            fix(&mut new, &d);
            assert!(new != d && new[part.clone()] == new[last..last + copy.len], "{}", t[0].kind);
            // One that was different stays.
            d[last + copy.len / 2] ^= 1;
            let mut new = d.clone();
            new[middle] ^= 2;
            fix(&mut new, &d);
            assert_eq!(new[last..last + copy.len], d[last..last + copy.len], "{}", t[0].kind);
        }
    }

    #[test]
    fn an_empty_slot_stays_as_it_is() {
        for t in all().iter().filter(|t| t[0].slots.as_ref().is_some_and(|s| s.1 > 1) && !t[0].sums.is_empty() && t[0].pak.is_empty()) {
            let mut d = blank(t);
            let (stride, _, first) = t[0].slots.clone().unwrap();
            d[first[0] + stride..first[0] + 2 * stride].fill(0xFF);
            t[0].used.iter().for_each(|&(at, apart, _)| d[at + apart] = 0);
            t[0].file_sums.iter().for_each(|x| x.write(&mut d, t[0].big, &t[0].skip));
            let doc = open(&d).unwrap();
            assert!(doc.view.pointer("/Slot 1").is_some() && doc.view.pointer("/Slot 2").is_none(), "{}", t[0].kind);
            let mut new = d.clone();
            fix(&mut new, &d);
            assert_eq!(new, d);
        }
    }

    /// Of the places a save is written to in turn, the last one written is shown and changed.
    #[test]
    fn the_newest_place_is_the_one_changed() {
        for t in all() {
            let Some(newest) = t[0].newest else { continue };
            let (len, _, first) = t[0].slots.clone().unwrap_or((*t[0].sizes[0].start(), 1, vec![0]));
            let mut d = blank(t);
            let (at, to) = (first[0], first[0] + newest.step);
            let end = (at + newest.step).min(d.len() - newest.step);
            d.copy_within(at..end, to);
            d[to + newest.at] = 9;
            let end = d.len().min(to + len);
            t[0].sums.iter().for_each(|x| x.write(&mut d[to..end], t[0].big, &t[0].skip));
            let kind = t[0].kind;
            assert_eq!(t[0].starts(&d)[0].1, to, "{kind}");
            let mut new = d.clone();
            new[to + newest.at] = 10;
            fix(&mut new, &d);
            assert_eq!((t[0].starts(&new)[0].1, &new[..to]), (to, &d[..to]), "{kind}");
        }
    }

    /// A Japanese Final Fantasy save starts four bytes earlier, and either game can be the only one.
    #[test]
    fn slots_are_found_at_either_start_and_in_either_part() {
        let t = all().iter().find(|t| t.len() > 1 && t[0].slots.as_ref().is_some_and(|s| s.2.len() > 1)).unwrap();
        let d = blank(t);
        let doc = open(&d).unwrap();
        assert!(doc.view.pointer("/Slot 1").is_some() && doc.view.pointer("/Slot 4").is_some());
        let (stride, count, first) = t[0].slots.clone().unwrap();
        let mut other = d.clone();
        other.copy_within(first[0]..first[0] + stride * count, first[1]);
        assert!(open(&other).unwrap().view.pointer("/Slot 3").is_some());
        other[first[1]..first[1] + stride * count].fill(0);
        let doc = open(&other).unwrap();
        assert!(doc.view.pointer("/Slot 1").is_none() && doc.view.pointer("/Slot 4").is_some());
    }
}
