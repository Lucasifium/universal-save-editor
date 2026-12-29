//! InfraSpace `.sav`: lines with the version, the map and the date (see `framed`), then JSON of
//! up to 10 MB. The colony's resources are kept in hundredths.
//!
//! The factor, the names and what each research costs: infraspace-savegame-editor (heathcliff26,
//! Apache-2.0).

use super::jsondoc::{Builder, Field};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::HashSet;

pub const KIND: &str = "InfraSpace save";
const PART: i64 = 100;
const MOST: i64 = 1_000_000;
const RESOURCES: [(&str, &str); 4] = [("concrete", tx("Concrete")), ("steel", tx("Steel")), ("car", tx("Cars")), ("adamantine", tx("Adamantine"))];
const RULES: [(&str, &str); 6] = [
    ("noBuildingCosts", "No building costs"),
    ("allResearchUnlocked", "All research unlocked"),
    ("allUpgradesUnlocked", "All upgrades unlocked"),
    ("allNeedsSatisfied", "All needs satisfied"),
    ("trafficIsOnlyVisual", "Traffic is only visual"),
    ("trucksRoundTrip", "Trucks make round trips"),
];

/// Id, name and what it costs.
const RESEARCH: &[(&str, &str, i64)] = &[
    ("aiControlUnits", "AI control units", 200),
    ("adamantineMining", "Adamantine mining", 250),
    ("aluminiumMining", "Aluminium mining", 40),
    ("ammoniaExtraction", "Ammonia extraction", 350),
    ("cargoGondolas", "Cargo gondolas", 100),
    ("computers", "Computers", 75),
    ("concreteRoads", "Concrete roads", 40),
    ("culture", "Culture", 150),
    ("distribution", "Distribution", 50),
    ("droneFertilization", "Drone fertilization", 150),
    ("electronics", "Electronics", 40),
    ("farming", "Farming", 10),
    ("fastNeutronReactor", "Fast neutron reactor", 200),
    ("fence", "Fence", 50),
    ("fertilizer", "Fertilizer", 100),
    ("foodProcessing", "Food processing", 75),
    ("fourLaneRoads", "Four lane roads", 65),
    ("groundAcidityRegulation", "Ground acidity regulation", 250),
    ("groundWaterExtraction", "Ground water extraction", 150),
    ("heatExchanger", "Heat exchanger", 125),
    ("highSpeedRail", "High speed rail", 100),
    ("highTechWorkshop", "High tech workshop", 250),
    ("highways", "Highways", 100),
    ("holoDisplays", "Holo displays", 150),
    ("homeRobots", "Home robots", 150),
    ("improvedWindTurbineBlades", "Improved wind turbine blades", 25),
    ("industrialRobots", "Industrial robots", 100),
    ("iridiumMining", "Iridium mining", 100),
    ("largeMines", "Large mines", 150),
    ("lightningRail", "Lightning rail", 150),
    ("magneticFieldGeneration", "Magnetic field generation", 500),
    ("methane", "Methane", 50),
    ("methaneFermentation", "Methane fermentation", 250),
    ("methanePowerPlants", "Methane power plants", 100),
    ("motors", "Motors", 75),
    ("nanotubes", "Nanotubes", 100),
    ("neuralProcessors", "Neural processors", 100),
    ("nuclearPower", "Nuclear power", 150),
    ("oneWayRoads", "One way roads", 15),
    ("parks", "Parks", 100),
    ("particleFiltering", "Particle filtering", 125),
    ("pipes", "Pipes", 40),
    ("pixelBuilding", "Pixel building", 50),
    ("powerSubstation", "Power substation", 100),
    ("recycling", "Recycling", 125),
    ("schools", "Schools", 200),
    ("science2", "Science 2", 50),
    ("science3", "Science 3", 200),
    ("science4", "Science 4", 350),
    ("selfCleaningSolarPanels", "Self cleaning solar panels", 200),
    ("sightSeeing1", "Sightseeing 1", 150),
    ("sightSeeing2", "Sightseeing 2", 150),
    ("sixLaneRoads", "Six lane roads", 100),
    ("solarPanels", "Solar panels", 65),
    ("spaceshipConstruction", "Spaceship construction", 150),
    ("statue", "Statue", 125),
    ("steelMaking", "Steel making", 20),
    ("superconductor", "Superconductor", 100),
    ("superhighways", "Superhighways", 250),
    ("tanks", "Tanks", 50),
    ("terraforming", "Terraforming", 150),
    ("trains", "Trains", 200),
    ("uraniumMining", "Uranium mining", 75),
];

