//! The Pokédex of the Pokémon games from Diamond to Ultra Moon, of Brilliant Diamond and
//! Shining Pearl, Sword and Shield, and Scarlet and Violet. Layouts follow PKHeX (GPL-3.0).

use super::pkm::{base_for, sv_number, Gen};
use super::pkm_rules::Edition;
use crate::i18n::tx;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const STATES: [&str; 3] = [tx("Not seen"), tx("Seen"), tx("Caught")];

#[derive(Clone, Copy, Debug)]
pub struct Dex {
    pub off: usize,
    pub edition: Edition,
    /// The language the save is played in, which an entry is written in.
    pub language: u8,
    /// Where the lists that came with later versions are: the Isle of Armor and the Crown Tundra
    /// for Sword and Shield. Scarlet and Violet moved the whole Pokédex to the first of these,
    /// and have Blueberry's numbers when there is a second.
    pub later: [Option<usize>; 2],
}

/// A species in the Switch games: its form there and its number in each of the three regional
/// Pokédexes (0: not in it).
struct Entry {
    form: usize,
    numbers: [usize; 3],
}

/// The entries of Sword and Shield, or of Scarlet and Violet.
fn entries(sv: bool) -> &'static HashMap<usize, Entry> {
    static T: OnceLock<[HashMap<usize, Entry>; 2]> = OnceLock::new();
    &T.get_or_init(|| {
        let src = crate::packed_text!("fmt/data/pkm_dex_switch.txt");
        let (swsh, sv) = src.split_once("[sv]").unwrap_or((src, ""));
        [swsh, sv].map(|part| {
            let row = |l: &str| -> Option<(usize, Entry)> {
                let n: Vec<usize> = l.split(' ').map(|x| x.parse().ok()).collect::<Option<_>>()?;
                let [species, form, a, b, c] = n[..] else { return None };
                Some((species, Entry { form, numbers: [a, b, c] }))
            };
            part.lines().filter_map(row).collect()
        })
    })[usize::from(sv)]
}

/// Bytes of one entry: Sword and Shield, Scarlet and Violet at first, and since version 2.0.1.
const SWSH: usize = 0x30;
const PALDEA: usize = 0x18;
const KITAKAMI: usize = 0x20;
/// Bytes the blocks of Scarlet and Violet need to have.
pub const SV_BLOCKS: [usize; 2] = [1026 * PALDEA, 1026 * KITAKAMI];
pub const SWSH_BLOCKS: [usize; 3] = [400 * SWSH, 211 * SWSH, 210 * SWSH];

/// Where a game with one bit per species has its lists: caught, seen (as male, female, and shiny of both), then which of
/// those is on show.
struct Bits {
    caught: usize,
    seen: usize,
    size: usize,
    /// Seen and shown forms: where they are, and the bytes of each of the four lists
    forms: Option<(usize, usize)>,
    /// Languages per species, and where they are
    languages: (usize, usize),
}

/// Species with forms of their own in the Pokédex and the place of the first one.
const FORMS: [(usize, usize); 75] = [
    (201, 0), (386, 28), (492, 32), (487, 34), (479, 36), (422, 42), (423, 44), (412, 46), (413, 49), (351, 52), (421, 56), (585, 58), (586, 62), (648, 66), (555, 68), (550, 70),
    // Black 2 and White 2
    (646, 72), (647, 75), (642, 77), (641, 79), (645, 81),
    // X and Y
    (666, 83), (669, 103), (670, 108), (671, 114), (710, 119), (711, 123), (681, 127), (716, 129), (3, 131), (6, 133), (9, 136), (65, 138), (94, 140), (115, 142), (127, 144),
    (130, 146), (142, 148), (150, 150), (181, 153), (212, 155), (214, 157), (229, 159), (248, 161), (257, 163), (282, 165), (303, 167), (306, 169), (308, 171), (310, 173),
    // Omega Ruby and Alpha Sapphire
    (25, 189), (720, 196), (15, 198), (18, 200), (80, 202), (208, 204), (254, 206), (260, 208), (302, 210), (319, 212), (323, 214), (334, 216), (362, 218), (373, 220), (376, 222),
    (384, 224), (428, 226), (475, 228), (531, 230), (719, 232), (382, 234), (383, 236), (493, 238), (649, 256), (676, 261),
];
/// The last forms of X and Y, for species that came after 310.
const FORMS_XY: [(usize, usize); 7] = [(354, 175), (359, 177), (380, 179), (381, 181), (445, 183), (448, 185), (460, 187)];

