//! Dungeon Siege II saves (`.ds2party`): a tank archive with one file per party member. Each member
//! has a list of skills: a name, the experience in it and the rank, which follows from it.

use super::fields::{Builder, Checksum, Kind};
use super::tank::Tank;
use super::uprops::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Dungeon Siege II save";
const MAGIC: &[u8; 8] = b"DSg2Tank";
const MOST_MEMBERS: usize = 6;
/// The list of skills starts with the character's own level.
const FIRST: &[u8] = b"\x04\0\0\0Uber";

/// The experience each rank takes. The game's saves show all but 17 to 19: those come from the
/// steps around them, each 1.11 times the one before, with a little on top.
#[rustfmt::skip]
const RANKS: [f64; 21] = [0.0, 300.0, 900.0, 2_000.0, 4_000.0, 7_600.0, 12_800.0, 19_600.0, 26_600.0, 34_200.0, 43_000.0,
    53_200.0, 65_000.0, 78_428.0, 93_334.0, 109_879.0, 128_243.0, 148_640.0, 171_280.0, 196_400.0, 224_251.0];

/// The skills by the name in the save, with the name in the game where it is another one.
/// A power has three ranks.
#[rustfmt::skip]
const SKILLS: [(&str, i64, &[(&str, &str)]); 9] = [
    ("Melee", 20, &[("fortitude", ""), ("critical_strike", ""), ("aegis", "Barricade"), ("overbear", ""), ("dual_wield", ""), ("toughness", ""), ("alacrity", ""), ("reinforced_armor", ""), ("smite", ""), ("fierce_renewal", ""), ("rebuke", ""), ("desperate_frenzy", "Deadly Strike")]),
    ("Ranged", 20, &[("critical_shot", ""), ("dodge", ""), ("biting_arrow", ""), ("quick_draw", ""), ("survival", ""), ("far_shot", ""), ("bleed", ""), ("shockwave", ""), ("penetrate", ""), ("cunning_renewal", ""), ("mortal_wound", ""), ("ricochet", "")]),
    ("Combat Magic", 20, &[("brilliance", ""), ("devastation", ""), ("debilitation", ""), ("searing_flames", ""), ("amplified_lightning", ""), ("summon_alacrity", ""), ("grim_necromancy", ""), ("quickened_casting", ""), ("vampirism", ""), ("ignite", ""), ("arcane_fury", ""), ("arcing", "")]),
    ("Nature Magic", 20, &[("natural_bond", ""), ("aquatic_affinity", ""), ("summon_fortitude", ""), ("enveloping_embrace", ""), ("arctic_mastery", ""), ("summon_might", ""), ("feral_wrath", ""), ("nurturing_gift", ""), ("arcane_renewal", ""), ("freezing", ""), ("summon_bond", ""), ("absorption", "")]),
    ("Fist of Stone", 20, &[("tremor", ""), ("fast_recovery", ""), ("soul_of_strength", ""), ("soul_of_protection", ""), ("quake", "")]),
    ("Fist of Stone", 1, &[("improved_fault_line", ""), ("strength_of_the_mountain", ""), ("groundshaker", "")]),
    ("Blood Assassin", 20, &[("mark_mastery", ""), ("rune_mastery", ""), ("improved_weapon_enchantments", "Improved Weapon Enhancements"), ("living_death", "")]),
    ("Blood Assassin", 1, &[("ignite_blood", "")]),
    ("Power", 3, &[("brutal_attack", ""), ("provoke", ""), ("whirling_strike", ""), ("staggering_blow", ""), ("warcry", "War Cry"), ("waves_of_force", ""), ("elemental_rage", ""), ("take_aim", ""), ("thunderous_shot", ""), ("silence", ""), ("charged_throws", "Charged Shots"), ("bursting_missile", "Shrapnel Blast"), ("repulse", ""), ("flurry", ""), ("gravity_stone", ""), ("icicle_blast", ""), ("circle_of_frost", ""), ("summon_provoke", ""), ("aether_blast", ""), ("invulnerability", ""), ("glacial_aura", ""), ("energy_orb", ""), ("flame_nexus", ""), ("conflagration", "Detonation"), ("harvest_soul", ""), ("corrosive_eruption", ""), ("chain_lightning", ""), ("gathered_bolt", "")]),
];

