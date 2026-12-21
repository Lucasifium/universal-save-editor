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

/// Dark Souls: max HP by Vitality from 1. The tables are from er-save-manager 1.7.0 (MIT,
/// Copyright (c) 2026 Hapfel).
#[rustfmt::skip]
const DS1_HP: [u16; 99] = [
    400, 415, 433, 451, 471, 490, 511, 531, 552, 573, 594, 616, 638, 659, 682, 698, 719, 742, 767, 793,
    821, 849, 878, 908, 938, 970, 1001, 1034, 1066, 1100, 1123, 1147, 1170, 1193, 1216, 1239, 1261, 1283, 1304, 1325,
    1346, 1366, 1386, 1405, 1424, 1442, 1458, 1474, 1489, 1500, 1508, 1517, 1526, 1535, 1544, 1553, 1562, 1571, 1580, 1588,
    1597, 1606, 1615, 1623, 1632, 1641, 1649, 1658, 1666, 1675, 1683, 1692, 1700, 1709, 1717, 1725, 1734, 1742, 1750, 1758,
    1767, 1775, 1783, 1791, 1799, 1807, 1814, 1822, 1830, 1837, 1845, 1852, 1860, 1867, 1874, 1881, 1888, 1894, 1900,
];
/// Dark Souls: stamina by Endurance from 1 to 40, where it stops.
#[rustfmt::skip]
const DS1_STAMINA: [u8; 40] = [
    80, 81, 82, 83, 84, 86, 87, 88, 90, 91, 93, 95, 97, 98, 100, 102, 104, 106, 108, 110,
    112, 115, 117, 119, 121, 124, 126, 129, 131, 133, 136, 139, 141, 144, 146, 149, 152, 154, 157, 160,
];

pub fn ds1_hp(vitality: u32) -> u32 {
    u32::from(DS1_HP[vitality.clamp(1, 99) as usize - 1])
}

pub fn ds1_stamina(endurance: u32) -> u32 {
    u32::from(DS1_STAMINA[endurance.clamp(1, 40) as usize - 1])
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
    fn dark_souls_1_bars() {
        for (level, hp) in [(1, 400), (14, 659), (30, 1100), (50, 1500), (99, 1900)] {
            assert_eq!(ds1_hp(level), hp, "Vitality {level}");
        }
        assert_eq!((ds1_stamina(1), ds1_stamina(40), ds1_stamina(99)), (80, 160, 160));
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
