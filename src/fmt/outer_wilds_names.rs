//! Outer Wilds: the entries of the ship log by place and the signals the signalscope can know.

/// `(place, [(start of the ids of its facts, name)])`. The facts of an entry end in `_X1`, `_R1` and so on.
pub const LOG: &[(&str, &[(&str, &str)])] = &[
    (
        "Sun Station",
        &[
            ("S_SUNSTATION", "Sun Station"),
        ],
    ),
    (
        "Ember Twin",
        &[
            ("CT_CHERT", "Chert's Camp"),
            ("CT_QUANTUM_MOON_LOCATOR", "Quantum Moon Locator"),
            ("CT_GRAVITY_CANNON", "Gravity Cannon"),
            ("CT_ESCAPE_POD", "Escape Pod 2"),
            ("CT_HIGH_ENERGY_LAB", "High Energy Lab"),
            ("CT_WARP_TOWER_MAP", "Ash Twin Tower Designs"),
            ("CT_SUNLESS_CITY", "The Sunless City"),
            ("CT_ANGLERFISH_FOSSIL", "Anglerfish Fossil"),
            ("CT_QUANTUM_CAVES", "Quantum Caves"),
            ("CT_LAKEBED_CAVERN", "Lakebed Cave"),
        ],
    ),
    (
        "Ash Twin",
        &[
            ("TT_WARP_TOWERS", "Ash Twin Towers"),
            ("TT_TIME_LOOP_DEVICE", "Ash Twin Project"),
        ],
    ),
    (
        "Timber Hearth",
        &[
            ("TH_VILLAGE", "Village"),
            ("TH_ZERO_G_CAVE", "Zero-G Cave"),
            ("TH_IMPACT_CRATER", "Dark Bramble Seed"),
            ("TH_NOMAI_MINE", "Nomai Mines"),
            ("TH_QUANTUM_SHARD", "Quantum Grove"),
            ("TH_RADIO_TOWER", "Radio Tower"),
        ],
    ),
    (
        "The Attlerock",
        &[
            ("TM_ESKER", "Esker's Camp"),
            ("TM_NORTH_POLE", "Lunar Lookout"),
            ("TM_EYE_LOCATOR", "Eye Signal Locator"),
        ],
    ),
    (
        "Brittle Hollow",
        &[
            ("BH_RIEBECK", "Riebeck's Camp"),
            ("BH_GRAVITY_CANNON", "Gravity Cannon"),
            ("BH_QUANTUM_RESEARCH_TOWER", "Tower of Quantum Knowledge"),
            ("BH_QUANTUM_SHARD", "Quantum Shard"),
            ("BH_WARP_RECEIVER", "Northern Glacier"),
            ("BH_ESCAPE_POD", "Escape Pod 1"),
            ("BH_OLD_SETTLEMENT", "Old Settlement"),
            ("BH_MURAL_3", "Mural (Panel 3)"),
            ("BH_MURAL_2", "Mural (Panel 2)"),
            ("BH_MURAL_1", "Mural (Panel 1)"),
            ("BH_HANGING_CITY", "The Hanging City"),
            ("BH_BLACK_HOLE_FORGE", "Black Hole Forge"),
            ("BH_WARP_ALIGNMENT_MAP", "Alignment Angle Diagram"),
            ("BH_OBSERVATORY", "Southern Observatory"),
            ("BH_TORNADO_SIMULATION", "Tornado Simulation"),
        ],
    ),
    (
        "Hollow's Lantern",
        &[
            ("VM_VOLCANO", "Volcanic Testing Site"),
        ],
    ),
    (
        "Giant's Deep",
        &[
            ("GD_OCEAN", "Ocean Depths"),
            ("GD_GABBRO_ISLAND", "Gabbro's Island"),
            ("GD_CONSTRUCTION_YARD", "Construction Yard"),
            ("GD_BRAMBLE_ISLAND", "Bramble Island"),
            ("GD_STATUE_ISLAND", "Statue Island"),
            ("GD_STATUE_WORKSHOP", "Statue Workshop"),
            ("GD_QUANTUM_TOWER", "Tower of Quantum Trials"),
        ],
    ),
    (
        "Orbital Probe Cannon",
        &[
            ("ORBITAL_PROBE_CANNON", "Orbital Probe Cannon"),
            ("OPC_EYE_COORDINATES|OPC_SUNKEN_MODULE", "Probe Tracking Module"),
            ("OPC_BROKEN_MODULE", "Launch Module"),
            ("OPC_INTACT_MODULE", "Control Module"),
        ],
    ),
    (
        "Dark Bramble",
        &[
            ("DB_FELDSPAR", "Feldspar's Camp"),
            ("DB_FROZEN_JELLYFISH", "Frozen Jellyfish"),
            ("DB_ESCAPE_POD", "Escape Pod 3"),
            ("DB_NOMAI_GRAVE", "Nomai Grave"),
            ("DB_VESSEL", "The Vessel"),
        ],
    ),
    (
        "White Hole",
        &[
            ("WHS", "White Hole Station"),
        ],
    ),
    (
        "The Interloper",
        &[
            ("COMET_SHUTTLE", "Frozen Nomai Shuttle"),
            ("COMET_INTERIOR", "Ruptured Core"),
        ],
    ),
    (
        "Quantum Moon",
        &[
            ("QUANTUM_MOON", "Quantum Moon"),
            ("QM_SHUTTLE", "Solanum's Shuttle"),
            ("QM_SHRINE", "Quantum Shrine"),
            ("QM_SIXTH_LOCATION", "Sixth Location"),
        ],
    ),
    (
        "The Stranger",
        &[
            ("IP_RING_WORLD", "The Stranger"),
            ("IP_ZONE_1", "River Lowlands"),
            ("IP_ZONE_1_STORY", "Burned Slide Reel (River Lowlands)"),
            ("IP_ZONE_1_SECRET", "Slide Burning Room (River Lowlands)"),
            ("IP_ZONE_2", "Cinder Isles"),
            ("IP_ZONE_2_STORY", "Burned Slide Reel (Cinder Isles)"),
            ("IP_ZONE_2_SECRET", "Slide Burning Room (Cinder Isles)"),
            ("IP_ZONE_2_LIGHTHOUSE", "Island Tower"),
            ("IP_ZONE_2_CODE", "Symbol Room"),
            ("IP_ZONE_3", "Hidden Gorge"),
            ("IP_ZONE_3_SECRET", "Slide Burning Room (Hidden Gorge)"),
            ("IP_ZONE_3_STORY", "Burned Slide Reel (Hidden Gorge)"),
            ("IP_ZONE_3_ENTRANCE", "Damaged Laboratory"),
            ("IP_ZONE_3_LAB", "Abandoned Temple"),
            ("IP_MAP_PROJECTION_1", "Map Projection 1"),
            ("IP_MAP_PROJECTION_2", "Map Projection 2"),
            ("IP_MAP_PROJECTION_3", "Map Projection 3"),
            ("IP_ZONE_4", "Reservoir"),
            ("IP_ZONE_4_STORY", "Burned Slide Reel (Reservoir)"),
            ("IP_PRISON", "Submerged Structure"),
            ("IP_DREAM_LAKE", "Subterranean Lake"),
            ("IP_SARCOPHAGUS", "Sealed Vault"),
            ("IP_DREAM_ZONE_1", "Shrouded Woodlands"),
            ("IP_DREAM_1_RULE|IP_DREAM_1_STORY|IP_DREAM_LIBRARY_1", "Forbidden Archive (Shrouded Woodlands)"),
            ("IP_DREAM_ZONE_2", "Starlit Cove"),
            ("IP_DREAM_2_RULE|IP_DREAM_2_STORY|IP_DREAM_LIBRARY_2", "Forbidden Archive (Starlit Cove)"),
            ("IP_DREAM_ZONE_3", "Endless Canyon"),
            ("IP_DREAM_3_RULE|IP_DREAM_3_STORY|IP_DREAM_LIBRARY_3", "Forbidden Archive (Endless Canyon)"),
        ],
    ),
];

/// The signals of the game, with the number of the frequency they are heard on. Signals of cut
/// content and the ones of the hide and seek game have no name here.
pub const SIGNALS: &[(&str, usize, &[(u32, &str)])] = &[
    ("Outer Wilds Ventures", 1, &[(10, "Esker"), (11, "Chert"), (12, "Riebeck"), (13, "Gabbro"), (14, "Feldspar"), (15, "Solanum"), (16, "The Prisoner")]),
    ("Quantum Fluctuations", 2, &[(20, "Quantum Shard (Ember Twin)"), (21, "Museum Shard"), (22, "Quantum Grove"), (23, "Quantum Shard (Brittle Hollow)"), (24, "Quantum Shard (Giant's Deep)"), (25, "Quantum Moon")]),
    ("Distress Beacon", 3, &[(31, "Escape Pod 1"), (30, "Escape Pod 2"), (32, "Escape Pod 3")]),
    ("Deep Space Radio", 6, &[(100, "Radio Tower"), (101, "Deep Space Satellite")]),
];