/// `soul_of_strength` as "Soul of Strength".
fn title(name: &str) -> String {
    let word = |w: &str| match w {
        "of" | "the" => w.to_string(),
        _ => w.chars().enumerate().map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c }).collect(),
    };
    name.split('_').map(word).collect::<Vec<_>>().join(" ")
}

/// A length and as many bytes; the game pads some names with zeros.
fn text(d: &[u8], at: usize) -> Option<String> {
    let bytes = d.get(at + 4..(at + 4).checked_add(u32_at(d, at)?)?)?;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    Some(bytes[..end].iter().map(|&b| b as char).collect())
}

struct Skill {
    name: String,
    /// Where the experience is; the rank follows it.
    at: usize,
    rank: f32,
}

/// A party member's file and what stands in it.
struct Member {
    file: String,
    data: Vec<u8>,
    name: String,
    skills: Vec<Skill>,
}

fn skills(d: &[u8]) -> Option<Vec<Skill>> {
    let mut at = memchr::memmem::find(d, FIRST)?;
    let n = u32_at(d, at.checked_sub(4)?)?;
    let mut out = vec![];
    for _ in 0..n {
        let name = text(d, at)?;
        at += 4 + u32_at(d, at)?;
        let rank = f32::from_le_bytes(d.get(at + 8..at + 12)?.try_into().ok()?);
        out.push(Skill { name, at, rank });
        at += 12;
    }
    Some(out)
}

fn load(d: &[u8]) -> Option<Vec<Member>> {
    let tank = Tank::new(d, MAGIC)?;
    // The party is named after its hero.
    let hero = text(&tank.get("party.ds2")?, 8)?;
    let mut out = vec![];
    for i in 0..MOST_MEMBERS {
        let file = format!("member_{i}.ds2");
        if !tank.names().any(|n| n.eq_ignore_ascii_case(&file)) {
            break;
        }
        let data = tank.get(&file)?;
        let kind = text(&data, 0)?;
        let name = if kind.starts_with("hero_") { hero.clone() } else { title(kind.strip_prefix("pet_").unwrap_or(&kind)) };
        out.push(Member { skills: skills(&data)?, file, data, name });
    }
    (!out.is_empty()).then_some(out)
}

/// The skills on the screen: whose, which one, its name there and its highest rank. Only a rank
/// that is a whole number with the experience it takes is one.
fn shown(members: &[Member]) -> Vec<(usize, usize, String, i64)> {
    let mut out = vec![];
    for (m, member) in members.iter().enumerate() {
        for (group, most, names) in SKILLS {
            for (id, name) in names {
                let Some(s) = member.skills.iter().position(|s| s.name == *id) else { continue };
                let skill = &member.skills[s];
                let xp = f64::from_le_bytes(std::array::from_fn(|i| member.data[skill.at + i]));
                let sound = (0..=most).contains(&(skill.rank as i64)) && skill.rank.fract() == 0.0 && (RANKS[skill.rank as usize] - xp).abs() < 50.0;
                if sound {
                    let name = if name.is_empty() { title(id) } else { name.to_string() };
                    out.push((m, s, format!("{group}: {name}"), most));
                }
            }
        }
    }
    out
}

fn ranks(members: &[Member]) -> Vec<u8> {
    shown(members).iter().flat_map(|&(m, s, ..)| (members[m].skills[s].rank as i32).to_le_bytes()).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && Tank::new(d, MAGIC).is_some_and(|t| ["party.ds2", "member_0.ds2"].iter().all(|f| t.names().any(|n| n.eq_ignore_ascii_case(f))))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let members = load(d).ok_or("this save could not be read")?;
    let buf = ranks(&members);
    let mut b = Builder::new(&buf);
    for (i, m) in members.iter().enumerate() {
        let key = (i + 1).to_string();
        b.info(&["Party", &key, "Name"], m.name.as_str());
        for (label, name) in [("Level", "Uber"), ("Melee", "Melee"), ("Ranged", "Ranged"), ("Nature magic", "Nature Magic"), ("Combat magic", "Combat Magic"), ("Strength", "Strength"), ("Dexterity", "Dexterity"), ("Intelligence", "Intelligence")] {
            if let Some(s) = m.skills.iter().find(|s| s.name == name) {
                b.info(&["Party", &key, label], s.rank as i64);
            }
        }
    }
    for (n, (m, _, name, most)) in shown(&members).into_iter().enumerate() {
        b.ranged(&[&format!("Character {}", m + 1), &name], n * 4, Kind::I32, 0, most);
    }
    b.inside(d, |d, new| write(d, new).unwrap_or_default());
    Ok(b.finish(KIND, Checksum::None))
}

