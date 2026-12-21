//! The cards of Balatro: what the game keeps for each rank, suit, enhancement, edition and seal.

/// Name, letter in the card's id, order among the suits, sign.
pub const SUITS: [(&str, char, f64, char); 4] = [("Spades", 'S', 0.04, '\u{2660}'), ("Hearts", 'H', 0.03, '\u{2665}'), ("Clubs", 'C', 0.02, '\u{2663}'), ("Diamonds", 'D', 0.01, '\u{2666}')];

/// Name, letter in the card's id, chips, order among the face cards.
pub const RANKS: [(&str, char, i64, f64); 13] = [
    ("2", '2', 2, 0.0),
    ("3", '3', 3, 0.0),
    ("4", '4', 4, 0.0),
    ("5", '5', 5, 0.0),
    ("6", '6', 6, 0.0),
    ("7", '7', 7, 0.0),
    ("8", '8', 8, 0.0),
    ("9", '9', 9, 0.0),
    ("10", 'T', 10, 0.0),
    ("Jack", 'J', 10, 0.1),
    ("Queen", 'Q', 10, 0.2),
    ("King", 'K', 10, 0.3),
    ("Ace", 'A', 11, 0.4),
];

/// What the game keeps for each enhancement.
pub struct Enhancement {
    pub label: &'static str,
    pub center: &'static str,
    pub name: &'static str,
    pub effect: &'static str,
    /// Its place in the game's list, which plain cards don't have.
    pub order: Option<i64>,
    pub values: &'static [(&'static str, f64)],
}

impl Enhancement {
    pub fn set(&self) -> &'static str {
        if self.order.is_some() {
            "Enhanced"
        } else {
            "Default"
        }
    }
}

pub const ENHANCEMENTS: [Enhancement; 9] = [
    Enhancement { label: "Base Card", center: "c_base", name: "Default Base", effect: "Base", order: None, values: &[] },
    Enhancement { label: "Bonus Card", center: "m_bonus", name: "Bonus", effect: "Bonus Card", order: Some(2), values: &[("bonus", 30.0)] },
    Enhancement { label: "Mult Card", center: "m_mult", name: "Mult", effect: "Mult Card", order: Some(3), values: &[("mult", 4.0)] },
    Enhancement { label: "Wild Card", center: "m_wild", name: "Wild Card", effect: "Wild Card", order: Some(4), values: &[] },
    Enhancement { label: "Glass Card", center: "m_glass", name: "Glass Card", effect: "Glass Card", order: Some(5), values: &[("x_mult", 2.0), ("extra", 4.0)] },
    Enhancement { label: "Steel Card", center: "m_steel", name: "Steel Card", effect: "Steel Card", order: Some(6), values: &[("h_x_mult", 1.5)] },
    Enhancement { label: "Stone Card", center: "m_stone", name: "Stone Card", effect: "Stone Card", order: Some(7), values: &[("bonus", 50.0)] },
    Enhancement { label: "Gold Card", center: "m_gold", name: "Gold Card", effect: "Gold Card", order: Some(8), values: &[("h_dollars", 3.0)] },
    Enhancement { label: "Lucky Card", center: "m_lucky", name: "Lucky Card", effect: "Lucky Card", order: Some(9), values: &[("mult", 20.0), ("p_dollars", 20.0)] },
];

/// Values an enhancement may set, with what a plain card holds.
pub const PLAIN: [(&str, f64); 6] = [("bonus", 0.0), ("mult", 0.0), ("x_mult", 1.0), ("h_x_mult", 0.0), ("h_dollars", 0.0), ("p_dollars", 0.0)];

/// Shown name, the game's own word, the value it adds.
pub const EDITIONS: [(&str, &str, Option<(&str, f64)>); 5] =
    [(NO_EDITION, "", None), ("Foil", "foil", Some(("chips", 50.0))), ("Holographic", "holo", Some(("mult", 10.0))), ("Polychrome", "polychrome", Some(("x_mult", 1.5))), ("Negative", "negative", None)];

pub const NO_EDITION: &str = "No edition";
pub const NO_SEAL: &str = "No seal";
pub const SEALS: [&str; 5] = [NO_SEAL, "Gold", "Red", "Blue", "Purple"];
