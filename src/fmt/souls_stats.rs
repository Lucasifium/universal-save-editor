//! Dark Souls I and III: the bars that follow an attribute. The slot keeps each bar's current,
//! highest and base value and the games load them as they are, so a changed attribute has to
//! change them too. Every table agrees with all values found in public saves.

/// Dark Souls III's attribute curve: between two stages the value grows by a power, or by one
/// that slows down (a negative exponent).
struct Curve {
    stage: [f64; 5],
    value: [f64; 5],
    power: [f64; 4],
}

impl Curve {
    fn at(&self, level: u32) -> u32 {
        let x = f64::from(level).clamp(self.stage[0], self.stage[4]);
        let i = (0..4).rfind(|&i| x >= self.stage[i]).unwrap_or(0);
        let r = (x - self.stage[i]) / (self.stage[i + 1] - self.stage[i]);
        let r = if self.power[i] > 0.0 { r.powf(self.power[i]) } else { 1.0 - (1.0 - r).powf(-self.power[i]) };
        (self.value[i] + (self.value[i + 1] - self.value[i]) * r + 1e-6).floor() as u32
    }
}

pub fn ds3_hp(vigor: u32) -> u32 {
    Curve { stage: [1.0, 15.0, 27.0, 50.0, 99.0], value: [300.0, 550.0, 1000.0, 1300.0, 1400.0], power: [2.0, -1.2, -1.5, -1.2] }.at(vigor)
}

pub fn ds3_fp(attunement: u32) -> u32 {
    Curve { stage: [1.0, 15.0, 35.0, 60.0, 99.0], value: [50.0, 120.0, 280.0, 350.0, 450.0], power: [1.1, 1.2, -1.2, -1.1] }.at(attunement)
}

pub fn ds3_stamina(endurance: u32) -> u32 {
    const T: [u8; 40] = [
        83, 84, 85, 86, 87, 88, 89, 91, 92, 94, 95, 97, 98, 100, 102, 104, 106, 108, 110, 112, 114, 116, 118, 120, 122, 125, 127, 129, 132, 134, 136, 139, 141, 144, 146, 149, 152, 154,
        157, 160,
    ];
    match endurance {
        0..=40 => u32::from(T[endurance.max(1) as usize - 1]),
        // One more point every six levels, and the last at 99.
        99.. => 170,
        n => 160 + (n - 40) / 6,
    }
}

/// A bar: current, highest and base value (u32 each) and the attribute that sets the base.
#[derive(Clone, Debug)]
pub struct Bar {
    pub name: &'static str,
    /// The attribute's pointer in the view, and its value when read.
    pub attribute: String,
    pub was: u32,
    pub at: [usize; 3],
    pub rule: fn(u32) -> u32,
}

impl Bar {
    fn read(&self, d: &[u8]) -> [u32; 3] {
        self.at.map(|o| d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap())))
    }

    /// The bar for another attribute value. Rings and the like raise the highest value above
    /// the base, so it keeps its proportion. `None` when nothing changes, or when the base in
    /// the save isn't the game's own (a mod's).
    pub fn at_level(&self, d: &[u8], attribute: u32) -> Option<[u32; 3]> {
        let [now, most, base] = self.read(d);
        if attribute == self.was || base != (self.rule)(self.was) || base == 0 || most == 0 {
            return None;
        }
        let new_base = (self.rule)(attribute);
        let scale = |v: u32, to: u32, from: u32| (u64::from(v) * u64::from(to) / u64::from(from)) as u32;
        let new_most = scale(most, new_base, base);
        Some([scale(now.min(most), new_most, most), new_most, new_base])
    }

    /// Current and highest value to show for an attribute value.
    pub fn shown(&self, d: &[u8], attribute: u32) -> [u32; 2] {
        let [now, most, _] = self.at_level(d, attribute).unwrap_or_else(|| self.read(d));
        [now, most]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_souls_3_bars() {
        // Values from public saves.
        for (level, hp) in [(12, 454), (19, 723), (20, 764), (21, 804), (22, 842), (24, 914), (25, 947), (27, 1000), (28, 1019), (29, 1038), (32, 1092), (33, 1109), (34, 1125)] {
            assert_eq!(ds3_hp(level), hp, "Vigor {level}");
        }
        for (level, fp) in [(10, 93), (11, 98), (14, 114), (15, 120), (16, 124), (18, 136), (19, 143), (20, 150), (22, 165)] {
            assert_eq!(ds3_fp(level), fp, "Attunement {level}");
        }
        for (level, stamina) in [(11, 95), (12, 97), (16, 104), (24, 120), (27, 127), (34, 144), (40, 160), (45, 160), (46, 161), (98, 169), (99, 170)] {
            assert_eq!(ds3_stamina(level), stamina, "Endurance {level}");
        }
        assert_eq!((ds3_hp(1), ds3_hp(99), ds3_fp(99), ds3_stamina(1)), (300, 1400, 450, 83));
    }

    #[test]
    fn a_bar_keeps_its_proportion() {
        let mut d = vec![0u8; 12];
        for (i, v) in [454u32, 590, 454].iter().enumerate() {
            d[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        let bar = Bar { name: "HP", attribute: String::new(), was: 12, at: [0, 4, 8], rule: ds3_hp };
        assert_eq!(bar.at_level(&d, 12), None);
        assert_eq!(bar.at_level(&d, 27), Some([999, 1299, 1000]));
        d[8] = 1; // not the game's own number: a mod
        assert_eq!(bar.at_level(&d, 27), None);
    }
}