fn write(d: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let mut members = load(d)?;
    let old = ranks(&members);
    (old.len() == new.len()).then_some(())?;
    let mut changed = vec![];
    for (n, (m, s, _, most)) in shown(&members).into_iter().enumerate() {
        let rank = i32::from_le_bytes(new[n * 4..n * 4 + 4].try_into().ok()?);
        if new[n * 4..n * 4 + 4] == old[n * 4..n * 4 + 4] {
            continue;
        }
        (0..=most).contains(&i64::from(rank)).then_some(())?;
        let member = &mut members[m];
        let at = member.skills[s].at;
        member.data[at..at + 8].copy_from_slice(&RANKS[rank as usize].to_le_bytes());
        member.data[at + 8..at + 12].copy_from_slice(&(rank as f32).to_le_bytes());
        if !changed.contains(&m) {
            changed.push(m);
        }
    }
    if changed.is_empty() {
        return Some(d.to_vec());
    }
    let files: Vec<(&str, Vec<u8>)> = changed.iter().map(|&m| (members[m].file.as_str(), members[m].data.clone())).collect();
    Tank::new(d, MAGIC)?.with(&files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, pad: usize) -> Vec<u8> {
        [&((name.len() + pad) as u32).to_le_bytes(), name.as_bytes(), &vec![0; pad]].concat()
    }

    fn member(kind: &str, skills: &[(&str, f64, f32)]) -> Vec<u8> {
        let mut d = [named(kind, 0), vec![1, 2, 3, 4], (skills.len() as u32).to_le_bytes().to_vec()].concat();
        for (name, xp, rank) in skills {
            d.extend([named(name, 0), xp.to_le_bytes().to_vec(), rank.to_le_bytes().to_vec()].concat());
        }
        d.extend([9; 40_000]);
        d
    }

    fn save() -> Vec<u8> {
        let hero = member("hero_elf_male", &[("Uber", 3_317_275.75, 43.8), ("Melee", 39_666.0, 9.62), ("aegis", 0.0, 0.0), ("devastation", 65_000.0, 12.0), ("energy_orb", 2000.0, 3.0), ("groundshaker", 0.0, 0.0), ("smite", 500.0, 1.4), ("monster_level", 0.0, 0.0)]);
        let friend = member("princess_eva", &[("Uber", 300.0, 1.0), ("tremor", 300.0, 1.0)]);
        let party = [&[63, 0, 0, 0, 1, 2, 3, 4][..], &named("Player", 5)].concat();
        super::super::tank::tests::pack(MAGIC, &[("member_0.ds2", hero), ("member_1.ds2", friend), ("party.ds2", party)])
    }

    #[test]
    fn ranks_change_with_their_experience() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Party"]["1"]["Name"], "Player");
        assert_eq!(doc.view["Party"]["1"]["Level"], 43);
        assert_eq!(doc.view["Party"]["2"]["Name"], "Princess Eva");
        // A rank with a fraction isn't one the game gives.
        assert_eq!(doc.view["Character 1"].as_object().unwrap().len(), 4);
        assert!(doc.set("/Character 1/Power: Energy Orb", 4.into()).is_err());
        assert!(doc.set("/Character 1/Fist of Stone: Groundshaker", 2.into()).is_err());
        doc.set("/Character 1/Melee: Barricade", 18.into()).unwrap();
        doc.set("/Character 2/Fist of Stone: Tremor", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let members = load(&out).unwrap();
        let at = members[1].skills[1].at;
        assert_eq!(members[1].data[at..at + 8], 7600f64.to_le_bytes());
        assert_eq!(members[0].data.len(), load(&d).unwrap()[0].data.len());
    }

    #[test]
    fn the_ranks_grow_and_every_skill_is_listed_once() {
        assert!(RANKS.windows(3).skip(1).all(|w| w[2] - w[1] >= w[1] - w[0]));
        let mut ids: Vec<&str> = SKILLS.iter().flat_map(|g| g.2).map(|s| s.0).collect();
        assert_eq!(ids.len(), 89);
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 89);
        assert_eq!(title("soul_of_strength"), "Soul of Strength");
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
