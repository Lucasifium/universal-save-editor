//! Names of Into the Breach: weapons, mechs, pilots and squads by the ids its saves use.

use serde_json::{json, Value};

pub const RUN: &str = "Into the Breach: run";
pub const PROFILE: &str = "Into the Breach";

/// Whether a storage place holds a pilot.
pub fn is_pilot(v: &Value) -> bool {
    v.get("pilot") == Some(&Value::Bool(true))
}

/// A weapon the way storage keeps it.
pub fn weapon_slot(id: &str) -> Value {
    json!({ "weapon": id })
}

/// Where the pilot of a mech is.
pub fn pilot(mech: usize) -> String {
    format!("/SquadData/pawn{mech}/pilot")
}

/// The name of a storage place.
pub fn stored(slot: usize) -> String {
    format!("storage_{slot}")
}

/// Weapons a mech can be given, by name.
#[rustfmt::skip]
pub const WEAPONS: [(&str, &str); 118] = [
    ("Science_AcidShot", "A.C.I.D. Projector"),
    ("DeploySkill_AcidTank", "A.C.I.D. Tank"),
    ("Brute_PierceShot", "AP Cannon"),
    ("Ranged_BackShot", "Aegon Mortar"),
    ("Brute_Jetmech", "Aerial Bombs"),
    ("Ranged_Arachnoid", "Arachnoid Injector"),
    ("Science_MassShift", "Area Shift"),
    ("Ranged_Artillerymech", "Artemis Artillery"),
    ("Brute_Bombrun", "Astra Bombs"),
    ("Science_Pullmech", "Attraction Pulse"),
    ("Passive_AutoShields", "Auto-Shields"),
    ("Ranged_DeployBomb", "Bomb Dispenser"),
    ("Support_TC_Bombline", "Bombing Run"),
    ("Support_Boosters", "Boosters"),
    ("Ranged_Fireball", "Burning Mortar"),
    ("Prime_Lasermech", "Burst Beam"),
    ("Ranged_KO_Combo", "Cascading Resonator"),
    ("Ranged_Defensestrike", "Cluster Artillery"),
    ("Science_Confuse", "Confuse Shot"),
    ("Science_TC_Control", "Control Shot"),
    ("Passive_CritDefense", "Critical Shields"),
    ("Ranged_Ice", "Cryo-Launcher"),
    ("Brute_Shrapnel", "Def. Shrapnel"),
    ("Brute_KO_Combo", "EM Railgun"),
    ("Prime_Lightning", "Electric Whip"),
    ("Science_TC_Enrage", "Enrage Shot"),
    ("Prime_Areablast", "Explosive Vents"),
    ("Science_TelePush", "Explosive Warp"),
    ("Science_FireBeam", "Fire Beam"),
    ("Science_RainingFire", "Firestorm Generator"),
    ("Prime_KO_Crack", "Fissure Fist"),
    ("Passive_FlameImmune", "Flame Shielding"),
    ("Prime_Flamethrower", "Flame Thrower"),
    ("Support_Waterdrill", "Flood Drill"),
    ("Passive_ForceAmp", "Force Amp"),
    ("Science_TC_SwapOther", "Force Swap"),
    ("Brute_Fracture", "Fracturing Shells"),
    ("Science_FreezeBeam", "Frost Beam"),
    ("Ranged_Dual", "Gemini Missiles"),
    ("Brute_Grapple", "Grappling Hook"),
    ("Science_Gravwell", "Grav Well"),
    ("Support_TC_GridAtk", "Grid Assault"),
    ("Support_KO_GridCharger", "Grid Charger"),
    ("Support_GridDefense", "Grid Repulse"),
    ("Brute_TC_GuidedMissile", "Guided Missile"),
    ("Support_Refrigerate", "Heat Converter"),
    ("Passive_FireBoost", "Heat Engines"),
    ("Ranged_Wide", "Heavy Artillery"),
    ("Brute_Heavyrocket", "Heavy Rocket"),
    ("Brute_Sonic", "Hermes Engines"),
    ("Prime_Leap", "Hydraulic Legs"),
    ("Prime_TC_Punt", "Hydraulic Lifter"),
    ("Support_Blizzard", "Ice Generator"),
    ("Brute_Mirrorshot", "Janus Cannon"),
    ("Passive_Boosters", "Kickoff Boosters"),
    ("DeploySkill_Tank", "Light Tank"),
    ("Support_Confuse", "Mass Confusion"),
    ("Passive_Medical", "Medical Supplies"),
    ("Prime_Smash", "Mercury Fist"),
    ("Ranged_ScatterShot", "Micro-Artillery"),
    ("Support_Missiles", "Missile Barrage"),
    ("Passive_HealingSmoke", "Nanofilter Mending"),
    ("Passive_Defenses", "Networked Armor"),
    ("Passive_PlayerTurnShield", "Networked Shielding"),
    ("Brute_PhaseShot", "Phase Cannon"),
    ("Prime_Spear", "Prime Spear"),
    ("Prime_PrismLaser", "Prism Laser"),
    ("Passive_Psions", "Psionic Receiver"),
    ("DeploySkill_PullTank", "Pull-Tank"),
    ("Science_PushBeam", "Push Beam"),
    ("Brute_TC_DoubleShot", "Quick-Fire Rockets"),
    ("Brute_Sniper", "Rail Cannon"),
    ("Ranged_RainingVolley", "Raining Death"),
    ("Brute_Beetle", "Ramming Engines"),
    ("Ranged_TC_BounceShot", "Rebounding Volley"),
    ("Prime_TC_BendBeam", "Refractor Laser"),
    ("Support_Repair", "Repair Drop"),
    ("Passive_MassRepair", "Repair Field"),
    ("Science_Repulse", "Repulse"),
    ("Brute_KickBack", "Reverse Thrusters"),
    ("Brute_TC_Ricochet", "Ricochet Rocket"),
    ("Ranged_Rockthrow", "Rock Accelerator"),
    ("Prime_Rockmech", "Rock Launcher"),
    ("Ranged_Rocket", "Rocket Artillery"),
    ("Prime_RocketPunch", "Rocket Fist"),
    ("Science_KO_Crack", "Seismic Capacitor"),
    ("Support_Destruct", "Self-Destruct"),
    ("Science_LocalShield", "Shield Array"),
    ("Science_Placer", "Shield Placer"),
    ("Science_Shield", "Shield Projector"),
    ("Brute_Shockblast", "Shock Cannon"),
    ("Brute_Splitshot", "Shrapnel Cannon"),
    ("Prime_RightHook", "Sidewinder Fist"),
    ("Support_Smoke", "Smoke Bombs"),
    ("Support_SmokeDrop", "Smoke Drop"),
    ("Ranged_SmokeBlast", "Smoke Mortar"),
    ("Science_SmokeDefense", "Smoke Pellets"),
    ("Ranged_SmokeFire", "Smoldering Shells"),
    ("Prime_ShieldBash", "Spartan Shield"),
    ("Prime_TC_Feint", "Spring-Loaded Legs"),
    ("Passive_Burrows", "Stabilizers"),
    ("Passive_Electric", "Storm Generator"),
    ("Support_Force", "Targeted Strike"),
    ("Brute_Tankmech", "Taurus Cannon"),
    ("Science_Swap", "Teleporter"),
    ("Prime_WayTooBig", "The Big One"),
    ("Prime_Flamespreader", "Thermal Discharger"),
    ("Prime_Punchmech", "Titan Fist"),
    ("Prime_Sword", "Titanite Blade"),
    ("Ranged_Crack", "Tri-Rocket"),
    ("Brute_Unstable", "Unstable Cannon"),
    ("Passive_FriendlyFire", "Vek Hormones"),
    ("Prime_Shift", "Vice Fist"),
    ("Passive_Leech", "Viscera Nanobots"),
    ("Passive_VoidShock", "Void Shocker"),
    ("Prime_SpinFist", "Vortex Fist"),
    ("Ranged_Ignite", "Vulcan Artillery"),
    ("Support_Wind", "Wind Torrent"),
];

