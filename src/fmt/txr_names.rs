//! Tokyo Xtreme Racer (2025): cars, engines and parts, from the tables of
//! tokyo-xtreme-racer-save-editor by JuliusNarvasa (MIT).

/// A car's id in the save, its name, its own engine and whether the shops sell it ("shop"), only
/// with a paid pack ("dlc") or not at all ("none").
pub fn cars() -> impl Iterator<Item = [&'static str; 4]> {
    crate::packed_text!("fmt/data/txr_cars.tsv").lines().filter_map(|l| l.split('\t').collect::<Vec<_>>().try_into().ok())
}

pub const CARS: &str = "/user_info/MyCars";

/// Whether this name in the save says which car, engine or part it is.
pub fn is_car_part(kind: &str, ptr: &str) -> bool {
    ptr.starts_with(CARS) && ["/CarNameId", "/EngineNameId", "/EquipLevel"].iter().any(|e| ptr.ends_with(e)) && kind.contains("BP_SaveData_C")
}

/// The engines a car can be given.
pub const ENGINES: &[(&str, &str)] =
    &[("EgRp_2JZ_GTE", "2JZ-GTE"), ("EgRp_20B", "20B"), ("EgRp_RB26DETT", "RB26DETT"), ("EgRp_VR38DETT", "VR38DETT"), ("EgRp_JNC", "JNC"), ("EgRp_1LR-GUE", "1LR-GUE")];

pub const LEVEL: &str = "EVehicleTuneLevel::";

/// Part, column title and the best level the shop sells. A tuner can take the first three one higher.
pub const PARTS: &[(&str, &str, i64)] = &[
    ("PowerUnit", crate::i18n::tx("Engine"), 8),
    ("IntakeSystem", crate::i18n::tx("Intake"), 5),
    ("ExhaustSystem", crate::i18n::tx("Exhaust"), 5),
    ("Transmission", crate::i18n::tx("Transmission"), 5),
    ("Clutch", crate::i18n::tx("Clutch"), 5),
    ("Suspension", crate::i18n::tx("Suspension"), 5),
    ("Brake", crate::i18n::tx("Brakes"), 5),
    ("Body", crate::i18n::tx("Car body"), 5),
    ("FrontTire", crate::i18n::tx("Front tires"), 5),
    ("RearTire", crate::i18n::tx("Rear tires"), 5),
    ("LSD", crate::i18n::tx("Differential"), 3),
    ("Nitro", crate::i18n::tx("Nitro"), 3),
];

/// The number of a tuning level (`Normal` is 0).
pub fn level_number(text: &str) -> Option<i64> {
    match text.strip_prefix(LEVEL)? {
        "Normal" => Some(0),
        l => l.strip_prefix("Level")?.parse().ok(),
    }
}

pub fn level_text(n: i64) -> String {
    if n == 0 {
        format!("{LEVEL}Normal")
    } else {
        format!("{LEVEL}Level{n}")
    }
}