fn get(d: &[u8], at: usize, bit: usize) -> bool {
    d[at + bit / 8] >> (bit % 8) & 1 == 1
}
fn set(d: &mut [u8], at: usize, bit: usize) {
    d[at + bit / 8] |= 1 << (bit % 8);
}

impl Dex {
    fn gen(&self) -> Gen {
        match self.edition {
            Edition::DiamondPearl | Edition::Platinum | Edition::HeartGoldSoulSilver => Gen::G4,
            Edition::BlackWhite | Edition::Black2White2 => Gen::G5,
            Edition::XY | Edition::RubySapphire => Gen::G6,
            Edition::DiamondPearlRemakes => Gen::G8b,
            Edition::SwordShield => Gen::G8,
            Edition::ScarletViolet => Gen::G9,
            _ => Gen::G7,
        }
    }
    fn bits(&self) -> Bits {
        let five = |form: usize| Bits { caught: 8, seen: 0x5C, size: 0x54, forms: Some((0x2FC, form)), languages: (7, 0x2FC + form * 4) };
        let six = |form: usize| Bits { caught: 8, seen: 0x68, size: 0x60, forms: Some((0x368, form)), languages: (7, 0x368 + form * 4) };
        match self.edition {
            Edition::BlackWhite => five(9),
            Edition::Black2White2 => five(11),
            Edition::XY => six(0x18),
            Edition::RubySapphire => six(0x26),
            _ => Bits { caught: 0x88, seen: 0xF0, size: 0x8C, forms: None, languages: (9, 0x550) },
        }
    }
    /// The place of a species' first form in the lists of forms.
    fn first_form(&self, species: usize) -> Option<usize> {
        let most = match self.edition {
            Edition::BlackWhite => 72,
            Edition::Black2White2 => 83,
            Edition::XY => 189,
            _ => 262,
        };
        FORMS.iter().chain(&FORMS_XY).find(|f| f.0 == species && f.1 < most).map(|f| f.1)
    }
    /// Is the species in this game's Pokédex, with the parts of the game the save has?
    pub fn lists(&self, species: usize) -> bool {
        match self.gen() {
            Gen::G8 => self.entry8(species).is_some(),
            Gen::G9 => entries(true).get(&species).is_some_and(|e| self.group9(e).is_some()),
            _ => true,
        }
    }
    /// Where a species of Sword and Shield has its entry, and the form it is there in.
    fn entry8(&self, species: usize) -> Option<(usize, usize)> {
        let e = entries(false).get(&species)?;
        let blocks = [Some(self.off), self.later[0], self.later[1]];
        // The first Pokédex a species is in keeps it.
        let (block, n) = blocks.into_iter().zip(e.numbers).find(|(_, n)| *n > 0)?;
        Some((block? + (n - 1) * SWSH, e.form))
    }
    /// Which Pokédex of Scarlet and Violet a species is listed in first, and its number there.
    fn group9(&self, e: &Entry) -> Option<(usize, usize)> {
        let open = [true, self.later[0].is_some(), self.later[1].is_some()];
        (0..3).find(|&i| e.numbers[i] > 0 && open[i]).map(|i| (i, e.numbers[i]))
    }
    fn at9(&self, species: usize) -> usize {
        match self.later[0] {
            Some(new) => new + sv_number(species) * KITAKAMI,
            None => self.off + sv_number(species) * PALDEA,
        }
    }
    /// Its language as the games from Sword and Shield on number them.
    fn language8(&self) -> usize {
        match self.language {
            l @ 1..=5 => usize::from(l) - 1,
            l @ 7..=10 => usize::from(l) - 2,
            _ => 1,
        }
    }

