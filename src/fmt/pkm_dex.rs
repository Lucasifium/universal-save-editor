//! The Pokédex of the Pokémon games from Diamond to Ultra Moon, and of Brilliant Diamond and
//! Shining Pearl. Layouts follow PKHeX (GPL-3.0).

use super::pkm::{base_for, Gen};
use super::pkm_rules::Edition;
use crate::i18n::tx;

pub const STATES: [&str; 3] = [tx("Not seen"), tx("Seen"), tx("Caught")];

#[derive(Clone, Copy, Debug)]
pub struct Dex {
    pub off: usize,
    pub edition: Edition,
    /// The language the save is played in, which an entry is written in.
    pub language: u8,
}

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
