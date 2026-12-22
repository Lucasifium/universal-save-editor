//! Numbers Hyper Light Drifter keeps in its lists.

pub const NAME: &str = "Hyper Light Drifter";

/// Number and name of each gun.
pub const GUNS: [(i64, &str); 6] = [(1, "Pistol"), (2, "Zaliska"), (21, "Laser Rifle"), (23, "Railgun"), (43, "Shotgun"), (41, "Diamond Shotgun")];

/// The upgrades sold in town.
pub const SKILLS: [(i64, &str); 6] = [(1, "Charged Slash"), (2, "Projectile Deflect"), (3, "Phantom Slash"), (4, "Chain Dash"), (5, "Projectile Shield"), (6, "Dash Stab")];

/// The key of an area's modules in `cl`, then the number of each module.
pub const MODULES: [(&str, [&str; 8]); 4] = [
    ("6", ["-1084059", "-1047430", "-932471", "-902212", "-1895481", "-813235", "-767783", "-1137428"]),
    ("7", ["-255100", "-187905", "-167326", "-53392", "-118694", "-88709", "-68841", "-18778"]),
    ("8", ["-416223", "-417825", "-602007", "-596678", "-555279", "-398635", "-386457", "-676357"]),
    ("9", ["101387", "185267", "206139", "266784", "335443", "353953", "403666", "435082"]),
];

/// cap: the game has 185 gearbits.
pub const GEARBITS: i64 = 185;
/// cap: the game has 16 keys.
pub const KEYS: i64 = 16;
/// cap: the shop sells two more places.
pub const PLACES: i64 = 2;