/// Mechs of the squads.
#[rustfmt::skip]
pub const MECHS: [(&str, &str); 28] = [
    ("ArtiMech", "Artillery Mech"),
    ("BeetleMech", "Techno-Beetle"),
    ("ChargeMech", "Charge Mech"),
    ("DStrikeMech", "Siege Mech"),
    ("ElectricMech", "Lightning Mech"),
    ("FlameMech", "Flame Mech"),
    ("GravMech", "Gravity Mech"),
    ("GuardMech", "Aegis Mech"),
    ("HornetMech", "Techno-Hornet"),
    ("IceMech", "Ice Mech"),
    ("IgniteMech", "Meteor Mech"),
    ("JetMech", "Jet Mech"),
    ("JudoMech", "Judo Mech"),
    ("LaserMech", "Laser Mech"),
    ("LeapMech", "Leap Mech"),
    ("MirrorMech", "Mirror Mech"),
    ("NanoMech", "Nano Mech"),
    ("PulseMech", "Pulse Mech"),
    ("PunchMech", "Combat Mech"),
    ("RockMech", "Rock Mech"),
    ("RockartMech", "Boulder Mech"),
    ("RocketMech", "Rocket Mech"),
    ("ScarabMech", "Techno-Scarab"),
    ("ScienceMech", "Defense Mech"),
    ("TankMech", "Cannon Mech"),
    ("TeleMech", "Swap Mech"),
    ("UnstableTank", "Unstable Mech"),
    ("WallMech", "Hook Mech"),
];

/// Pilots a new timeline can start with once they were found.
#[rustfmt::skip]
pub const PILOTS: [(&str, &str); 20] = [
    ("Pilot_Assassin", "Abe Isamu"),
    ("Pilot_Delusional", "Adam"),
    ("Pilot_Aquatic", "Archimedes"),
    ("Pilot_Rock", "Ariadne"),
    ("Pilot_Genius", "Bethany Jones"),
    ("Pilot_Soldier", "Camila Vera"),
    ("Pilot_Leader", "Chen Rong"),
    ("Pilot_Warrior", "Gana"),
    ("Pilot_Repairman", "Harold Schmidt"),
    ("Pilot_Hotshot", "Henry Kwan"),
    ("Pilot_Medic", "Isaac Jones"),
    ("Pilot_Arrogant", "Kai Miller"),
    ("Pilot_Mantis", "Kazaaakpleth"),
    ("Pilot_Youth", "Lily Reed"),
    ("Pilot_Zoltan", "Mafan"),
    ("Pilot_Chemical", "Morgan Lejeune"),
    ("Pilot_Recycler", "Prospero"),
    ("Pilot_Original", "Ralph Karlsson"),
    ("Pilot_Caretaker", "Rosie Rivets"),
    ("Pilot_Miner", "Silica"),
];

/// The squads in the order the profile keeps them. The two without a name are the random and
/// the custom squad, always there.
#[rustfmt::skip]
pub const SQUADS: [&str; 16] = [
    "Rift Walkers",
    "Rusting Hulks",
    "Zenith Guard",
    "Blitzkrieg",
    "Steel Judoka",
    "Flame Behemoths",
    "Frozen Titans",
    "Hazardous Mechs",
    "",
    "",
    "Secret Squad",
    "Bombermechs",
    "Arachnophiles",
    "Mist Eaters",
    "Heat Sinkers",
    "Cataclysm",
];