    /// Every species is one gender or the other here; those without one count as male.
    fn is_female(&self, species: usize) -> bool {
        base_for(self.gen(), species, 0).is_some_and(|b| b.gender == 254)
    }

    /// 0 for a Pokémon that was never seen, 1 for seen and 2 for caught.
    pub fn state(&self, d: &[u8], species: usize) -> usize {
        let (o, bit) = (self.off, species - 1);
        match self.gen() {
            Gen::G4 if get(d, o + 4, bit) => 2,
            Gen::G4 => usize::from(get(d, o + 0x44, bit)),
            // Just having heard of one counts as not seen.
            Gen::G8 => match self.entry8(species) {
                Some((at, _)) if d[at + 0x20] & 1 == 1 => 2,
                Some((at, _)) => usize::from(d[at..at + 0x20].iter().any(|&b| b != 0)),
                None => 0,
            },
            Gen::G9 => {
                let at = self.at9(species);
                let any = |from: usize| d[from..from + 4].iter().any(|&b| b != 0);
                match self.later[0] {
                    Some(_) if any(at) => 2,
                    Some(_) => usize::from(any(at + 4)),
                    None => (d[at] as usize).clamp(1, 3) - 1,
                }
            }
            Gen::G8b => (d[o + bit * 4] as usize).clamp(1, 3) - 1,
            _ => {
                let b = self.bits();
                if get(d, o + b.caught, bit) { 2 } else { usize::from((0..4).any(|k| get(d, o + b.seen + k * b.size, bit))) }
            }
        }
    }

    /// Notes a Pokémon as seen or caught, along with what the game keeps about it.
    pub fn raise(&self, d: &mut [u8], species: usize, state: usize) {
        let was = self.state(d, species);
        if state <= was {
            return;
        }
        let female = usize::from(self.is_female(species));
        match self.gen() {
            Gen::G4 => self.raise4(d, species, state, was),
            Gen::G8b => self.raise8b(d, species, state, was),
            Gen::G8 => self.raise8(d, species, state, was),
            Gen::G9 => self.raise9(d, species, state, was),
            _ => {
                let (o, bit, b) = (self.off, species - 1, self.bits());
                if was == 0 {
                    set(d, o + b.seen + female * b.size, bit);
                    let shown = b.seen + 4 * b.size;
                    if !(0..4).any(|k| get(d, o + shown + k * b.size, bit)) {
                        set(d, o + shown + female * b.size, bit);
                    }
                    if let (Some((forms, len)), Some(first)) = (b.forms, self.first_form(species)) {
                        set(d, o + forms, first);
                        set(d, o + forms + 2 * len, first);
                    }
                    if self.edition == Edition::RubySapphire {
                        // It also counts how many were met.
                        let at = o + 0x684 + species * 2;
                        d[at] = d[at].max(u8::from(d[at + 1] == 0));
                    }
                }
                if state == 2 {
                    set(d, o + b.caught, bit);
                    if self.edition == Edition::XY && species <= 649 {
                        // The ones that aren't from Kalos have a list too.
                        set(d, o + 0x64C, bit);
                    }
                    // Languages are in the order of their numbers, but there is no sixth. Generation 5 only
                    // keeps them for the older Pokémon.
                    let (n, at) = b.languages;
                    let language = match self.language as usize {
                        l @ 1..=5 => l - 1,
                        l @ 7..=10 => l - 2,
                        _ => 1,
                    };
                    if language < n && (self.gen() != Gen::G5 || species <= 493) {
                        set(d, o + at, bit * n + language);
                    }
                }
            }
        }
    }