pub fn looks(text: &str) -> bool {
    let start = text.get(..text.len().min(400)).unwrap_or_default();
    start.trim_start().starts_with("{") && start.contains("\"mapSeed\"") && start.contains("\"mapGenVersion\"") && text.contains("\"trafficIsOnlyVisual\"") && text.contains("\"researchProgress\"")
}

pub fn parse(text: &str) -> Option<TreeDoc> {
    let mut b = Builder::new(text)?;
    for (id, name) in RESOURCES {
        if let Some(n) = b.num(&format!("/resources/{id}")).filter(|n| *n >= 0).map(|n| n / PART) {
            b.made(&["Resources", name], n, Field::Int(0, MOST.max(n)), id);
        }
    }
    for (id, name) in RULES {
        if let Some(on) = b.file.pointer(&format!("/worldSettings/{id}")).and_then(Value::as_bool) {
            b.made(&["Rules", name], on, Field::Flag, id);
        }
    }
    for (id, name, cost) in RESEARCH {
        b.int(&["Research", name], &format!("/researchManager/researchProgress/{id}"), 0, *cost);
    }
    Some(b.finish(KIND, Some(post), None))
}

fn post(file: &mut Value, view: &Value, tags: &HashSet<&str>) -> Result<(), String> {
    for (id, name) in RESOURCES.iter().filter(|r| tags.contains(r.0)) {
        let n = view["Resources"][name].as_i64().ok_or("expected a whole number")?;
        file["resources"][id] = (n * PART).into();
    }
    for (id, name) in RULES.iter().filter(|r| tags.contains(r.0)) {
        file["worldSettings"][id] = view["Rules"][name].clone();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up colony.
    const SAVE: &str = "InfraSpace\nInfraSpace 1.56.457\nCampaignMap\n01/01/2026 08:00:00\n{\n  \"mapSeed\": -1,\n  \"mapGenVersion\": 3,\n  \"totalGameTime\": 12.50,\n  \"worldSettings\": {\n    \"noBuildingCosts\": false,\n    \"trafficIsOnlyVisual\": false\n  },\n  \"resources\": {\n    \"concrete\": 40965,\n    \"steel\": 0\n  },\n  \"researchManager\": {\n    \"researchProgress\": {\n      \"farming\": 10,\n      \"computers\": 5\n    }\n  }\n}\n";

    #[test]
    fn a_colony_is_edited_behind_its_header() {
        let raw = ["\u{feff}", SAVE].concat().into_bytes();
        let mut d = crate::formats::decode(&raw);
        assert_eq!(crate::formats::encode(&d.layers, &d.content).unwrap(), raw);
        let crate::formats::Content::Tree(t) = &mut d.content else { panic!("not read") };
        assert_eq!((t.kind_name.as_str(), &t.view["Resources"]["Concrete"]), (KIND, &409.into()));
        t.set("/Resources/Concrete", 5_000.into()).unwrap();
        t.set("/Rules/No building costs", true.into()).unwrap();
        t.set("/Research/Computers", 75.into()).unwrap();
        assert!(t.set("/Research/Computers", 76.into()).is_err() && t.set("/Resources/Steel", 1_000_001.into()).is_err());
        let out = crate::formats::encode(&d.layers, &d.content).unwrap();
        let want = SAVE.replace("40965", "500000").replace("Costs\": false", "Costs\": true").replace("\"computers\": 5", "\"computers\": 75");
        assert_eq!(String::from_utf8(out).unwrap().trim_start_matches('\u{feff}'), want);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("colony.sav", SAVE.as_bytes(), 200);
    }
}
