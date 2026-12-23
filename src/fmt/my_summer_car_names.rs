//! Names in a My Summer Car save.

use crate::i18n::tx;

/// What follows a part's or a wheel's name in the file.
pub const INSTALLED: &str = "Installed";
pub const BOLTED: &str = "Bolted";
pub const CORNER: &str = "Corner";

/// Name, fuel and odometer of each vehicle; empty where the file has none.
pub const VEHICLES: [(&str, &str, &str); 7] = [
    ("Satsuma", "", "/Odometer"),
    ("Hayosiko", "/VanFuelLevel", "/HayoOdometer"),
    ("Gifu", "/GifuFuelLevel", "/GifuOdometer"),
    ("Ferndale", "/MuscleFuelLevel", ""),
    ("Ruscko", "/RusckoFuelLevel", ""),
    ("Kekmet", "/TractorFuelLevel", ""),
    ("Jonnez", "/MopedFuelLevel", ""),
];

pub const KEYS: [(&str, &str); 6] =
    [("Satsuma", "/KeySatsuma"), ("Hayosiko", "/KeyHayosiko"), ("Gifu", "/KeyGifu"), ("Ferndale", "/KeyFerndale"), ("Ruscko", "/KeyRuscko"), (tx("Home"), "/KeyHome")];