    fn raise8(&self, d: &mut [u8], species: usize, state: usize, was: usize) {
        let Some((at, form)) = self.entry8(species) else { return };
        let female = usize::from(base_for(Gen::G8, species, form).is_some_and(|b| b.gender == 254));
        if was == 0 {
            // The forms seen: male, female, then the shiny ones of both.
            set(d, at + female * 8, form);
        }
        if state == 2 {
            set(d, at + 0x20, 0);
            set(d, at + 0x20, 2 + self.language8());
            // The form and gender on show, and how many were battled.
            let shown = u32::from_le_bytes([d[at + 0x20], d[at + 0x21], d[at + 0x22], d[at + 0x23]]);
            let shown = shown & !(0x1FFF << 15) & !(3 << 29) | (form as u32) << 15 | (female as u32) << 29;
            d[at + 0x20..at + 0x24].copy_from_slice(&shown.to_le_bytes());
            if d[at + 0x24..at + 0x28] == [0; 4] {
                d[at + 0x24] = 1;
            }
        }
    }

    fn raise9(&self, d: &mut [u8], species: usize, state: usize, was: usize) {
        let Some(e) = entries(true).get(&species) else { return };
        let at = self.at9(species);
        let gender = match base_for(Gen::G9, species, e.form).map(|b| b.gender) {
            Some(254) => 1,
            Some(255) => 2,
            _ => 0,
        };
        if self.later[0].is_some() {
            if was == 0 {
                // Seen, and heard of; then the gender, and its usual colours.
                set(d, at + 4, e.form);
                set(d, at + 8, e.form);
                d[at + 0x12] |= 1 << gender;
                d[at + 0x13] |= 1;
            }
            if state == 2 {
                set(d, at, e.form);
                set(d, at + 0x10, self.language8());
                for (i, n) in e.numbers.iter().enumerate() {
                    let shown = at + 0x14 + i * 4;
                    if *n > 0 && d[shown] == 0 {
                        d[shown..shown + 3].copy_from_slice(&[e.form as u8, gender, 0]);
                    }
                }
            }
        } else {
            if was == 0 {
                // New, unless its neighbours already told of it.
                d[at + 0xD] |= u8::from(d[at] == 0);
                set(d, at + 4, e.form);
                d[at + 8] |= 1 << gender;
            }
            d[at] = d[at].max(state as u8 + 1);
            if state == 2 {
                set(d, at + 0xA, self.language8());
                d[at + 0x10] = e.form as u8;
                d[at + 0x14] = gender;
            }
        }
        // The entries next to one that was caught are heard of, but those of the starters.
        let (Some((group, n)), 2) = (self.group9(e), state) else { return };
        for near in [n - 1, n + 1] {
            if group == 0 && near <= 9 {
                continue;
            }
            let Some((&s, _)) = entries(true).iter().find(|(_, x)| self.group9(x) == Some((group, near))) else { continue };
            let at = self.at9(s);
            if self.later[0].is_some() {
                if d[at + 8..at + 12] == [0; 4] {
                    d[at + 8] = 1;
                }
            } else {
                d[at] = d[at].max(1);
            }
        }
    }

    fn raise4(&self, d: &mut [u8], species: usize, state: usize, was: usize) {
        let (o, bit) = (self.off, species - 1);
        let hgss = self.edition == Edition::HeartGoldSoulSilver;
        let forms = o + 0x108;
        if was == 0 {
            set(d, o + 0x44, bit);
            // The first gender seen and the second one, the same for one of them.
            for list in [0x84, 0xC4] {
                let at = o + list + bit / 8;
                d[at] = d[at] & !(1 << (bit % 8)) | u8::from(self.is_female(species)) << (bit % 8);
            }
            // The forms in the order they were seen. A slot with all bits set is free.
            let extra = forms + if hgss { 0x3C } else { 0x20 } + 0x1F4;
            let first = match species {
                422 => Some((forms, 1)),
                423 => Some((forms + 1, 1)),
                412 => Some((forms + 2, 3)),
                413 => Some((forms + 3, 3)),
                201 => Some((forms + 4, 0xFF)),
                386 => Some((o + 0x43, 15)),
                479 if self.edition != Edition::DiamondPearl => Some((extra, 7)),
                492 if self.edition != Edition::DiamondPearl => Some((extra + 4, 1)),
                487 if self.edition != Edition::DiamondPearl => Some((extra + 5, 1)),
                172 if hgss => Some((extra + 6, 3)),
                _ => None,
            };
            if let Some((at, slot)) = first {
                d[at] &= !slot;
            }
        }
        if state == 2 {
            set(d, o + 4, bit);
            if self.edition == Edition::DiamondPearl {
                // Only entries from another language are noted there.
                return;
            }
            let language = match self.language {
                1 | 8 => 0,
                3 => 2,
                4 => 4,
                5 => 3,
                7 => 5,
                _ => 1,
            };
            d[forms + if hgss { 0x3C } else { 0x20 } + species] |= 1 << language;
        }
    }

    fn raise8b(&self, d: &mut [u8], species: usize, state: usize, was: usize) {
        let (o, bit) = (self.off, species - 1);
        const SPECIES: usize = 493 * 4;
        if was == 0 {
            // Shiny male, shiny female, male, female
            d[o + SPECIES * (3 + usize::from(self.is_female(species))) + bit * 4] = 1;
            // Forms come next: the plain ones of a species, then its shiny ones.
            let mut at = o + SPECIES * 5;
            for (s, count) in [(201, 28), (351, 4), (386, 4), (412, 3), (413, 3), (414, 3), (421, 2), (422, 2), (423, 2), (479, 6), (487, 2), (492, 2), (493, 18)] {
                if s == species {
                    d[at] = 1;
                }
                at += count * 8;
            }
        }
        d[o + bit * 4] = state as u8 + 1;
        if state == 2 {
            let language = match self.language {
                l @ 1..=5 => l - 1,
                l @ 7..=10 => l - 2,
                _ => 1,
            };
            let at = o + 0x30B0 - SPECIES + bit * 4 + usize::from(language / 8);
            d[at] |= 1 << (language % 8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every species of the Switch games goes from unseen to seen to caught without touching
    /// another species' entry, whichever parts of the game the save has.
    #[test]
    fn switch_entries_are_raised_one_by_one() {
        let end = |sizes: &[usize]| sizes.iter().sum::<usize>();
        let sw = SWSH_BLOCKS;
        let cases = [
            (Edition::SwordShield, [None, None], sw[0], 400),
            (Edition::SwordShield, [Some(sw[0]), Some(sw[0] + sw[1])], end(&sw), 0),
            (Edition::ScarletViolet, [None, None], SV_BLOCKS[0], 400),
            (Edition::ScarletViolet, [Some(SV_BLOCKS[0]), Some(end(&SV_BLOCKS))], end(&SV_BLOCKS), 0),
        ];
        for (edition, later, len, count) in cases {
            let dex = Dex { off: 0, edition, language: 2, later };
            let listed: Vec<usize> = (1..=1025).filter(|&s| dex.lists(s)).collect();
            assert!(if count > 0 { listed.len() == count } else { listed.len() > 550 }, "{}", listed.len());
            let mut d = vec![0; len];
            for (i, &s) in listed.iter().enumerate() {
                assert_eq!(dex.state(&d, s), 0, "{s}");
                dex.raise(&mut d, s, 1);
                assert_eq!(dex.state(&d, s), 1, "{s}");
                dex.raise(&mut d, s, 2);
                assert_eq!(dex.state(&d, s), 2, "{s}");
                // Never lowered, and nothing changes the second time.
                let was = d.clone();
                dex.raise(&mut d, s, 1);
                dex.raise(&mut d, s, 2);
                assert!(d == was, "{s}");
                if i % 50 == 0 {
                    assert_eq!(listed.iter().filter(|&&s| dex.state(&d, s) == 2).count(), i + 1);
                }
            }
            assert_eq!(listed.iter().filter(|&&s| dex.state(&d, s) == 2).count(), listed.len());
        }
    }
}
