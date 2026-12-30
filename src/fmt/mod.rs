//! Structured save formats. Each module turns bytes into an editable `TreeDoc`.

pub mod abe;
pub mod adventure_creator;
pub mod aeon_flux;
pub mod agents_of_mayhem;
pub mod ape_escape2;
pub mod arena;
pub mod alpha_prime;
pub mod arcanum;
pub mod arx;
pub mod alien_shooter;
pub mod amf3;
pub mod bedrock_db;
pub mod balatro_cards;
pub mod bfme;
pub mod bge;
pub mod bladerunner;
pub mod blood;
pub mod bolt;
pub mod brotato_names;
pub mod bureau;
pub(crate) mod bytes;
pub mod carnivores2;
pub mod command_conquer;
pub mod crash_nsane;
pub mod deadpool;
pub mod dos_games;
pub mod ducktales;
pub mod duke_forever;
pub mod dune2;
pub mod epic_mickey;
pub mod epic_mickey_rebrushed;
pub mod evil_within2;
pub mod fear;
pub mod friend_or_foe;
pub mod ghost_master;
pub mod gta2;
pub mod call_of_duty;
pub mod halo1;
pub mod iceman;
pub mod lost_crown;
pub mod kaze;
pub mod lost_planet3;
pub mod manhunt;
pub mod narita_boy;
pub mod ninja_gaiden;
pub mod panzers;
pub mod pro_skater2;
pub mod redemption;
pub mod renegade;
pub mod resident_evil_4;
pub mod thief;
pub mod thief2014;
pub mod ubertools;
pub mod flatout2;
pub mod godfather;
pub mod homecoming;
pub mod inscryption;
pub mod inscryption_names;
pub mod mafia1;
pub mod fall_gaia;
pub mod immortal_unchained;
pub mod krondor;
pub mod mechcommander2;
pub mod noita_names;
pub mod death_must_die_names;
pub mod deadcells_names;
pub mod hxbit;
pub mod nostalgaia;
pub mod albion;
pub mod daggerfall;
pub mod darklands;
pub mod evil_genius;
pub mod eye_of_the_beholder;
pub mod master_of_orion;
pub mod max_payne;
pub mod might_magic12;
pub mod might_magic9;
pub mod robin_hood;
pub mod nox;
pub mod rogue2_names;
pub mod holocure_names;
pub mod my_summer_car_names;
pub mod rogue_trader_names;
pub mod ultima123;
pub mod ultima4;
pub mod ultima8;
pub mod starcraft;
pub mod armored_core6;
pub mod arrowhead;
pub mod disney_infinity;
pub mod hard_reset;
pub mod mercenaries2;
pub mod neverend;
pub mod deep_sky;
pub mod ea_hockey;
pub mod ea_rosters;
pub mod earthlock;
pub mod silenthill4;
pub mod sin;
pub mod uncharted2;
pub mod angel_of_darkness;
pub mod half_life_ps2;
pub mod vampire_names;
pub mod spire_ids;
pub mod bethesda;
pub mod borderlands;
pub mod bl_serial;
pub mod bl3_cosmetics;
pub mod bl3_gear;
pub mod borderlands3;
pub mod bsii;
pub mod dat1;
pub mod sii;
pub mod trucks;
mod timespinner;
pub mod totalwar;
pub mod totalwar1;
pub mod warcraft2_dos;
pub mod wolf3d;
pub mod wizardry6;
pub mod worms_locks;
pub mod xgames;
pub mod ufoet;
pub mod swheist;
pub mod bussim16;
pub mod descent3;
pub mod duke3d;
pub mod shadow_warrior;
pub mod disciples_liberation;
pub mod mgsv;
pub mod bsonf;
pub mod civ5;
pub mod civ6;
pub mod containers;
pub mod d2s;
pub mod d2_items;
pub mod d2i;
pub mod grimdawn;
pub mod pssave;
pub mod dreamcast;
pub mod saturn;
pub mod keyed;
pub mod khazan;
pub mod dead_island_2;
pub mod pacific_drive;
pub mod ue5_tags;
pub mod ue_pieces;
pub mod the_alters;
pub mod encased;
pub mod snow_plowing;
pub mod saloon_simulator;
pub mod friendly_neighborhood;
pub mod frostpunk2;
pub mod lost_ruins;
pub mod city_of_gangsters;
pub mod naheulbeuk;
pub mod kirikiri;
pub mod ksp;
pub mod acnh;
pub mod acnl;
pub mod fe_engage;
pub mod adf;
pub mod adf_pop;
pub mod angler;
pub mod cotw_species;
pub mod forest;
pub mod forest_items;
pub mod mechanicus;
pub mod jsondoc;
pub mod plague;
pub mod planet_crafter;
pub mod plucky;
pub mod suikoden;
pub mod suikoden_items;
pub mod prison;
pub mod dq11;
pub mod dq11_items;
pub mod koei;
pub mod chronicon;
pub mod lastremnant;
pub mod argonauts;
pub mod dawn_of_war2;
pub mod omega_quintet;
pub mod omega_quintet_items;
pub mod zanzarah;
pub mod lastremnant_items;
pub mod dqb2;
pub mod dqb2_items;
pub mod gothic;
pub mod gothic_world;
pub mod miasmata;
pub mod agarest;
pub mod dungeon_rats;
pub mod gothic3;
pub mod text_spots;
pub mod xrg;
pub mod disciples3;
pub mod jagged_alliance_bia;
pub mod redguard;
pub mod hammerwatch;
pub mod jagged_alliance1;
pub mod saofb;
pub mod torchlight;
pub mod xenoverse1;
pub mod ys8;
pub mod ys8_items;
pub mod tld;
pub mod forager;
pub mod nfs_carbon;
pub mod absolum;
pub mod control_resonant;
pub mod tdu2;
pub mod tactics_ogre;
pub mod everwind;
pub mod nfsmw;
pub mod nfsmw_names;
pub mod crimson_desert;
pub mod digimon_ts;
pub mod fallout_tactics;
pub mod soviet_republic;
pub mod the_thing;
pub mod arkham_knight;
pub mod sr2;
pub mod tentons;
pub mod tropico5;
pub mod twom;
pub mod twp;
pub mod nfs_underground;
pub mod nfsu2;
pub mod es2;
pub mod re5;
pub mod anno;
pub mod fable;
pub mod slime;
pub mod slime2;
pub mod slime_items;
pub mod hzd;
pub mod hzd_items;
pub mod sleeping_dogs;
pub mod dxmd;
pub mod dishonored1;
pub mod dishonored2;
pub mod ghost_tsushima;
pub mod anvil;
pub mod gk;
pub mod civ7;
pub mod uepack;
pub mod stoneshard;
pub mod mcd;
pub mod nms;
pub mod charxor;
pub mod lenjson;
pub mod nonfinite;
pub mod bloodstained;
pub mod dmc1;
pub mod borderlands1;
pub mod evil_within;
pub mod expedition33;
pub mod expedition33_tables;
pub mod genzero;
pub mod genzero_names;
pub mod nier_replicant;
pub mod potion;
pub mod wolf;
pub mod tale_of_immortal;
pub mod wreckfest;
pub mod deadisland;
pub mod dontstarve;
pub mod geometrydash;
pub mod caesar3;
pub mod content_warning;
pub mod cronos;
pub mod crosscode;
pub mod rainworld;
pub mod madden;
pub mod madmax;
pub mod bugfables;
pub mod console_wrap;
pub mod cookieclicker;
pub mod avowed;
pub mod constance;
pub mod fez;
pub mod costume_quest;
pub mod force_unleashed;
pub mod cotl;
pub mod hotlinemiami;
pub mod looseson;
pub mod laxjson;
pub mod keyvalues;
pub mod packed;
pub mod xorguess;
pub mod shifted;
pub mod ddda;
pub mod ftl;
pub mod ftl_profile;
pub mod hld;
pub mod payday2;
pub mod wwz;
pub mod ffpr;
pub mod ffpr_magic;
pub mod ffpr_names;
pub mod fantasian;
pub mod fantasian_items;
pub mod kh3;
mod kh3_tables;
pub mod prey;
pub mod rf4s;
pub mod titanquest;
pub mod torchlight1;
pub mod torchlight2;
pub mod reverie;
mod reverie_items;
pub mod xanadu;
mod xanadu_items;
pub mod trails;
pub mod trails_items;
pub mod trials_of_mana;
pub mod triangle;
pub mod triangle_items;
pub mod dragonage;
pub mod dragonwilds;
pub mod mordor;
pub mod gff4;
pub mod greedfall;
pub mod in_sound_mind;
pub mod infinity;
pub mod darkest;
pub mod darkest_names;
mod dos2_names;
pub mod larian;
pub mod larian_add;
pub mod bg3_add;
pub mod lsf;
pub mod lsmf;
pub mod ori_wisps;
pub mod osiris;
pub mod bg3_flags;
pub mod lspk;
pub mod lzari;
pub mod crypto;
pub mod gears_tactics;
pub mod midnight_suns;
pub mod splitfiction;
pub mod es3;
pub mod lcf;
pub mod framed;
pub mod fromsoft;
pub mod sekiro_inv;
pub mod er_inv;
pub mod ds3_inv;

#[cfg(test)]
mod unreal_samples;

/// Names of every good a FromSoftware game's item lists know (for tests).
#[cfg(test)]
pub fn known_goods(game: &str) -> std::collections::HashSet<&'static str> {
    let t: &[(u32, &str)] = match game {
        "Elden Ring" => er_items::GOODS,
        "Dark Souls III" => ds3_items::GOODS,
        "Dark Souls II" => ds2_items::GOODS,
        "Dark Souls" => ds1_items::GOODS,
        _ => &[],
    };
    t.iter().map(|g| g.1).collect()
}
pub mod ds2_inv;
pub mod ds2_world;
mod ds1_data;
mod ds1_inv;
mod ds2_data;
mod ds2_items;
mod ds1_items;
pub mod ds1_more;
mod ds3_data;
mod ds3_flags;
mod ds3_items;
pub mod ds3_more;
pub mod souls_stats;
mod er_ashes;
mod er_equip;
mod er_flags;
mod er_limits;
pub mod slot_copy;
pub mod autostrong;
pub mod citrus;
pub mod lime;
pub mod mandarin;
pub mod regfile;
pub mod sol;
pub mod haxe;
pub mod deadcells;
pub mod memcard;
pub mod sumfind;
pub mod template;
pub mod katana;
pub mod ttgames;
pub mod ck3_traits;
pub mod pdx;
pub mod pdxbin;
pub mod pdx_player;
pub mod rise_of_industry;
pub mod rimworld;
pub(crate) mod oni;
pub mod onimusha2;
pub mod oni_map;
pub mod owlcat;
pub mod re_requiem;
pub(crate) mod ree;
pub mod mhrise_names;
pub mod mhwilds_names;
mod ree_names;
mod ree_names_more;
pub(crate) mod er_items;
mod sekiro_items;
pub mod gvas;
pub mod gvas_add;
pub mod gvas_items;
pub mod gvas_pal;
pub mod satisfactory;
pub mod gff;
pub mod kotor;
pub mod nwn;
pub mod half_life;
pub mod last_epoch;
pub mod octopath;
pub mod octopath_items;
pub mod octopath_skills;
pub mod gamemaker;
pub mod godot;
pub mod godot_pack;
pub mod godot_res;
pub mod godot_text;
pub mod goldensun;
pub mod c2ar;
pub mod ini;
pub mod antimatter;
pub mod nested;
pub mod lua;
pub mod moai;
pub mod hades_data;
pub mod hades_unlock_ids;
pub mod hades_unlocks;
pub mod luabins;
pub mod essentials;
pub mod essentials_classic;
pub mod pif;
pub mod marshal;
mod marshal_graph;
pub mod forms;
pub mod msgpack;
pub mod powerwash;
pub mod simcity4;
pub mod starpoint;
pub mod stream_parts;
pub mod nightreign;
pub mod ninesols;
pub mod gunfire;
pub mod odin;
pub mod mhw;
pub mod sdtd;
pub mod pbz;
pub mod vangers;
pub mod veilguard;
pub mod tunic;
pub mod tunic_names;
pub mod outer_wilds_names;
pub mod kingdom_rush_names;
pub mod xenonauts;
pub mod xenonauts2;
pub mod counted_texts;
pub mod switch_small;
pub mod world_of_ff;
pub mod yoshis_island;
pub mod fast_racing_neo;
pub mod garfield_furious;
pub mod bloodwest;
pub mod endling;
pub mod prodeus;
pub mod khcom;
pub mod fe7;
pub mod civ1;
pub mod gold_box;
pub mod mm3_amiga;
pub mod pirates_amiga;
pub mod mmbn;
pub mod mega_man_zero_zx;
pub mod soul_reaver_ps1;
pub mod tactics_ogre_ps1;
pub mod gt3;
pub mod pokemon_conquest;
pub mod fe9;
pub mod advancewars;
pub mod cartsave;
pub mod castlevania;
pub mod charlie_murder;
pub mod classic_pc;
pub mod console_saves;
pub mod disc_games;
pub mod console_layouts;
pub mod gdat;
pub mod crystar;
pub mod diablo3;
pub mod dune1;
pub mod fate;
pub mod iwd2;
pub mod roa;
pub mod sword_fairy;
pub mod serpents_gaze;
pub mod shenmue;
pub mod journey;
pub mod wonderland;
pub mod strider;
pub mod turok;
pub mod ue3_json;
pub mod classics;
pub mod consoles;
mod consoles_b;
mod consoles_c;
mod consoles_d;
pub mod overcooked2;
pub mod dot_heroes;
pub mod mystery_dungeon;
pub mod theatrhythm;
pub mod shiningforce;
pub mod ttyd;
pub mod smrpg;
mod console_b_samples;
pub mod warband;
mod warband_fire_names;
mod warband_names;
pub mod ac8;
pub mod morrowind;
pub mod oblivion;
pub mod oblivion_remastered;
pub mod diablo;
pub mod heroes2;
mod heroes2_original;
pub mod heroes3;
pub mod pharaoh;
pub mod zelda_nes;
pub mod zeus;
pub mod spore;
pub mod stronghold;
pub mod emperor;
pub mod civ2;
pub mod civ3;
pub mod moo2;
pub mod openxcom;
pub mod sv6;
pub mod sv6_names;
pub mod xcomdat;
pub mod bsinfinite;
pub mod ue3pkg;
pub mod cbor;
pub mod nbt;
pub mod crime_boss;
pub mod cash_cleaner;
pub mod chasm;
pub mod contractville;
pub mod elex;
pub mod mindustry;
pub mod remember_me;
pub mod coral_island;
pub mod wuchang;
pub mod kept_crc;
pub mod lis_bts;
pub mod lz4net;
pub mod majesty2;
pub mod nrbf;
pub mod fields;
pub mod masseffect;
pub mod me1;
pub mod me1le;
pub mod fallout12;
pub mod fos;
pub mod deltarune_items;
pub mod deusex;
pub mod deusex_ps2;
pub mod xcom2;
pub mod sn2;
pub mod ff16;
pub mod atomic_heart;
pub mod deathloop;
pub mod deaths_door;
pub mod monster_sanctuary;
pub mod gta5;
mod gta5_names;
pub mod jade;
mod jade_names;
pub mod rdr;
mod rdr2_names;
mod rdr2_compendium;
mod rdr2_labels;
pub mod xcom_eu;
pub mod ff7;
pub mod ff7_tables;
pub mod ff7r;
mod ff7r_items;
pub mod ff9;
pub mod ff9_memoria;
pub mod ff9_tables;
pub mod sgd;
pub mod dl1;
pub mod witcher3;
pub mod cyberpunk;
pub mod redpkg;
mod cyberpunk_names;
pub mod kenshi;
pub mod p3r;
mod p3r_forms;
mod p3r_tables;
pub mod p4g;
pub mod p4ps2;
mod p4g_forms;
mod p4g_tables;
mod p5s;
mod p5s_tables;
pub mod ao;
mod ao_items;
pub mod p3p;
pub mod p3ps2;
mod p3p_tables;
pub mod ffx2;
pub mod ffx2_tables;
pub mod dead_rising;
pub mod ff12;
mod ff12_tables;
pub mod ff13;
mod ff13_gear;
pub mod ff13_tables;
pub mod ffr;
mod persona;
pub mod p5r;
pub mod p5r_console;
mod p5r_forms;
mod p5r_items;
mod p5r_tables;
pub mod astlibra;
pub mod jwe;
pub mod sv4;
pub mod cave_story;
pub mod ori;
pub mod lego_tss;
pub mod lego_classic;
pub mod lego_tcs;
pub mod lego_tcs_names;
pub mod retro;
pub mod ps1;
pub mod sotn;
pub mod ff8;
pub mod ff8pc;
pub mod fft;
pub mod re1;
pub mod dmc3;
pub mod re23;
pub mod xenogears;
pub mod legend_of_mana_ps1;
pub mod gt2;
pub mod digimon_world3;
pub mod digimon_world;
pub mod harvest_moon_btn;
pub mod dragon_warrior7;
pub mod ff_origins;
pub mod square_ps1;
pub mod ff5gba;
pub mod knight_of_lodis;
pub mod onimusha_3;
pub mod summon_night;
pub mod ff5ps1;
pub mod mega_man_legends2;
pub mod persona2_ep;
pub mod lunar2;
pub mod saga_frontier2;
pub mod saga_frontier;
pub mod parasite_eve;
pub mod wild_arms;
pub mod vagrant_story;
pub mod lunar_sss;
pub mod bof3;
pub mod okami;
pub mod brc;
pub mod grinch2;
pub mod grindea;
pub mod grindstone;
mod arcania;
mod caveblazers;
mod crashday;
mod diner_dash;
mod kknd;
mod railroad_tycoon2;
mod treasure_planet;
pub mod legend_of_legaia;
pub mod legend_of_dragoon;
pub mod gow_ps2;
pub mod dark_cloud;
pub mod rogue_galaxy;
pub mod suikoden4;
pub mod mgs1;
pub mod metal_gear_ps2;
pub mod re4;
pub mod thps;
pub mod silent_hill_f;
pub mod signalis;
pub mod tabs;
pub mod silent_hill2;
pub mod silent_hill3;
pub mod silenthill;
pub mod tekken;
pub mod dmcps2;
pub mod kagero;
pub mod dothack;
pub mod hackgu;
pub mod layouts;
pub mod dq8;
pub mod bouncer;
pub mod doa2;
pub mod dbz;
pub mod smt3;
pub mod grandia1;
pub mod pwaat;
pub mod chronocross;
pub mod grandia2;
pub mod ctr;
pub mod rayman;
pub mod gt1;

pub mod kh1;
pub mod khpng;
pub mod crash;
pub mod kh2;
pub mod khbbs;
pub mod khbbs_commands;
pub mod sm64;
pub mod botw;
pub mod totk;
pub mod totk_armour;
pub mod totk_names;
pub mod lttp_gba;
pub mod lz10;
pub mod lz10_saves;
pub mod legacy_of_ys;
pub mod luminous_arc;
pub mod minishcap;
pub mod mldt;
pub mod nintendo;
pub mod nintendo_saves;
pub mod xc1;
pub mod xc1_tables;
pub mod xc2;
pub mod xc2_tables;
pub mod xc3;
pub mod xc3_tables;
pub mod mk64;
pub mod star_fox_64;
pub mod guardian_of_light;
pub mod fzerox;
pub mod mpk;
pub mod goemon;
pub mod gex64;
pub mod gcsave;
pub mod sunshine;
pub mod luigi;
pub mod galaxy;
pub mod melee;
pub mod twilight;
pub mod windwaker;
pub mod goldeneye;
pub mod banjokazooie;
pub mod banjotooie;
pub mod donkeykong64;
pub mod majora;
pub mod papermario;
pub mod zelda64;
pub mod smash64;
pub mod smo;
pub mod mdread;
pub mod kirby;
pub mod mhgu;
pub mod mhgu_materials;
pub mod mk8d;
pub mod dkctf;
pub mod smbw;
pub mod n64data;
pub mod rare;
pub mod supermetroid;
pub mod ff6snes;
pub mod chronotrigger;
pub mod secretofmana;
pub mod ff3_3d;
pub mod ff3_3d_items;
pub mod ff4ay;
pub mod som2018;
pub mod sopffo;
pub mod sopffo_items;
pub mod ff4ay_items;
pub mod mysticquest;
pub mod oracle;
pub mod zelda_lttp;
pub mod alphaprotocol;
pub mod isaac;
pub mod isaac_names;
pub mod wukong;
pub mod zero_company;
pub mod uprops;
pub mod samson;
pub mod samus_returns;
pub mod dungeon_master;
pub mod ffcc;
pub mod ffta;
pub mod ffta2;
pub mod mkds;
pub mod rama;
pub mod the_ascent;
pub mod mafia_toc;
pub mod olden_era;
pub mod nine_kings;
pub mod ysf;
pub mod ys_nacci;
pub mod goat3;
pub mod digimon_cs;
pub mod re_remaster;
pub mod gust;
pub mod ryza;
pub mod disgaea;
pub mod disgaea6;
pub mod ykcmp;
pub mod xenoverse2;
pub mod megadimension;
pub mod spellforce;
pub mod shining;
pub mod samurai4;
pub mod dungeonlords;
pub mod bof4;
pub mod neptunia;
pub mod tropico4;
pub mod two_point;
pub mod named_records;
pub mod wrath;
pub mod cry_binary;
pub mod saints_row_2022;
pub mod kena;
pub mod lotf;
pub mod naughty_dog;
pub mod returnal;
pub mod aliens_dark_descent;
pub mod biomutant;
pub mod ue_tags;
pub mod spans;
pub mod hotline2;
pub mod brutal_legend;
pub mod bards_tale;
pub mod overlord;
pub mod freedom_force;
pub mod transistor;
pub mod double_dragon_neon;
pub mod cloudpunk;
pub mod tc_savepoint;
pub mod chernobylite;
pub mod depth_hunter2;
pub mod gravity_rush;
pub mod gravity_rush2;
pub mod overcooked_switch;
pub mod pokemon_quest;
pub mod pokemon_stadium;
pub mod rayman2_gbc;
pub mod rayman_legends;
pub mod metroid_prime;
pub mod underground;
pub mod ea_tables;
pub mod super_luckys_tale;
pub mod named_values;
pub mod nine_years_of_shadows;
pub mod zombotron;
pub mod styx;
pub mod headlander;
pub mod storm;
pub mod swashbucklers;
pub mod altar;
pub mod anno1602;
pub mod anno_old;
pub mod apf;
pub mod bash_arena;
pub mod warrior_kings;
pub mod bitser;
pub mod afterimage;
pub mod you_are_empty;
pub mod act_of_war;
pub mod annihilated_empires;
pub mod aoe1;
pub mod aoe2;
pub mod aom;
pub mod cossacks;
pub mod cossacks_profile;
pub mod grom;
pub mod ground_control;
pub mod ground_zeroes;
pub mod red_alert3;
pub mod starcraft_profile;
pub mod syndicate;
pub mod viking;
pub mod world_in_conflict;
pub mod red_faction;
pub mod mdk;
pub mod pariah;
mod army_of_two;
mod army_of_two_40th;
mod primal;
mod robot_alchemic_drive;
mod small_window;
mod dragon_quest6;
pub mod pc;
pub mod moh_airborne;
pub mod sof;
pub mod daikatana;
pub mod delta_force;
pub mod igi;
pub mod xiii;
pub mod harvester;
pub mod frostbite;
pub mod gun_metal;
pub mod fear3;
pub mod wolfenstein_2009;
pub mod wolfenstein_order;
pub mod requiem;
pub mod buried_in_time;
pub mod journey_earth;
pub mod kyrandia;
pub mod kyrandia_items;
pub mod lost_eden;
pub mod lure;
pub mod maize;
pub mod myst;
pub mod myst3;
pub mod myst4;
pub mod nancy_drew;
pub mod nancy_drew_sections;
pub mod pes6;
pub mod smt4;
pub mod yokai_watch;
pub mod paris_1313;
pub mod phantasmagoria;
pub mod phantasmagoria2;
pub mod sierra_agi;
mod city_interactive;
mod dcl;
mod lithtech;
mod sierra_sci1;
mod telltale;
pub mod sierra_sci0;
pub mod yuppie;
pub mod re6;
pub mod mirror_of_fate;
pub mod tropico3;
pub mod warcraft2;
pub mod republique;
pub mod dragon_commander;
pub mod locomotion;
pub mod lords_of_shadow2;
pub mod ballance;
pub mod demons_souls_ps5;
pub mod bookworm;
pub mod empire_at_war;
pub mod marathon;
pub mod neighbours;
pub mod podracer;
pub mod sacred1;
pub mod shadows_damned;
mod small_dos;
pub mod small_pc;
pub mod sonic_fan;
pub mod sots_pit;
pub mod grimrock2;
pub mod bloons;
pub mod wo4;
pub mod ninokuni;
pub mod ninokuni2;
pub mod ninokuni2_names;
pub mod bayonetta;
pub mod bloodborne;
pub mod edf5;
pub mod nioh;
pub mod tropico6;
pub mod pathologic2;
pub mod riftbreaker;
pub mod callisto;
pub mod blasphemous2;
pub mod titanfall2;
pub mod desperados3;
#[cfg(not(target_arch = "wasm32"))]
pub mod soulmask;
pub mod nioh2;
mod nioh2_effects;
mod nioh2_items;
pub mod nioh3;
mod nioh3_items;
pub mod legendofmana;
pub mod mafia3;
pub mod farcry4;
pub mod lzo1x;
pub mod stalker;
pub mod civ4;
pub mod factorio;
mod falcom_bag;
pub mod falcom_cs;
mod falcom_cs_items;
pub mod sw4ii;
pub mod aot;
pub mod atelier_arland;
pub mod battle_chasers;
pub mod ninety_nine_vidas;
pub mod thirty_in_one;
pub mod aot3;
mod aot3_tables;
pub mod dw7xl;
pub mod wo3u;
pub mod sw5;
pub mod sow;
pub mod starfield;
pub mod stars;
pub mod wo1;
pub mod sw2;
pub mod dw4h;
pub mod falcom;
pub mod sky;
mod sky_items;
pub mod mm7;
pub mod kbii;
pub mod muse_dash;
pub mod mw5;
pub mod psychonauts2;
pub mod divine_divinity;
pub mod divinity2;
pub mod tomb_raider_reboot;
pub mod dungeon_siege;
pub mod dungeon_siege2;
pub mod gunfire_games;
pub mod implode;
pub mod phoenix_point;
pub mod pyre;
pub mod state_of_decay2;
pub mod darksiders2;
pub mod darksiders;
pub mod bastion;
pub mod simpsons;
pub mod wizardry8;
pub mod pirates;
pub mod penumbra;
pub mod hat_in_time;
pub mod fable3;
pub mod outer_worlds;
pub mod ruined_king;
pub mod sandrock;
pub mod sudeki;
pub mod arkham_asylum;
pub mod aquaria;
pub mod far_cry2;
pub mod galaxy_on_fire2;
pub mod doom;
pub mod hexen;
pub mod idtech4;
pub mod ittle_dew2;
pub mod jagged_alliance2;
pub mod classic_unreal;
pub mod crysis;
pub mod unreal_package;
pub mod serious_sam;
pub mod amid_evil;
pub mod sacred2;
pub mod space_siege;
pub mod lba2;
pub mod painkiller;
pub mod we_happy_few;
pub mod weird_west;
pub mod lionheart;
pub mod dark_sector;
pub mod forgive_me_father;
pub mod dark_envoy;
pub mod dark_forces2;
pub mod carmageddon;
pub mod x_blades;
pub mod enslaved;
pub mod men_of_valor;
pub mod omikron;
pub mod binary_domain;
pub mod heretic2;
pub mod kingpin;
pub mod sonic_adventure_dx;
pub mod worms_revolution;
pub mod worms_xom;
pub mod bombshell;
pub mod bonelab;
pub mod tomb_raider_classic;
pub mod diesel;
pub mod sinking_city;
pub mod robocop;
pub mod wartales;
pub mod terminator_resistance;
pub mod neversoft;
pub mod gunslinger;
pub mod colonization;
pub mod ev_nova;
pub mod imperialism2;
pub mod master_of_magic;
pub mod simcity2000;
pub mod tie_fighter;
pub mod xeen;
pub mod theme_hospital;
pub mod true_crime;
pub mod qfg1;
pub mod quake;
pub mod quake2;
pub mod quake_pak;
pub mod stickmin;
pub mod raven;
pub mod rtcw;
pub mod sof2;
pub mod sci_save;
pub mod carried;
pub mod wintermute;
pub mod kheops;
pub mod poirot_cases;
pub mod toltecs;
pub mod egypt2;
pub mod clue_chronicles;
pub mod revistronic;
pub mod inherit_earth;
pub mod scummvm_adventures;
pub mod dracula_origin;
pub mod scrapland;
#[cfg(not(target_arch = "wasm32"))]
pub mod scrap_mechanic;
pub mod shadowgrounds;
pub mod trine;
pub mod spaceforce;
mod sums;
mod ciphers;
mod tables;
mod text_values;
pub mod amnesia;
pub mod anachronox;
pub mod psychonauts;
pub mod silverfall;
pub mod risen;
pub mod risen2;
pub mod spelunky;
pub mod spelunky2;
pub mod system_shock;
pub mod system_shock_2023;
pub mod tank;
pub mod tomb_raider;
pub mod solasta;
pub mod witcher1;
pub mod freelancer;
pub mod deadspace1;
pub mod southpark;
pub mod amalur;
pub mod shadowrun;
pub mod numenera;
pub mod vampyr;
pub mod obsidian;
pub mod pillars;
pub mod pillars2;
pub mod roadhog;
pub mod saltsanc;
pub mod wasteland2;
pub mod sonic_mania;
pub mod metro;
pub mod bioshock;
pub mod bioshock_player;
pub mod dino_crisis2;
pub mod rgmh;
pub mod grimrock;
pub mod ottd;
pub mod underrail;
pub mod rl1;
pub mod lotd;
pub mod cairn;
pub mod rgg;
pub mod yakuza0;
pub mod yakuza0_items;
pub mod kiwami;
pub mod yakuza7_items;
pub mod yakuza_old;
pub mod ishin;
pub mod ffxv;
pub mod forspoken;
pub mod nier;
pub mod dbpf;
pub mod pvz;
pub mod gta3;
pub mod gtastories;
pub mod gtade;
pub mod gtasa;
pub mod gta4;
pub mod arkhamcity;
pub mod arkham_origins;
pub mod detroit;
pub mod melvor2;
pub mod deadspace2;
pub mod bloodlines;
pub mod witcher2;
pub mod doometernal;
pub mod kcd;
pub mod justcause2;
pub mod tov;
pub mod tov_items;
pub mod jedi;
pub mod sr3;
pub mod code_vein;
pub mod cthulhu_2018;
pub mod danganronpa;
pub mod serious_sam2;
pub mod sandustry;
pub mod sr4;
pub mod wd2;
pub mod tos;
pub mod sims1;
pub mod sims2;
pub mod sims4;
pub mod sims3;
pub mod ds2;
pub mod ds1;
pub mod dai;
pub mod mea;
pub mod gow;
pub mod plistf;
pub mod pokemon12;
pub mod pkm;
pub mod pkm_3ds;
pub mod pkm_lgpe;
pub mod pkm_bdsp;
pub mod pkm_dex;
pub mod pkm_nds;
pub mod pkm_rules;
pub mod pkm_switch;
pub mod pokemon3;
pub mod pokemon_gc;
pub mod pokemon_ranger;
#[cfg(not(target_arch = "wasm32"))]
pub mod sqlite;
#[cfg(not(target_arch = "wasm32"))]
pub mod gdt;
pub mod starbound;
pub mod subnautica;
pub mod superstar_saga;
pub mod enshrouded;
pub mod ark;
pub mod astroneer;
pub mod dyson_sphere;
pub mod terraria;
pub mod terraria_world;
pub mod tomlf;
pub mod undertale;
pub mod vampire;
pub mod vampire_crawlers;
pub mod rogue_prince;
pub mod infraspace;
pub mod penguin_heist;
pub mod supertux;
pub mod dungeon_keeper;
pub mod dungeons2;
pub mod valheim;
mod war_for_the_overworld;
pub mod wasteland3;
pub mod wasteland3_add;
pub mod xml;
pub(crate) mod zlib;
#[cfg(not(target_arch = "wasm32"))]
pub mod zomboid;
#[cfg(not(target_arch = "wasm32"))]
pub mod vintagestory;
pub mod necesse;
pub mod necesse_items;
pub mod bloodmoney;
pub mod kcd1;
pub mod kcd2;
mod kcd2_items;
#[cfg(not(target_arch = "wasm32"))]
pub mod f1manager;
pub mod yaml;
pub mod bl4;
pub mod bl4_serial;
pub mod x4;
pub mod xmen_legends;
pub mod heroes7;
pub mod xuan_yuan4;
pub mod hells_highway;
pub mod wind_fantasy2;
pub mod wind_fantasy3;
pub mod lzss;
pub mod clutch;
pub mod battlestations_pacific;
pub mod army_of_ruin;
pub mod mmx_dive;
pub mod mouse_pi;
pub mod sword_coast;
pub mod nba2k;
pub mod three_kingdoms12;
pub mod jin_yong;
pub mod pal3;
pub mod dungeon_defenders;
pub mod ys_celceta;
pub mod ys_seven;
pub mod collapse;
pub mod devastation;
pub mod el_matador;
pub mod dw6;
pub mod orochiz;
pub mod dmc2_hd;
pub mod taikou5;
pub mod three_kingdoms3;
pub mod pal4;
pub mod pal5q;
pub mod animal_crossing;
pub mod aki_wrestling;
pub mod no_mercy;
pub mod superstars_tennis;
pub mod blast_corps;
pub mod aidyn;
pub mod dq11_3ds;
pub mod final_remix;
pub mod tomodachi;
pub mod miitopia;
pub mod ogre_battle64;
pub mod perfect_dark;
pub mod snowboarding_1080;
pub mod pikmin;
pub mod xuan_yuan;
pub mod blade_sword;
pub mod guitar_hero;
pub mod gujian;
pub mod battle_brothers;
pub mod krater;
pub mod fantasy_sango5;
pub mod mario_sports;
pub mod txr_names;

use crate::tree::TreeDoc;

/// Car Dealer Simulator keeps each part of the game as one text in a row of its database.
#[cfg(not(target_arch = "wasm32"))]
fn car_dealer_texts(t: TreeDoc) -> TreeDoc {
    let rows = t.view.get("table_additional_systems").and_then(serde_json::Value::as_array);
    let named = rows.into_iter().flatten().enumerate().filter_map(|(i, r)| Some((format!("/table_additional_systems/{i}/json_content"), Some(r.get("system_id")?.as_str()?.to_string()))));
    let named: Vec<_> = named.collect();
    t.open_texts(named)
}

/// How many of an item Troubleshooter lets a company hold isn't known, so the counts are only shown.
#[cfg(not(target_arch = "wasm32"))]
fn troubleshooter_items(mut t: TreeDoc) -> TreeDoc {
    if t.view.pointer("/company/0/Vill").is_some() && t.view.pointer("/masteryMaster/0/masterName").is_some() {
        t.editable.retain(|at, _| !(at.starts_with("/item/") && at.ends_with("/itemCount")));
    }
    t
}

/// Tells whether a file is of one format, and reads it.
type Format = (fn(&[u8]) -> bool, fn(&[u8]) -> Result<TreeDoc, String>);

/// Shown with a save that carries a check only the account's own copy of the game can write.
pub const LOCKED_TO_ACCOUNT: &str = crate::i18n::tx("This save was made with Games for Windows - Live and is locked to an account, so it can only be viewed.");

/// Point-and-click and text adventures.
const ADVENTURES: &[Format] = &[
    (sci_save::looks, sci_save::parse),
    (wintermute::looks, wintermute::parse),
    (kheops::looks, kheops::parse),
    (poirot_cases::looks, poirot_cases::parse),
    (toltecs::looks, toltecs::parse),
    (egypt2::looks, egypt2::parse),
    (clue_chronicles::looks, clue_chronicles::parse),
    (revistronic::looks, revistronic::parse),
    (inherit_earth::looks, inherit_earth::parse),
    (dracula_origin::looks, dracula_origin::parse),
    (scummvm_adventures::looks, scummvm_adventures::parse),
    (buried_in_time::looks, buried_in_time::parse),
    (journey_earth::looks, journey_earth::parse),
    (kyrandia::looks, kyrandia::parse),
    (lost_eden::looks, lost_eden::parse),
    (lure::looks, lure::parse),
    (maize::looks, maize::parse),
    (myst::looks, myst::parse),
    (myst3::looks, myst3::parse),
    (myst4::looks, myst4::parse),
    (nancy_drew::looks, nancy_drew::parse),
    (nancy_drew_sections::looks, nancy_drew_sections::parse),
    (dungeon_keeper::looks, dungeon_keeper::parse),
    (pes6::looks, pes6::parse),
    (smt4::looks, smt4::parse),
    (yokai_watch::looks, yokai_watch::parse),
    (paris_1313::looks, paris_1313::parse),
    (phantasmagoria::looks, phantasmagoria::parse),
    (phantasmagoria2::looks, phantasmagoria2::parse),
    (sierra_agi::looks, sierra_agi::parse),
    (sierra_sci0::looks, sierra_sci0::parse),
    (city_interactive::looks, city_interactive::parse),
    (lithtech::looks, lithtech::parse),
    (sierra_sci1::looks, sierra_sci1::parse),
    (telltale::looks, telltale::parse),
    (iceman::looks, iceman::parse),
    (qfg1::looks, qfg1::parse),
];

/// PC games whose saves are plain numbers at places of their own.
const PLAIN_PC: &[Format] = &[
    (army_of_two::looks, army_of_two::parse),
    (army_of_two_40th::looks, army_of_two_40th::parse),
    (primal::looks, primal::parse),
    (robot_alchemic_drive::looks, robot_alchemic_drive::parse),
    (dragon_quest6::looks, dragon_quest6::parse),
    (ys_celceta::looks, ys_celceta::parse),
    (ys_seven::looks, ys_seven::parse),
    (collapse::looks, collapse::parse),
    (devastation::looks, devastation::parse),
    (el_matador::looks, el_matador::parse),
    (dw6::looks, dw6::parse),
    (orochiz::looks, orochiz::parse),
    (dmc2_hd::looks, dmc2_hd::parse),
    (taikou5::looks, taikou5::parse),
    (three_kingdoms3::looks, three_kingdoms3::parse),
    (pal4::looks, pal4::parse),
    (pal5q::looks, pal5q::parse),
    (xuan_yuan::looks, xuan_yuan::parse),
    (blade_sword::looks, blade_sword::parse),
    (gujian::looks, gujian::parse),
    (battle_brothers::looks, battle_brothers::parse),
    (krater::looks, krater::parse),
    (fantasy_sango5::looks, fantasy_sango5::parse),
    (xuan_yuan4::looks, xuan_yuan4::parse),
    (hells_highway::looks, hells_highway::parse),
    (wind_fantasy2::looks, wind_fantasy2::parse),
    (wind_fantasy3::looks, wind_fantasy3::parse),
    (nba2k::looks, nba2k::parse),
    (three_kingdoms12::looks, three_kingdoms12::parse),
    (jin_yong::looks, jin_yong::parse),
    (pal3::looks, pal3::parse),
    (dungeon_defenders::looks, dungeon_defenders::parse),
    (heroes7::looks, heroes7::parse),
    (grinch2::looks, grinch2::parse),
    (grinch2::christmas_adventures::looks, grinch2::christmas_adventures::parse),
    (grom::looks, grom::parse),
    (vangers::looks, vangers::parse),
];

/// Strategy games, space sims and role-playing games of the nineties and after.
const CLASSICS: [Format; 42] = [
    (albion::looks, albion::parse),
    (anno1602::looks, anno1602::parse),
    (arena::looks, arena::parse),
    (civ2::looks, civ2::parse),
    (civ3::looks, civ3::parse),
    (colonization::looks, colonization::parse),
    (daggerfall::looks, daggerfall::parse),
    (darklands::looks, darklands::parse),
    (diablo::looks, diablo::parse),
    (emperor::looks, emperor::parse),
    (ev_nova::looks, ev_nova::parse),
    (evil_genius::looks, evil_genius::parse),
    (eye_of_the_beholder::looks, eye_of_the_beholder::parse),
    (heroes2::looks, heroes2::parse),
    (heroes2_original::looks, heroes2_original::parse),
    (arcania::looks, arcania::parse),
    (crashday::looks, crashday::parse),
    (diner_dash::looks, diner_dash::parse),
    (kknd::looks, kknd::parse),
    (railroad_tycoon2::looks, railroad_tycoon2::parse),
    (treasure_planet::looks, treasure_planet::parse),
    (war_for_the_overworld::looks, war_for_the_overworld::parse),
    (imperialism2::looks, imperialism2::parse),
    (master_of_magic::looks, master_of_magic::parse),
    (master_of_orion::looks, master_of_orion::parse),
    (max_payne::looks, max_payne::parse),
    (might_magic12::looks, might_magic12::parse),
    (might_magic9::looks, might_magic9::parse),
    (nox::looks, nox::parse),
    (pharaoh::looks, pharaoh::parse),
    (robin_hood::looks, robin_hood::parse),
    (simcity2000::looks, simcity2000::parse),
    (spore::looks, spore::parse),
    (stronghold::looks, stronghold::parse),
    (tie_fighter::looks, tie_fighter::parse),
    (ultima123::looks, ultima123::parse),
    (ultima4::looks, ultima4::parse),
    (ultima8::looks, ultima8::parse),
    (wolf3d::looks, wolf3d::parse),
    (worms_revolution::looks, worms_revolution::parse),
    (xeen::looks, xeen::parse),
    (zeus::looks, zeus::parse),
];

/// Binary formats with a recognisable signature (checked before text detection).
pub fn parse_binary(d: &[u8]) -> Option<TreeDoc> {
    // A blank file (all zeros, or an erased cartridge) isn't any game's save yet.
    if d.iter().all(|b| *b == d[0]) {
        return None;
    }
    if dat1::looks(d) {
        if let Ok(t) = dat1::parse(d) {
            return Some(t);
        }
    }
    if bsii::looks(d) {
        if let Ok(t) = bsii::parse(d) {
            return Some(t);
        }
    }
    if warband::looks(d) {
        if let Ok(t) = warband::parse(d) {
            return Some(t);
        }
    }
    if xenonauts::looks(d) {
        if let Ok(t) = xenonauts::parse(d) {
            return Some(t);
        }
    }
    if madden::looks(d) {
        if let Ok(t) = madden::parse(d) {
            return Some(t);
        }
    }
    if rainworld::looks(d) {
        if let Ok(t) = rainworld::parse(d) {
            return Some(t);
        }
    }
    if gunfire::looks(d) {
        if let Ok(t) = gunfire::parse(d) {
            return Some(t);
        }
    }
    if muse_dash::looks(d) {
        if let Ok(t) = muse_dash::parse(d) {
            return Some(t);
        }
    }
    if xenonauts2::looks(d) {
        if let Ok(t) = xenonauts2::parse(d) {
            return Some(t);
        }
    }
    if odin::looks(d) {
        if let Ok(t) = odin::parse(d) {
            return Some(t);
        }
    }
    if mhw::looks(d) {
        if let Ok(t) = mhw::parse(d) {
            return Some(t);
        }
    }
    if veilguard::looks(d) {
        if let Ok(t) = veilguard::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = armored_core6::parse(d).or_else(|| mordor::parse(d)).or_else(|| silent_hill2::parse(d)) {
        return Some(t);
    }
    if nightreign::looks(d) {
        if let Ok(t) = nightreign::parse(d) {
            return Some(t);
        }
    }
    if witcher2::looks(d) {
        if let Ok(t) = witcher2::parse(d) {
            return Some(t);
        }
    }
    if bloodlines::looks(d) {
        if let Ok(t) = bloodlines::parse(d) {
            return Some(t);
        }
    }
    if bugfables::looks(d) {
        if let Ok(t) = bugfables::parse(d) {
            return Some(t);
        }
    }
    if lotd::looks(d) {
        if let Ok(t) = lotd::parse(d) {
            return Some(t);
        }
    }
    if justcause2::looks(d) {
        if let Ok(t) = justcause2::parse(d) {
            return Some(t);
        }
    }
    if deadspace2::looks(d) {
        if let Ok(t) = deadspace2::parse(d) {
            return Some(t);
        }
    }
    if khbbs::looks(d) {
        if let Ok(t) = khbbs::parse(d) {
            return Some(t);
        }
    }
    if kh2::looks(d) {
        if let Ok(t) = kh2::parse(d) {
            return Some(t);
        }
    }
    if kh1::looks(d) {
        if let Ok(t) = kh1::parse(d) {
            return Some(t);
        }
    }
    if gt1::looks(d) {
        if let Ok(t) = gt1::parse(d) {
            return Some(t);
        }
    }
    if rayman::looks(d) {
        if let Ok(t) = rayman::parse(d) {
            return Some(t);
        }
    }
    if ctr::looks(d) {
        if let Ok(t) = ctr::parse(d) {
            return Some(t);
        }
    }
    if grandia2::looks(d) {
        if let Ok(t) = grandia2::parse(d) {
            return Some(t);
        }
    }
    if chronocross::looks(d) {
        if let Ok(t) = chronocross::parse(d) {
            return Some(t);
        }
    }
    if bouncer::looks(d) {
        if let Ok(t) = bouncer::parse(d) {
            return Some(t);
        }
    }
    if doa2::looks(d) {
        if let Ok(t) = doa2::parse(d) {
            return Some(t);
        }
    }
    if dbz::looks(d) {
        if let Ok(t) = dbz::parse(d) {
            return Some(t);
        }
    }
    if smt3::looks(d) {
        if let Ok(t) = smt3::parse(d) {
            return Some(t);
        }
    }
    if pwaat::looks(d) {
        if let Ok(t) = pwaat::parse(d) {
            return Some(t);
        }
    }
    if grandia1::looks(d) {
        if let Ok(t) = grandia1::parse(d) {
            return Some(t);
        }
    }
    if dq8::looks(d) {
        if let Ok(t) = dq8::parse(d) {
            return Some(t);
        }
    }
    if let Some(l) = layouts::LAYOUTS.iter().chain(classic_pc::LAYOUTS).chain(dos_games::LAYOUTS).chain(disc_games::LAYOUTS).chain(small_dos::LAYOUTS).chain(console_layouts::LAYOUTS).chain(console_saves::LAYOUTS).chain(nintendo_saves::LAYOUTS).chain(gdat::LAYOUTS).chain(lz10_saves::LAYOUTS).chain(luminous_arc::LAYOUTS).find(|l| l.looks(d)) {
        if let Ok(t) = l.parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = tables::open(d) {
        return Some(t);
    }
    if mmbn::looks(d) {
        if let Ok(t) = mmbn::parse(d) {
            return Some(t);
        }
    }
    if mega_man_zero_zx::looks(d) {
        if let Ok(t) = mega_man_zero_zx::parse(d) {
            return Some(t);
        }
    }
    if soul_reaver_ps1::looks(d) {
        if let Ok(t) = soul_reaver_ps1::parse(d) {
            return Some(t);
        }
    }
    if tactics_ogre_ps1::looks(d) {
        if let Ok(t) = tactics_ogre_ps1::parse(d) {
            return Some(t);
        }
    }
    if gt3::looks(d) {
        if let Ok(t) = gt3::parse(d) {
            return Some(t);
        }
    }
    if hackgu::looks(d) {
        if let Ok(t) = hackgu::parse(d) {
            return Some(t);
        }
    }
    if dothack::looks(d) {
        if let Ok(t) = dothack::parse(d) {
            return Some(t);
        }
    }
    if kagero::looks(d) {
        if let Ok(t) = kagero::parse(d) {
            return Some(t);
        }
    }
    if dmcps2::looks(d) {
        if let Ok(t) = dmcps2::parse(d) {
            return Some(t);
        }
    }
    if tekken::looks(d) {
        if let Ok(t) = tekken::parse(d) {
            return Some(t);
        }
    }
    if silenthill::looks(d) {
        if let Ok(t) = silenthill::parse(d) {
            return Some(t);
        }
    }
    if thps::looks(d) {
        if let Ok(t) = thps::parse(d) {
            return Some(t);
        }
    }
    if crash::looks(d) {
        if let Ok(t) = crash::parse(d) {
            return Some(t);
        }
    }
    if dmc3::looks(d) {
        if let Ok(t) = dmc3::parse(d) {
            return Some(t);
        }
    }
    if suikoden4::looks_like(d) {
        if let Ok(t) = suikoden4::parse(d) {
            return Some(t);
        }
    }
    if rogue_galaxy::looks_like(d) {
        if let Ok(t) = rogue_galaxy::parse(d) {
            return Some(t);
        }
    }
    if dark_cloud::looks_like(d) {
        if let Ok(t) = dark_cloud::parse(d) {
            return Some(t);
        }
    }
    if gow_ps2::looks_like(d) {
        if let Ok(t) = gow_ps2::parse(d) {
            return Some(t);
        }
    }
    if re4::looks(d) {
        if let Ok(t) = re4::parse(d) {
            return Some(t);
        }
    }
    if mgs1::looks_like(d) {
        if let Ok(t) = mgs1::parse(d) {
            return Some(t);
        }
    }
    if legend_of_dragoon::looks_like(d) {
        if let Ok(t) = legend_of_dragoon::parse(d) {
            return Some(t);
        }
    }
    if legend_of_legaia::looks_like(d) {
        if let Ok(t) = legend_of_legaia::parse(d) {
            return Some(t);
        }
    }
    if okami::looks_like(d) {
        if let Ok(t) = okami::parse(d) {
            return Some(t);
        }
    }
    if brc::looks_like(d) {
        if let Ok(t) = brc::parse(d) {
            return Some(t);
        }
    }
    if grindea::looks_like(d) {
        if let Ok(t) = grindea::parse(d) {
            return Some(t);
        }
    }
    if bof3::looks_like(d) {
        if let Ok(t) = bof3::parse(d) {
            return Some(t);
        }
    }
    if lunar_sss::looks_like(d) {
        if let Ok(t) = lunar_sss::parse(d) {
            return Some(t);
        }
    }
    if vagrant_story::looks_like(d) {
        if let Ok(t) = vagrant_story::parse(d) {
            return Some(t);
        }
    }
    if wild_arms::looks_like(d) {
        if let Ok(t) = wild_arms::parse(d) {
            return Some(t);
        }
    }
    if parasite_eve::looks_like(d) {
        if let Ok(t) = parasite_eve::parse(d) {
            return Some(t);
        }
    }
    if saga_frontier::looks_like(d) {
        if let Ok(t) = saga_frontier::parse(d) {
            return Some(t);
        }
    }
    if saga_frontier2::looks_like(d) {
        if let Ok(t) = saga_frontier2::parse(d) {
            return Some(t);
        }
    }
    if lunar2::looks_like(d) {
        if let Ok(t) = lunar2::parse(d) {
            return Some(t);
        }
    }
    if persona2_ep::looks_like(d) {
        if let Ok(t) = persona2_ep::parse(d) {
            return Some(t);
        }
    }
    if mega_man_legends2::looks_like(d) {
        if let Ok(t) = mega_man_legends2::parse(d) {
            return Some(t);
        }
    }
    if summon_night::looks_like(d) {
        if let Ok(t) = summon_night::parse(d) {
            return Some(t);
        }
    }
    if onimusha_3::looks_like(d) {
        if let Ok(t) = onimusha_3::parse(d) {
            return Some(t);
        }
    }
    if xmen_legends::looks_like(d) {
        if let Ok(t) = xmen_legends::parse(d) {
            return Some(t);
        }
    }
    if superstar_saga::looks_like(d) {
        if let Ok(t) = superstar_saga::parse(d) {
            return Some(t);
        }
    }
    if mario_sports::looks_like(d) {
        if let Ok(t) = mario_sports::parse(d) {
            return Some(t);
        }
    }
    if knight_of_lodis::looks_like(d) {
        if let Ok(t) = knight_of_lodis::parse(d) {
            return Some(t);
        }
    }
    if ff5gba::looks_like(d) {
        if let Ok(t) = ff5gba::parse(d) {
            return Some(t);
        }
    }
    if ff5ps1::looks_like(d) {
        if let Ok(t) = ff5ps1::parse(d) {
            return Some(t);
        }
    }
    if square_ps1::is_ct(d) {
        if let Ok(t) = square_ps1::parse_ct(d) {
            return Some(t);
        }
    }
    if square_ps1::is_ff6(d) {
        if let Ok(t) = square_ps1::parse_ff6(d) {
            return Some(t);
        }
    }
    if ff_origins::is_1(d) {
        if let Ok(t) = ff_origins::parse_1(d) {
            return Some(t);
        }
    }
    if ff_origins::is_2(d) {
        if let Ok(t) = ff_origins::parse_2(d) {
            return Some(t);
        }
    }
    if dragon_warrior7::looks_like(d) {
        if let Ok(t) = dragon_warrior7::parse(d) {
            return Some(t);
        }
    }
    if harvest_moon_btn::looks_like(d) {
        if let Ok(t) = harvest_moon_btn::parse(d) {
            return Some(t);
        }
    }
    if digimon_world::looks_like(d) {
        if let Ok(t) = digimon_world::parse(d) {
            return Some(t);
        }
    }
    if digimon_world3::looks_like(d) {
        if let Ok(t) = digimon_world3::parse(d) {
            return Some(t);
        }
    }
    if gt2::looks_like(d) {
        if let Ok(t) = gt2::parse(d) {
            return Some(t);
        }
    }
    if legend_of_mana_ps1::looks_like(d) {
        if let Ok(t) = legend_of_mana_ps1::parse(d) {
            return Some(t);
        }
    }
    if xenogears::looks_like(d) {
        if let Ok(t) = xenogears::parse(d) {
            return Some(t);
        }
    }
    if re23::looks_2(d) {
        if let Ok(t) = re23::parse_2(d) {
            return Some(t);
        }
    }
    if re23::looks_3(d) {
        if let Ok(t) = re23::parse_3(d) {
            return Some(t);
        }
    }
    if re1::looks(d) {
        if let Ok(t) = re1::parse(d) {
            return Some(t);
        }
    }
    if fft::looks(d) {
        if let Ok(t) = fft::parse(d) {
            return Some(t);
        }
    }
    if ff8::looks(d) {
        if let Ok(t) = ff8::parse(d) {
            return Some(t);
        }
    }
    if sotn::looks(d) {
        if let Ok(t) = sotn::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = civ7::parse(d) {
        return Some(t);
    }
    if let Some(t) = pillars2::parse(d) {
        return Some(t);
    }
    if let Some(t) = digimon_ts::parse(d) {
        return Some(t);
    }
    if let Some(t) = fallout_tactics::parse(d) {
        return Some(t);
    }
    if let Some(t) = the_thing::parse(d) {
        return Some(t);
    }
    if let Some(t) = arkham_knight::parse(d) {
        return Some(t);
    }
    if let Some(t) = soviet_republic::parse(d) {
        return Some(t);
    }
    if let Some(t) = crimson_desert::parse(d) {
        return Some(t);
    }
    if let Some(t) = sr2::parse(d) {
        return Some(t);
    }
    if let Some(t) = tropico5::parse(d) {
        return Some(t);
    }
    if let Some(t) = twom::parse(d) {
        return Some(t);
    }
    if let Some(t) = forager::parse(d) {
        return Some(t);
    }
    if let Some(t) = nfsmw::parse(d) {
        return Some(t);
    }
    if let Some(t) = nfsu2::parse(d) {
        return Some(t);
    }
    if slime2::looks(d) {
        if let Some(t) = slime2::parse(d) {
            return Some(t);
        }
    }
    if slime::looks(d) {
        if let Some(t) = slime::parse(d) {
            return Some(t);
        }
    }
    if dxmd::looks(d) {
        if let Some(t) = dxmd::parse(d) {
            return Some(t);
        }
    }
    if rdr::looks_1(d) {
        if let Some(t) = rdr::parse_1(d) {
            return Some(t);
        }
    }
    if gta5::looks(d) {
        if let Some(t) = gta5::parse(d) {
            return Some(t);
        }
    }
    if rdr::looks_2(d) {
        if let Some(t) = rdr::parse_2(d) {
            return Some(t);
        }
    }
    if anvil::looks(d) {
        if let Some(t) = anvil::parse(d) {
            return Some(t);
        }
    }
    if dishonored2::looks(d) {
        if let Some(t) = dishonored2::parse(d) {
            return Some(t);
        }
    }
    if ghost_tsushima::looks(d) {
        if let Some(t) = ghost_tsushima::parse(d) {
            return Some(t);
        }
    }
    if sleeping_dogs::looks(d) {
        if let Some(t) = sleeping_dogs::parse(d) {
            return Some(t);
        }
    }
    if hzd::looks(d) {
        if let Some(t) = hzd::parse(d) {
            return Some(t);
        }
    }
    if fable::looks(d) {
        if let Some(t) = fable::parse(d) {
            return Some(t);
        }
    }
    if anno::looks(d) {
        if let Some(t) = anno::parse(d) {
            return Some(t);
        }
    }
    if re5::looks(d) {
        if let Some(t) = re5::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = republique::parse(d) {
        return Some(t);
    }
    if es2::looks(d) {
        if let Some(t) = es2::parse(d) {
            return Some(t);
        }
    }
    if deadcells::looks_chunks(d) {
        if let Some(t) = deadcells::parse(d) {
            return Some(t);
        }
    }
    // Checksummed JSON: before the plain JSON reader gets it.
    if vampire::looks(d) {
        if let Ok(t) = vampire::parse(d) {
            return Some(t);
        }
    }
    if kcd1::looks(d) {
        if let Ok(t) = kcd1::parse(d) {
            return Some(t);
        }
    }
    if kcd2::looks(d) {
        if let Ok(t) = kcd2::parse(d) {
            return Some(t);
        }
    }
    if lua::looks_dst_player(d) {
        if let Ok(t) = lua::parse_dst_player(d) {
            return Some(t);
        }
    }
    if bloodmoney::looks(d) {
        if let Ok(t) = bloodmoney::parse(d) {
            return Some(t);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    if f1manager::looks(d) {
        if let Ok(t) = f1manager::parse(d) {
            return Some(t);
        }
    }
    if d.starts_with(b"SQLite format 3\0") {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if zomboid::looks(d) {
                if let Ok(t) = zomboid::parse(d) {
                    return Some(t);
                }
            }
            if let Some(t) = scrap_mechanic::parse(d) {
                return Some(t);
            }
            if gdt::looks(d) {
                if let Ok(t) = gdt::parse(d) {
                    return Some(t);
                }
            }
            if soulmask::looks(d) {
                if let Ok(t) = soulmask::parse(d) {
                    return Some(t);
                }
            }
            if vintagestory::looks(d) {
                if let Ok(t) = vintagestory::parse(d) {
                    return Some(t);
                }
            }
            return sqlite::parse(d).ok().map(car_dealer_texts).map(troubleshooter_items);
        }
        // The browser version has no SQLite: the file opens as hex.
        #[cfg(target_arch = "wasm32")]
        return None;
    }
    if starbound::looks(d) {
        if let Ok(t) = starbound::parse(d) {
            return Some(t);
        }
    }
    if d.starts_with(b"bplist") {
        return plistf::parse(d).ok();
    }
    if let Some(t) = parse_aurora(d, None) {
        return Some(t);
    }
    if pdxbin::looks(d) {
        if let Ok(t) = pdxbin::parse(d) {
            return Some(t);
        }
    }
    if pokemon12::looks(d) {
        if let Ok(t) = pokemon12::parse(d) {
            return Some(t);
        }
    }
    if pkm_3ds::looks(d) {
        if let Ok(t) = pkm_3ds::parse(d) {
            return Some(t);
        }
    }
    if pkm_lgpe::looks(d) {
        if let Ok(t) = pkm_lgpe::parse(d) {
            return Some(t);
        }
    }
    if pkm_switch::looks(d) {
        if let Ok(t) = pkm_switch::parse(d) {
            return Some(t);
        }
    }
    if kirby::looks(d) {
        if let Ok(t) = kirby::parse(d) {
            return Some(t);
        }
    }
    if mhgu::looks(d) {
        if let Ok(t) = mhgu::parse(d) {
            return Some(t);
        }
    }
    if mk8d::looks(d) {
        if let Ok(t) = mk8d::parse(d) {
            return Some(t);
        }
    }
    if dkctf::looks(d) {
        if let Ok(t) = dkctf::parse(d) {
            return Some(t);
        }
    }
    if smbw::looks(d) {
        if let Ok(t) = smbw::parse(d) {
            return Some(t);
        }
    }
    if mdread::looks(d) {
        if let Ok(t) = mdread::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = ffta::parse(d).or_else(|| mkds::parse(d)).or_else(|| ffcc::parse(d)).or_else(|| ffta2::parse(d)).or_else(|| uncharted2::parse(d)).or_else(|| dungeon_master::parse(d)).or_else(|| angel_of_darkness::parse(d)).or_else(|| half_life_ps2::parse(d)) {
        return Some(t);
    }
    if let Some(t) = samus_returns::parse(d) {
        return Some(t);
    }
    if smo::looks(d) {
        if let Ok(t) = smo::parse(d) {
            return Some(t);
        }
    }
    if fe_engage::looks(d) {
        if let Ok(t) = fe_engage::parse(d) {
            return Some(t);
        }
    }
    if acnh::looks(d) {
        if let Ok(t) = acnh::parse(d) {
            return Some(t);
        }
    }
    if acnl::looks(d) {
        if let Ok(t) = acnl::parse(d) {
            return Some(t);
        }
    }
    if pokemon_gc::looks(d) {
        if let Ok(t) = pokemon_gc::parse(d) {
            return Some(t);
        }
    }
    if pkm_bdsp::looks(d) {
        if let Ok(t) = pkm_bdsp::parse(d) {
            return Some(t);
        }
    }
    if pkm_nds::looks(d) {
        if let Ok(t) = pkm_nds::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = pokemon3::parse_storage(d) {
        return Some(t);
    }
    if pokemon3::looks(d) {
        if let Ok(t) = pokemon3::parse(d) {
            return Some(t);
        }
    }
    if goldensun::looks(d) {
        if let Ok(t) = goldensun::parse(d) {
            return Some(t);
        }
    }
    if bethesda::looks(d) {
        if let Ok(t) = bethesda::parse(d) {
            return Some(t);
        }
    }
    if gow::looks_2018(d) {
        if let Ok(t) = gow::parse_2018(d) {
            return Some(t);
        }
    }
    if gow::looks_ragnarok(d) {
        if let Ok(t) = gow::parse_ragnarok(d) {
            return Some(t);
        }
    }
    if dai::looks(d) {
        if let Ok(t) = dai::parse(d) {
            return Some(t);
        }
    }
    if mea::looks(d) {
        if let Ok(t) = mea::parse(d) {
            return Some(t);
        }
    }
    if ds2::looks_data(d) {
        if let Ok(t) = ds2::parse(d) {
            return Some(t);
        }
    }
    if ds1::looks_data(d) {
        if let Ok(t) = ds1::parse(d) {
            return Some(t);
        }
    }
    if ffxv::looks(d) {
        if let Ok(t) = ffxv::parse(d) {
            return Some(t);
        }
    }
    if kiwami::looks(d) {
        if let Ok(t) = kiwami::parse(d) {
            return Some(t);
        }
    }
    if ishin::looks(d) {
        if let Ok(t) = ishin::parse(d) {
            return Some(t);
        }
    }
    if yakuza_old::looks(d) {
        if let Ok(t) = yakuza_old::parse(d) {
            return Some(t);
        }
    }
    if yakuza0::looks(d) {
        if let Ok(t) = yakuza0::parse(d) {
            return Some(t);
        }
    }
    if metro::looks(d) {
        if let Ok(t) = metro::parse(d) {
            return Some(t);
        }
    }
    if morrowind::looks(d) {
        if let Ok(t) = morrowind::parse(d) {
            return Some(t);
        }
    }
    if starfield::looks(d) {
        if let Ok(t) = starfield::parse(d) {
            return Some(t);
        }
    }
    if oblivion::looks(d) {
        if let Ok(t) = oblivion::parse(d) {
            return Some(t);
        }
    }
    if sv6::looks(d) {
        if let Ok(t) = sv6::parse(d) {
            return Some(t);
        }
    }
    if sv4::looks(d) {
        if let Ok(t) = sv4::parse(d) {
            return Some(t);
        }
    }
    if d.starts_with(b"OTTN") && ottd::looks(d) {
        if let Ok(t) = ottd::parse(d) {
            return Some(t);
        }
    }
    if grimrock::looks(d) {
        if let Ok(t) = grimrock::parse(d) {
            return Some(t);
        }
    }
    if smrpg::looks(d) {
        if let Ok(t) = smrpg::parse(d) {
            return Some(t);
        }
    }
    if fe9::looks(d) {
        if let Ok(t) = fe9::parse(d) {
            return Some(t);
        }
    }
    if ttyd::looks(d) {
        if let Ok(t) = ttyd::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = shiningforce::parse(d) {
        return Some(t);
    }
    if let Some(t) = mystery_dungeon::parse(d).or_else(|| dot_heroes::parse(d)).or_else(|| theatrhythm::parse(d)) {
        return Some(t);
    }
    if let Some(t) = classics::parse(d).or_else(|| consoles::parse(d)) {
        return Some(t);
    }
    if castlevania::looks(d) {
        if let Ok(t) = castlevania::parse(d) {
            return Some(t);
        }
    }
    if castlevania::looks_collection(d) {
        if let Ok(t) = castlevania::parse_collection(d) {
            return Some(t);
        }
    }
    if advancewars::looks(d) {
        if let Ok(t) = advancewars::parse(d) {
            return Some(t);
        }
    }
    if advancewars::looks2(d) {
        if let Ok(t) = advancewars::parse2(d) {
            return Some(t);
        }
    }
    if civ1::looks(d) {
        if let Ok(t) = civ1::parse(d) {
            return Some(t);
        }
    }
    if pirates_amiga::looks(d) {
        if let Ok(t) = pirates_amiga::parse(d) {
            return Some(t);
        }
    }
    if legacy_of_ys::looks(d) {
        if let Ok(t) = legacy_of_ys::parse(d) {
            return Some(t);
        }
    }
    if mm3_amiga::looks(d) {
        if let Ok(t) = mm3_amiga::parse(d) {
            return Some(t);
        }
    }
    if gold_box::looks(d) {
        if let Ok(t) = gold_box::parse(d) {
            return Some(t);
        }
    }
    if fe7::looks(d) {
        if let Ok(t) = fe7::parse(d) {
            return Some(t);
        }
    }
    if khcom::looks(d) {
        if let Ok(t) = khcom::parse(d) {
            return Some(t);
        }
    }
    if supermetroid::looks(d) {
        if let Ok(t) = supermetroid::parse(d) {
            return Some(t);
        }
    }
    if oracle::looks(d) {
        if let Ok(t) = oracle::parse(d) {
            return Some(t);
        }
    }
    if mysticquest::looks(d) {
        if let Ok(t) = mysticquest::parse(d) {
            return Some(t);
        }
    }
    if secretofmana::looks(d) {
        if let Ok(t) = secretofmana::parse(d) {
            return Some(t);
        }
    }
    if chronotrigger::looks(d) {
        if let Ok(t) = chronotrigger::parse(d) {
            return Some(t);
        }
    }
    if ff6snes::looks(d) {
        if let Ok(t) = ff6snes::parse(d) {
            return Some(t);
        }
    }
    if zelda_lttp::looks(d) {
        if let Ok(t) = zelda_lttp::parse(d) {
            return Some(t);
        }
    }
    if nintendo::ki_looks(d) {
        if let Ok(t) = nintendo::parse_ki(d) {
            return Some(t);
        }
    }
    if nintendo::tkc_looks(d) {
        if let Ok(t) = nintendo::parse_tkc(d) {
            return Some(t);
        }
    }
    if nintendo::mk7_looks(d) {
        if let Ok(t) = nintendo::parse_mk7(d) {
            return Some(t);
        }
    }
    if nintendo::skc_looks(d) {
        if let Ok(t) = nintendo::parse_skc(d) {
            return Some(t);
        }
    }
    if nintendo::smash_looks(d) {
        if let Ok(t) = nintendo::parse_smash(d) {
            return Some(t);
        }
    }
    if c2ar::looks(d) {
        if let Ok(t) = c2ar::parse(d) {
            return Some(t);
        }
    }
    if lttp_gba::looks(d) {
        if let Ok(t) = lttp_gba::parse(d) {
            return Some(t);
        }
    }
    if minishcap::looks(d) {
        if let Ok(t) = minishcap::parse(d) {
            return Some(t);
        }
    }
    if totk::looks(d) {
        if let Ok(t) = totk::parse(d) {
            return Some(t);
        }
    }
    if botw::looks(d) {
        if let Ok(t) = botw::parse(d) {
            return Some(t);
        }
    }
    if mldt::looks(d) {
        if let Ok(t) = mldt::parse(d) {
            return Some(t);
        }
    }
    if xc1::looks(d) {
        if let Ok(t) = xc1::parse(d) {
            return Some(t);
        }
    }
    if xc2::looks(d) {
        if let Ok(t) = xc2::parse(d) {
            return Some(t);
        }
    }
    if xc3::looks(d) {
        if let Ok(t) = xc3::parse(d) {
            return Some(t);
        }
    }
    if sm64::looks(d) {
        if let Ok(t) = sm64::parse(d) {
            return Some(t);
        }
    }
    if sw4ii::looks(d) {
        if let Ok(t) = sw4ii::parse(d) {
            return Some(t);
        }
    }
    if aot::looks(d) {
        if let Ok(t) = aot::parse(d) {
            return Some(t);
        }
    }
    if dw7xl::looks(d) {
        if let Ok(t) = dw7xl::parse(d) {
            return Some(t);
        }
    }
    if twp::looks(d) {
        if let Ok(t) = twp::parse(d) {
            return Some(t);
        }
    }
    if twp::looks_monkey(d) {
        if let Ok(t) = twp::parse_monkey(d) {
            return Some(t);
        }
    }
    if wo3u::looks(d) {
        if let Ok(t) = wo3u::parse(d) {
            return Some(t);
        }
    }
    if sw5::looks(d) {
        if let Ok(t) = sw5::parse(d) {
            return Some(t);
        }
    }
    if stars::looks(d) {
        if let Ok(t) = stars::parse(d) {
            return Some(t);
        }
    }
    if wo1::looks(d) {
        if let Ok(t) = wo1::parse(d) {
            return Some(t);
        }
    }
    if sw2::looks(d) {
        if let Ok(t) = sw2::parse(d) {
            return Some(t);
        }
    }
    if dw4h::looks(d) {
        if let Ok(t) = dw4h::parse(d) {
            return Some(t);
        }
    }
    if wo4::looks(d) {
        if let Ok(t) = wo4::parse(d) {
            return Some(t);
        }
    }
    if factorio::looks(d) {
        if let Ok(t) = factorio::parse(d) {
            return Some(t);
        }
    }
    if civ4::looks(d) {
        if let Ok(t) = civ4::parse(d) {
            return Some(t);
        }
    }
    if stalker::looks(d) {
        if let Ok(t) = stalker::parse(d) {
            return Some(t);
        }
    }
    if legendofmana::looks(d) {
        if let Ok(t) = legendofmana::parse(d) {
            return Some(t);
        }
    }
    if mafia3::looks(d) {
        if let Ok(t) = mafia3::parse(d) {
            return Some(t);
        }
    }
    if farcry4::looks(d) {
        if let Ok(t) = farcry4::parse(d) {
            return Some(t);
        }
    }
    if nioh2::looks(d) {
        if let Ok(t) = nioh2::parse(d) {
            return Some(t);
        }
    }
    if nioh3::looks(d) {
        if let Ok(t) = nioh3::parse(d) {
            return Some(t);
        }
    }
    if bayonetta::looks(d) {
        if let Ok(t) = bayonetta::parse(d) {
            return Some(t);
        }
    }
    if edf5::looks(d) {
        if let Ok(t) = edf5::parse(d) {
            return Some(t);
        }
    }
    if bloodborne::looks(d) {
        if let Ok(t) = bloodborne::parse(d) {
            return Some(t);
        }
    }
    for (looks, parse) in [
        (caesar3::looks as fn(&[u8]) -> bool, caesar3::parse as fn(&[u8]) -> Option<TreeDoc>),
        (simcity4::looks, simcity4::parse),
        (powerwash::looks, powerwash::parse),
        (starpoint::looks, starpoint::parse),
        (majesty2::looks, majesty2::parse),
        (totalwar1::looks, totalwar1::parse),
        (xgames::looks, xgames::parse),
        (ufoet::looks, ufoet::parse),
        (swheist::looks, swheist::parse),
        (bussim16::looks, bussim16::parse),
        (disciples_liberation::looks, disciples_liberation::parse),
        (stream_parts::looks, stream_parts::parse),
    ] {
        if looks(d) {
            if let Some(t) = parse(d) {
                return Some(t);
            }
        }
    }
    if kbii::looks(d) {
        if let Ok(t) = kbii::parse(d) {
            return Some(t);
        }
    }
    if in_sound_mind::looks(d) {
        if let Ok(t) = in_sound_mind::parse(d) {
            return Some(t);
        }
    }
    for (looks, parse) in [(arx::looks as fn(&[u8]) -> bool, arx::parse as fn(&[u8]) -> Result<TreeDoc, String>), (ue3_json::looks, ue3_json::parse), (iwd2::looks, iwd2::parse), (roa::looks, roa::parse), (fate::looks, fate::parse), (sword_fairy::looks, sword_fairy::parse), (serpents_gaze::looks, serpents_gaze::parse), (dune1::looks, dune1::parse), (shenmue::looks, shenmue::parse), (pokemon_conquest::looks, pokemon_conquest::parse), (charlie_murder::looks, charlie_murder::parse), (turok::looks, turok::parse), (strider::looks, strider::parse), (journey::looks, journey::parse), (wonderland::looks, wonderland::parse), (dungeon_siege::looks, dungeon_siege::parse), (dungeon_siege2::looks, dungeon_siege2::parse), (divinity2::looks, divinity2::parse), (divine_divinity::looks, divine_divinity::parse), (divine_divinity::looks_inventory, divine_divinity::parse_inventory), (tomb_raider_reboot::looks, tomb_raider_reboot::parse), (darksiders2::looks, darksiders2::parse), (darksiders2::switch::looks, darksiders2::switch::parse), (crystar::looks, crystar::parse), (diablo3::looks, diablo3::parse), (disgaea::complete::looks, disgaea::complete::parse), (darksiders::looks, darksiders::parse), (bastion::looks, bastion::parse), (simpsons::looks, simpsons::parse), (wizardry8::looks, wizardry8::parse), (pirates::looks, pirates::parse), (hat_in_time::looks, hat_in_time::parse), (risen::looks, risen::parse), (risen2::looks, risen2::parse), (outer_worlds::looks, outer_worlds::parse), (fable3::looks, fable3::parse), (ruined_king::looks, ruined_king::parse), (sandrock::looks, sandrock::parse), (sudeki::looks, sudeki::parse), (arkham_asylum::looks, arkham_asylum::parse), (psychonauts::looks, psychonauts::parse), (silverfall::looks, silverfall::parse), (anachronox::looks, anachronox::parse), (far_cry2::looks, far_cry2::parse), (aquaria::looks, aquaria::parse), (galaxy_on_fire2::looks, galaxy_on_fire2::parse), (doom::looks, doom::parse), (hexen::looks, hexen::parse), (idtech4::looks, idtech4::parse), (quake::looks, quake::parse), (ittle_dew2::looks, ittle_dew2::parse), (friendly_neighborhood::looks, friendly_neighborhood::parse), (frostpunk2::looks, frostpunk2::parse), (jagged_alliance2::looks, jagged_alliance2::parse), (amid_evil::looks, amid_evil::parse), (sacred2::looks, sacred2::parse), (space_siege::looks, space_siege::parse), (lba2::looks, lba2::parse), (sinking_city::looks, sinking_city::parse), (painkiller::looks, painkiller::parse), (weird_west::looks, weird_west::parse), (lionheart::looks, lionheart::parse), (dark_sector::looks, dark_sector::parse), (forgive_me_father::looks, forgive_me_father::parse), (terminator_resistance::looks, terminator_resistance::parse), (robocop::looks, robocop::parse), (wartales::looks, wartales::parse), (cash_cleaner::looks, cash_cleaner::parse), (chasm::looks, chasm::parse), (you_are_empty::looks, you_are_empty::parse), (contractville::looks, contractville::parse), (elex::looks, elex::parse), (mindustry::looks, mindustry::parse), (remember_me::looks, remember_me::parse), (neversoft::looks, neversoft::parse), (metal_gear_ps2::looks, metal_gear_ps2::parse), (gunslinger::looks, gunslinger::parse), (classic_unreal::looks, classic_unreal::parse), (crysis::looks, crysis::parse), (serious_sam::looks, serious_sam::parse), (theme_hospital::looks, theme_hospital::parse), (true_crime::looks, true_crime::parse), (quake2::looks, quake2::parse), (raven::looks, raven::parse), (rtcw::looks, rtcw::parse), (sof2::looks, sof2::parse), (scrapland::looks, scrapland::parse), (shadowgrounds::looks, shadowgrounds::parse), (spaceforce::looks, spaceforce::parse), (spelunky::looks, spelunky::parse), (spelunky2::looks, spelunky2::parse), (system_shock::looks, system_shock::parse), (tomb_raider::looks, tomb_raider::parse), (gunfire_games::looks as fn(&[u8]) -> bool, gunfire_games::parse as fn(&[u8]) -> Result<TreeDoc, String>), (gunfire_games::remnant2::looks, gunfire_games::remnant2::parse), (phoenix_point::looks, phoenix_point::parse), (pyre::looks as fn(&[u8]) -> bool, pyre::parse as fn(&[u8]) -> Result<TreeDoc, String>), (state_of_decay2::looks, state_of_decay2::parse), (dark_envoy::looks, dark_envoy::parse), (dark_forces2::looks, dark_forces2::parse), (carmageddon::looks, carmageddon::parse), (enslaved::looks, enslaved::parse), (men_of_valor::looks, men_of_valor::parse), (omikron::looks, omikron::parse), (descent3::looks, descent3::parse), (duke3d::looks, duke3d::parse), (shadow_warrior::looks, shadow_warrior::parse), (bioshock_player::looks, bioshock_player::parse), (dino_crisis2::looks, dino_crisis2::parse), (warcraft2_dos::looks, warcraft2_dos::parse), (friend_or_foe::looks, friend_or_foe::parse), (bolt::looks, bolt::parse), (pro_skater2::looks, pro_skater2::parse), (duke_forever::looks, duke_forever::parse), (resident_evil_4::looks, resident_evil_4::parse), (ninja_gaiden::looks, ninja_gaiden::parse), (manhunt::looks, manhunt::parse), (deadpool::looks, deadpool::parse), (renegade::looks, renegade::parse), (redemption::looks, redemption::parse), (bge::looks, bge::parse), (bladerunner::looks, bladerunner::parse), (abe::looks, abe::parse), (blood::looks, blood::parse), (thief::looks, thief::parse), (halo1::looks, halo1::parse), (call_of_duty::looks, call_of_duty::parse), (mafia1::looks, mafia1::parse), (ubertools::looks, ubertools::parse), (wizardry6::looks, wizardry6::parse), (dune2::looks, dune2::parse), (alpha_prime::looks, alpha_prime::parse), (homecoming::looks, homecoming::parse), (silenthill4::looks, silenthill4::parse), (sin::looks, sin::parse), (flatout2::looks, flatout2::parse), (godfather::looks, godfather::parse), (nfs_underground::looks, nfs_underground::parse), (binary_domain::looks, binary_domain::parse), (kingpin::looks, kingpin::parse), (heretic2::looks, heretic2::parse), (gothic_world::looks, gothic_world::parse), (miasmata::looks, miasmata::parse), (x_blades::looks, x_blades::parse), (sonic_adventure_dx::looks, sonic_adventure_dx::parse), (worms_xom::looks, worms_xom::parse), (bombshell::looks, bombshell::parse), (tomb_raider_classic::looks, tomb_raider_classic::parse), (diesel::looks, diesel::parse), (fall_gaia::looks, fall_gaia::parse), (immortal_unchained::looks, immortal_unchained::parse), (gothic3::looks, gothic3::parse), (xrg::looks, xrg::parse), (disciples3::looks, disciples3::parse), (jagged_alliance_bia::looks, jagged_alliance_bia::parse), (redguard::looks, redguard::parse), (hammerwatch::looks, hammerwatch::parse), (jagged_alliance1::looks, jagged_alliance1::parse), (argonauts::looks, argonauts::parse), (dawn_of_war2::looks, dawn_of_war2::parse), (omega_quintet::looks, omega_quintet::parse), (zanzarah::looks, zanzarah::parse), (agarest::looks, agarest::parse), (dungeon_rats::looks, dungeon_rats::parse), (krondor::looks, krondor::parse), (mechcommander2::looks, mechcommander2::parse), (nostalgaia::looks, nostalgaia::parse), (crash_nsane::looks, crash_nsane::parse), (evil_within2::looks, evil_within2::parse), (lost_planet3::looks, lost_planet3::parse), (panzers::looks, panzers::parse), (bfme::looks, bfme::parse), (ghost_master::looks, ghost_master::parse), (bureau::looks, bureau::parse), (arcanum::looks, arcanum::parse), (fear::looks, fear::parse), (worms_locks::looks, worms_locks::parse), (gta2::looks, gta2::parse), (agents_of_mayhem::looks, agents_of_mayhem::parse), (thief2014::looks, thief2014::parse), (carnivores2::looks, carnivores2::parse), (kaze::looks, kaze::parse), (ducktales::looks, ducktales::parse), (act_of_war::looks, act_of_war::parse), (annihilated_empires::looks, annihilated_empires::parse), (aoe1::looks, aoe1::parse), (aoe2::looks, aoe2::parse), (aom::looks, aom::parse), (cossacks::looks, cossacks::parse), (cossacks_profile::looks, cossacks_profile::parse), (starcraft_profile::looks, starcraft_profile::parse), (ground_control::looks, ground_control::parse), (red_alert3::looks, red_alert3::parse), (syndicate::looks, syndicate::parse), (supertux::looks, supertux::parse), (penguin_heist::looks, penguin_heist::parse), (dungeons2::looks, dungeons2::parse), (bloodwest::looks, bloodwest::parse), (endling::looks, endling::parse), (prodeus::looks, prodeus::parse), (dungeons2::looks_4, dungeons2::parse_4), (fast_racing_neo::looks, fast_racing_neo::parse), (fast_racing_neo::looks_rmx, fast_racing_neo::parse_rmx), (garfield_furious::looks, garfield_furious::parse), (overcooked_switch::looks, overcooked_switch::parse), (pokemon_quest::looks, pokemon_quest::parse), (pokemon_stadium::looks, pokemon_stadium::parse), (rayman2_gbc::looks, rayman2_gbc::parse), (rayman_legends::looks, rayman_legends::parse), (gravity_rush2::looks, gravity_rush2::parse), (counted_texts::looks_gods, counted_texts::parse_gods), (counted_texts::looks_shapes, counted_texts::parse_shapes), (counted_texts::looks_picto, counted_texts::parse_picto), (counted_texts::looks_kantai, counted_texts::parse_kantai), (viking::looks, viking::parse), (world_in_conflict::looks, world_in_conflict::parse), (red_faction::looks, red_faction::parse), (mdk::looks, mdk::parse), (pariah::looks, pariah::parse), (moh_airborne::looks, moh_airborne::parse), (sof::looks, sof::parse), (daikatana::looks, daikatana::parse), (delta_force::looks, delta_force::parse), (igi::looks, igi::parse), (xiii::looks, xiii::parse), (harvester::looks, harvester::parse), (requiem::looks, requiem::parse), (frostbite::looks, frostbite::parse), (gun_metal::looks, gun_metal::parse), (fear3::looks, fear3::parse), (wolfenstein_2009::looks, wolfenstein_2009::parse), (wolfenstein_order::looks, wolfenstein_order::parse), (nfs_carbon::looks, nfs_carbon::parse), (absolum::looks, absolum::parse), (nioh::looks, nioh::parse), (tropico6::looks, tropico6::parse), (pathologic2::looks, pathologic2::parse), (riftbreaker::looks, riftbreaker::parse), (callisto::looks, callisto::parse), (blasphemous2::looks, blasphemous2::parse), (titanfall2::looks, titanfall2::parse), (desperados3::looks, desperados3::parse), (control_resonant::looks, control_resonant::parse), (tdu2::looks, tdu2::parse), (tactics_ogre::looks, tactics_ogre::parse), (everwind::looks, everwind::parse), (ea_rosters::looks, ea_rosters::parse), (silent_hill3::looks, silent_hill3::parse), (ape_escape2::looks, ape_escape2::parse), (perfect_dark::looks, perfect_dark::parse), (pikmin::looks, pikmin::parse), (pokemon_ranger::looks, pokemon_ranger::parse), (guitar_hero::looks, guitar_hero::parse), (world_of_ff::looks, world_of_ff::parse), (switch_small::looks_touryst, switch_small::parse_touryst), (switch_small::looks_tmnt, switch_small::parse_tmnt), (switch_small::looks_voez, switch_small::parse_voez), (switch_small::looks_wulverblade, switch_small::parse_wulverblade), (switch_small::looks_tangledeep, switch_small::parse_tangledeep), (animal_crossing::looks, animal_crossing::parse), (dq11_3ds::looks, dq11_3ds::parse), (aidyn::looks, aidyn::parse), (final_remix::looks, final_remix::parse), (tomodachi::looks, tomodachi::parse), (miitopia::looks, miitopia::parse), (blast_corps::looks, blast_corps::parse), (superstars_tennis::looks, superstars_tennis::parse), (aki_wrestling::looks, aki_wrestling::parse), (zelda_nes::looks, zelda_nes::parse), (ea_hockey::looks, ea_hockey::parse), (ogre_battle64::looks, ogre_battle64::parse), (snowboarding_1080::looks, snowboarding_1080::parse), (sonic_adventure_dx::looks_gamecube, sonic_adventure_dx::parse_gamecube), (nfsu2::looks_gamecube, nfsu2::parse_gamecube), (nfsu2::looks_ps2, nfsu2::parse_ps2), (worms_locks::looks_gamecube, worms_locks::parse_gamecube), (no_mercy::looks, no_mercy::parse), (trine::looks, trine::parse)] {
        if looks(d) {
            if let Ok(t) = parse(d) {
                return Some(t);
            }
        }
    }
    for (looks, parse) in CLASSICS.into_iter().chain(ADVENTURES.iter().chain(PLAIN_PC).copied()).chain(pc::READERS.iter().copied()) {
        if looks(d) {
            if let Ok(t) = parse(d) {
                return Some(t);
            }
        }
    }
    if psychonauts2::looks(d) {
        if let Ok(t) = psychonauts2::parse(d) {
            return Some(t);
        }
    }
    if mw5::looks(d) {
        if let Ok(t) = mw5::parse(d) {
            return Some(t);
        }
    }
    if solasta::looks(d) {
        if let Some(t) = solasta::parse(d) {
            return Some(t);
        }
    }
    if witcher1::looks(d) {
        if let Some(t) = witcher1::parse(d) {
            return Some(t);
        }
    }
    if freelancer::looks(d) {
        if let Some(t) = freelancer::parse(d) {
            return Some(t);
        }
    }
    if amalur::looks(d) {
        if let Ok(t) = amalur::parse(d) {
            return Some(t);
        }
    }
    if southpark::looks(d) {
        if let Ok(t) = southpark::parse(d) {
            return Some(t);
        }
    }
    if deadspace1::looks(d) {
        if let Some(t) = deadspace1::parse(d) {
            return Some(t);
        }
    }
    if shadowrun::looks(d) {
        if let Some(t) = shadowrun::parse(d) {
            return Some(t);
        }
    }
    if mm7::looks(d) {
        if let Some(t) = mm7::parse(d) {
            return Some(t);
        }
    }
    if vampyr::looks(d) {
        if let Ok(t) = vampyr::parse(d) {
            return Some(t);
        }
    }
    if jade::looks(d) {
        if let Some(t) = jade::parse(d) {
            return Some(t);
        }
    }
    if ninokuni2::looks(d) {
        if let Ok(t) = ninokuni2::parse(d) {
            return Some(t);
        }
    }
    if ninokuni::looks(d) {
        if let Ok(t) = ninokuni::parse(d) {
            return Some(t);
        }
    }
    if reverie::looks(d) {
        if let Ok(t) = reverie::parse(d) {
            return Some(t);
        }
    }
    if xanadu::looks(d) {
        if let Ok(t) = xanadu::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = yoshis_island::parse(d) {
        return Some(t);
    }
    if let Some(t) = xanadu::parse_vita(d) {
        return Some(t);
    }
    if falcom_cs::looks(d) {
        if let Ok(t) = falcom_cs::parse(d) {
            return Some(t);
        }
    }
    if sky::looks(d) {
        if let Ok(t) = sky::parse(d) {
            return Some(t);
        }
    }
    if falcom::looks_cs1(d) {
        if let Ok(t) = falcom::parse_cs1(d) {
            return Some(t);
        }
    }
    if heroes3::looks(d) {
        if let Ok(t) = heroes3::parse(d) {
            return Some(t);
        }
    }
    if gk::looks(d) {
        if let Ok(t) = gk::parse(d) {
            return Some(t);
        }
    }
    if moo2::looks(d) {
        if let Ok(t) = moo2::parse(d) {
            return Some(t);
        }
    }
    if gust::looks(d) {
        if let Ok(t) = gust::parse(d) {
            return Some(t);
        }
    }
    if ryza::looks(d) {
        if let Ok(t) = ryza::parse(d) {
            return Some(t);
        }
    }
    if disgaea6::looks(d) {
        if let Ok(t) = disgaea6::parse(d) {
            return Some(t);
        }
    }
    if disgaea::looks(d) {
        if let Ok(t) = disgaea::parse(d) {
            return Some(t);
        }
    }
    if grimrock2::looks(d) {
        if let Ok(t) = grimrock2::parse(d) {
            return Some(t);
        }
    }
    if hotline2::looks(d) {
        if let Ok(t) = hotline2::parse(d) {
            return Some(t);
        }
    }
    if transistor::looks(d) {
        if let Ok(t) = transistor::parse(d) {
            return Some(t);
        }
    }
    if cloudpunk::looks(d) {
        if let Ok(t) = cloudpunk::parse(d) {
            return Some(t);
        }
    }
    if double_dragon_neon::looks(d) {
        if let Ok(t) = double_dragon_neon::parse(d) {
            return Some(t);
        }
    }
    if chernobylite::looks(d) {
        if let Ok(t) = chernobylite::parse(d) {
            return Some(t);
        }
    }
    if depth_hunter2::looks(d) {
        if let Ok(t) = depth_hunter2::parse(d) {
            return Some(t);
        }
    }
    if gravity_rush::looks(d) {
        if let Ok(t) = gravity_rush::parse(d) {
            return Some(t);
        }
    }
    if metroid_prime::looks(d) {
        if let Ok(t) = metroid_prime::parse(d) {
            return Some(t);
        }
    }
    if ea_tables::looks(d) {
        if let Ok(t) = ea_tables::parse(d) {
            return Some(t);
        }
    }
    if underground::looks(d) {
        if let Ok(t) = underground::parse(d) {
            return Some(t);
        }
    }
    if super_luckys_tale::looks(d) {
        if let Ok(t) = super_luckys_tale::parse(d) {
            return Some(t);
        }
    }
    if nine_years_of_shadows::looks(d) {
        if let Ok(t) = nine_years_of_shadows::parse(d) {
            return Some(t);
        }
    }
    if zombotron::looks(d) {
        if let Ok(t) = zombotron::parse(d) {
            return Some(t);
        }
    }
    if styx::looks(d) {
        if let Ok(t) = styx::parse(d) {
            return Some(t);
        }
    }
    if force_unleashed::looks(d) {
        if let Ok(t) = force_unleashed::parse(d) {
            return Some(t);
        }
    }
    if fez::looks(d) {
        if let Ok(t) = fez::parse(d) {
            return Some(t);
        }
    }
    if avowed::looks(d) {
        if let Ok(t) = avowed::parse(d) {
            return Some(t);
        }
    }
    if costume_quest::looks(d) {
        if let Ok(t) = costume_quest::parse(d) {
            return Some(t);
        }
    }
    if headlander::looks(d) {
        if let Ok(t) = headlander::parse(d) {
            return Some(t);
        }
    }
    if storm::looks(d) {
        if let Ok(t) = storm::parse(d) {
            return Some(t);
        }
    }
    if swashbucklers::looks(d) {
        if let Ok(t) = swashbucklers::parse(d) {
            return Some(t);
        }
    }
    if anno_old::looks(d) {
        if let Ok(t) = anno_old::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = bash_arena::parse(d) {
        return Some(t);
    }
    if let Some(t) = warrior_kings::parse(d) {
        return Some(t);
    }
    if let Some(t) = bitser::parse(d) {
        return Some(t);
    }
    if let Some(t) = afterimage::parse(d) {
        return Some(t);
    }
    if let Some(t) = yuppie::parse(d) {
        return Some(t);
    }
    if let Some(t) = re6::parse(d) {
        return Some(t);
    }
    for read in [arrowhead::parse, disney_infinity::parse, hard_reset::parse, mercenaries2::parse, neverend::parse, earthlock::parse, amf3::parse] {
        if let Some(t) = read(d) {
            return Some(t);
        }
    }
    if let Some(t) = starcraft::parse(d) {
        return Some(t);
    }
    if let Some(t) = command_conquer::parse(d) {
        return Some(t);
    }
    if let Some(t) = warcraft2::parse(d) {
        return Some(t);
    }
    if let Some(t) = tropico3::parse(d) {
        return Some(t);
    }
    if let Some(t) = dragon_commander::parse(d) {
        return Some(t);
    }
    if let Some(t) = locomotion::parse(d) {
        return Some(t);
    }
    if let Some(t) = mirror_of_fate::parse(d) {
        return Some(t);
    }
    if let Some(t) = atelier_arland::parse(d) {
        return Some(t);
    }
    if let Some(t) = battle_chasers::parse(d) {
        return Some(t);
    }
    if let Some(t) = aeon_flux::parse(d) {
        return Some(t);
    }
    if let Some(t) = thirty_in_one::parse(d) {
        return Some(t);
    }
    if let Some(t) = lords_of_shadow2::parse(d) {
        return Some(t);
    }
    if let Some(t) = podracer::parse(d) {
        return Some(t);
    }
    if let Some(t) = small_pc::parse(d) {
        return Some(t);
    }
    for read in [ballance::parse, bookworm::parse, demons_souls_ps5::parse, empire_at_war::parse, marathon::parse, neighbours::parse, sacred1::parse, shadows_damned::parse, sonic_fan::parse, sots_pit::parse] {
        if let Some(t) = read(d) {
            return Some(t);
        }
    }
    if let Some(t) = apf::parse(d) {
        return Some(t);
    }
    if altar::looks(d) {
        if let Ok(t) = altar::parse(d) {
            return Some(t);
        }
    }
    if two_point::looks(d) {
        if let Ok(t) = two_point::parse(d) {
            return Some(t);
        }
    }
    if named_records::looks(d) {
        if let Ok(t) = named_records::parse(d) {
            return Some(t);
        }
    }
    if kena::looks(d) {
        if let Ok(t) = kena::parse(d) {
            return Some(t);
        }
    }
    if rise_of_industry::looks(d) {
        if let Ok(t) = rise_of_industry::parse(d) {
            return Some(t);
        }
    }
    if dead_island_2::looks(d) {
        if let Ok(t) = dead_island_2::parse(d) {
            return Some(t);
        }
    }
    if pacific_drive::looks(d) {
        if let Ok(t) = pacific_drive::parse(d) {
            return Some(t);
        }
    }
    if ori_wisps::looks(d) {
        if let Ok(t) = ori_wisps::parse(d) {
            return Some(t);
        }
    }
    if naheulbeuk::looks(d) {
        if let Ok(t) = naheulbeuk::parse(d) {
            return Some(t);
        }
    }
    if the_alters::looks(d) {
        if let Ok(t) = the_alters::parse(d) {
            return Some(t);
        }
    }
    if city_of_gangsters::looks(d) {
        if let Ok(t) = city_of_gangsters::parse(d) {
            return Some(t);
        }
    }
    if encased::looks(d) {
        if let Ok(t) = encased::parse(d) {
            return Some(t);
        }
    }
    if silent_hill_f::looks(d) {
        if let Ok(t) = silent_hill_f::parse(d) {
            return Some(t);
        }
    }
    if saloon_simulator::looks(d) {
        if let Ok(t) = saloon_simulator::parse(d) {
            return Some(t);
        }
    }
    if snow_plowing::looks(d) {
        if let Ok(t) = snow_plowing::parse(d) {
            return Some(t);
        }
    }
    if lost_ruins::looks(d) {
        if let Ok(t) = lost_ruins::parse(d) {
            return Some(t);
        }
    }
    if khazan::looks(d) {
        if let Ok(t) = khazan::parse(d) {
            return Some(t);
        }
    }
    if system_shock_2023::looks(d) {
        if let Ok(t) = system_shock_2023::parse(d) {
            return Some(t);
        }
    }
    if we_happy_few::looks(d) {
        if let Ok(t) = we_happy_few::parse(d) {
            return Some(t);
        }
    }
    if cronos::looks(d) {
        if let Ok(t) = cronos::parse(d) {
            return Some(t);
        }
    }
    if amnesia::looks(d) {
        if let Ok(t) = amnesia::parse(d) {
            return Some(t);
        }
    }
    if aliens_dark_descent::looks(d) {
        if let Ok(t) = aliens_dark_descent::parse(d) {
            return Some(t);
        }
    }
    if biomutant::looks(d) {
        if let Ok(t) = biomutant::parse(d) {
            return Some(t);
        }
    }
    if returnal::looks(d) {
        if let Ok(t) = returnal::parse(d) {
            return Some(t);
        }
    }
    if naughty_dog::looks(d) {
        if let Ok(t) = naughty_dog::parse(d) {
            return Some(t);
        }
    }
    if lotf::looks(d) {
        if let Ok(t) = lotf::parse(d) {
            return Some(t);
        }
    }
    if saints_row_2022::looks(d) {
        if let Ok(t) = saints_row_2022::parse(d) {
            return Some(t);
        }
    }
    if cry_binary::looks(d) {
        if let Ok(t) = cry_binary::parse(d) {
            return Some(t);
        }
    }
    if wrath::looks(d) {
        if let Ok(t) = wrath::parse(d) {
            return Some(t);
        }
    }
    if named_values::looks(d) {
        if let Ok(t) = named_values::parse(d) {
            return Some(t);
        }
    }
    if brutal_legend::looks(d) {
        if let Ok(t) = brutal_legend::parse(d) {
            return Some(t);
        }
    }
    if bards_tale::looks(d) {
        if let Ok(t) = bards_tale::parse(d) {
            return Some(t);
        }
    }
    if overlord::looks(d) {
        if let Ok(t) = overlord::parse(d) {
            return Some(t);
        }
    }
    if freedom_force::looks(d) {
        if let Ok(t) = freedom_force::parse(d) {
            return Some(t);
        }
    }
    if tropico4::looks(d) {
        if let Ok(t) = tropico4::parse(d) {
            return Some(t);
        }
    }
    if bof4::looks(d) {
        if let Ok(t) = bof4::parse(d) {
            return Some(t);
        }
    }
    if dungeonlords::looks(d) {
        if let Ok(t) = dungeonlords::parse(d) {
            return Some(t);
        }
    }
    if samurai4::looks(d) {
        if let Ok(t) = samurai4::parse(d) {
            return Some(t);
        }
    }
    if shining::looks(d) {
        if let Ok(t) = shining::parse(d) {
            return Some(t);
        }
    }
    if spellforce::looks(d) {
        if let Ok(t) = spellforce::parse(d) {
            return Some(t);
        }
    }
    if megadimension::looks(d) {
        if let Ok(t) = megadimension::parse(d) {
            return Some(t);
        }
    }
    if neptunia::looks(d) {
        if let Ok(t) = neptunia::parse(d) {
            return Some(t);
        }
    }
    if xenoverse2::looks(d) {
        if let Ok(t) = xenoverse2::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = ys_nacci::parse(d) {
        return Some(t);
    }
    if let Some(t) = digimon_cs::parse(d) {
        return Some(t);
    }
    if let Some(t) = re_remaster::parse(d) {
        return Some(t);
    }
    if ysf::looks(d) {
        if let Ok(t) = ysf::parse(d) {
            return Some(t);
        }
    }
    if galaxy::looks(d) {
        if let Ok(t) = galaxy::parse(d) {
            return Some(t);
        }
    }
    if melee::looks(d) {
        if let Ok(t) = melee::parse(d) {
            return Some(t);
        }
    }
    if twilight::looks(d) {
        if let Ok(t) = twilight::parse(d) {
            return Some(t);
        }
    }
    if windwaker::looks(d) {
        if let Ok(t) = windwaker::parse(d) {
            return Some(t);
        }
    }
    if luigi::looks(d) {
        if let Ok(t) = luigi::parse(d) {
            return Some(t);
        }
    }
    if sunshine::looks(d) {
        if let Ok(t) = sunshine::parse(d) {
            return Some(t);
        }
    }
    if epic_mickey::looks(d) {
        if let Ok(t) = epic_mickey::parse(d) {
            return Some(t);
        }
    }
    if star_fox_64::looks(d) {
        if let Ok(t) = star_fox_64::parse(d) {
            return Some(t);
        }
    }
    if guardian_of_light::looks(d) {
        if let Ok(t) = guardian_of_light::parse(d) {
            return Some(t);
        }
    }
    if mk64::looks(d) {
        if let Ok(t) = mk64::parse(d) {
            return Some(t);
        }
    }
    if goldeneye::looks(d) {
        if let Ok(t) = goldeneye::parse(d) {
            return Some(t);
        }
    }
    if banjokazooie::looks(d) {
        if let Ok(t) = banjokazooie::parse(d) {
            return Some(t);
        }
    }
    if donkeykong64::looks(d) {
        if let Ok(t) = donkeykong64::parse(d) {
            return Some(t);
        }
    }
    if banjotooie::looks(d) {
        if let Ok(t) = banjotooie::parse(d) {
            return Some(t);
        }
    }
    if papermario::looks(d) {
        if let Ok(t) = papermario::parse(d) {
            return Some(t);
        }
    }
    if majora::looks(d) {
        if let Ok(t) = majora::parse(d) {
            return Some(t);
        }
    }
    if zelda64::looks(d) {
        if let Ok(t) = zelda64::parse(d) {
            return Some(t);
        }
    }
    if smash64::looks(d) {
        if let Ok(t) = smash64::parse(d) {
            return Some(t);
        }
    }
    if fzerox::looks(d) {
        if let Ok(t) = fzerox::parse(d) {
            return Some(t);
        }
    }
    if goemon::looks1(d) {
        if let Ok(t) = goemon::parse1(d) {
            return Some(t);
        }
    }
    if goemon::looks2(d) {
        if let Ok(t) = goemon::parse2(d) {
            return Some(t);
        }
    }
    if gex64::looks(d) {
        if let Ok(t) = gex64::parse(d) {
            return Some(t);
        }
    }
    if alphaprotocol::looks(d) {
        if let Ok(t) = alphaprotocol::parse(d) {
            return Some(t);
        }
    }
    if wukong::looks(d) {
        if let Ok(t) = wukong::parse(d) {
            return Some(t);
        }
    }
    if isaac::looks(d) {
        if let Ok(t) = isaac::parse(d) {
            return Some(t);
        }
    }
    if saltsanc::looks(d) {
        if let Ok(t) = saltsanc::parse(d) {
            return Some(t);
        }
    }
    if lego_tss::looks(d) {
        if let Ok(t) = lego_tss::parse(d) {
            return Some(t);
        }
    }
    if lego_classic::looks(d) {
        if let Ok(t) = lego_classic::parse(d) {
            return Some(t);
        }
    }
    if borderlands1::looks(d) {
        if let Ok(t) = borderlands1::parse(d) {
            return Some(t);
        }
    }
    if evil_within::looks(d) {
        if let Ok(t) = evil_within::parse(d) {
            return Some(t);
        }
    }
    if wreckfest::looks(d) {
        if let Ok(t) = wreckfest::parse(d) {
            return Some(t);
        }
    }
    if genzero::looks(d) {
        if let Ok(t) = genzero::parse(d) {
            return Some(t);
        }
    }
    if nier_replicant::looks(d) {
        if let Ok(t) = nier_replicant::parse(d) {
            return Some(t);
        }
    }
    if dmc1::looks(d) {
        if let Ok(t) = dmc1::parse(d) {
            return Some(t);
        }
    }
    if ys8::looks(d) {
        if let Ok(t) = ys8::parse(d) {
            return Some(t);
        }
    }
    if gothic::looks(d) {
        if let Ok(t) = gothic::parse(d) {
            return Some(t);
        }
    }
    if saofb::looks(d) {
        if let Ok(t) = saofb::parse(d) {
            return Some(t);
        }
    }
    if sopffo::looks(d) {
        if let Ok(t) = sopffo::parse(d) {
            return Some(t);
        }
    }
    if som2018::looks(d) {
        if let Ok(t) = som2018::parse(d) {
            return Some(t);
        }
    }
    if ff3_3d::looks(d) {
        if let Ok(t) = ff3_3d::parse(d) {
            return Some(t);
        }
    }
    if ff4ay::looks(d) {
        if let Ok(t) = ff4ay::parse(d) {
            return Some(t);
        }
    }
    if lastremnant::looks(d) {
        if let Ok(t) = lastremnant::parse(d) {
            return Some(t);
        }
    }
    if chronicon::looks(d) {
        if let Ok(t) = chronicon::parse(d) {
            return Some(t);
        }
    }
    if ftl::looks(d) {
        if let Ok(t) = ftl::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = ftl_profile::parse(d) {
        return Some(t);
    }
    if sow::looks(d) {
        if let Ok(t) = sow::parse(d) {
            return Some(t);
        }
    }
    if xenoverse1::looks(d) {
        if let Ok(t) = xenoverse1::parse(d) {
            return Some(t);
        }
    }
    if dq11::looks(d) {
        if let Ok(t) = dq11::parse(d) {
            return Some(t);
        }
    }
    if koei::looks(d) {
        if let Ok(t) = koei::parse(d) {
            return Some(t);
        }
    }
    if ori::looks(d) {
        if let Ok(t) = ori::parse(d) {
            return Some(t);
        }
    }
    if forest::looks(d) {
        if let Ok(t) = forest::parse(d) {
            return Some(t);
        }
    }
    if angler::looks(d) {
        if let Ok(t) = angler::parse(d) {
            return Some(t);
        }
    }
    if adf_pop::looks(d) {
        if let Ok(t) = adf_pop::parse(d) {
            return Some(t);
        }
    }
    if adf::looks(d) {
        if let Ok(t) = adf::parse(d) {
            return Some(t);
        }
    }
    if jwe::looks(d) {
        if let Ok(t) = jwe::parse(d) {
            return Some(t);
        }
    }
    if astlibra::looks(d) {
        if let Ok(t) = astlibra::parse(d) {
            return Some(t);
        }
    }
    if astlibra::looks_older(d) {
        if let Ok(t) = astlibra::parse_older(d) {
            return Some(t);
        }
    }
    if cave_story::looks(d) {
        if let Ok(t) = cave_story::parse(d) {
            return Some(t);
        }
    }
    if sonic_mania::looks(d) {
        if let Ok(t) = sonic_mania::parse(d) {
            return Some(t);
        }
    }
    if ff12::looks(d) {
        if let Ok(t) = ff12::parse(d) {
            return Some(t);
        }
    }
    if ff13::looks(d) {
        if let Ok(t) = ff13::parse(d) {
            return Some(t);
        }
    }
    if p5r::looks(d) {
        if let Ok(t) = p5r::parse(d) {
            return Some(t);
        }
    }
    if dead_rising::looks_dr1(d) {
        if let Ok(t) = dead_rising::parse_dr1(d) {
            return Some(t);
        }
    }
    if dead_rising::looks_dr2(d) {
        if let Ok(t) = dead_rising::parse_dr2(d) {
            return Some(t);
        }
    }
    if dead_rising::looks_otr(d) {
        if let Ok(t) = dead_rising::parse_otr(d) {
            return Some(t);
        }
    }
    if ffx2::looks_ffx(d) {
        if let Ok(t) = ffx2::parse_ffx(d) {
            return Some(t);
        }
    }
    if ffx2::looks(d) {
        if let Ok(t) = ffx2::parse(d) {
            return Some(t);
        }
    }
    if let Ok(t) = bsinfinite::parse(d) {
        return Some(t);
    }
    if let Ok(t) = dishonored1::parse(d) {
        return Some(t);
    }
    if let Ok(t) = trails::parse(d) {
        return Some(t);
    }
    if rf4s::looks(d) {
        if let Ok(t) = rf4s::parse(d) {
            return Some(t);
        }
    }
    if kh3::looks(d) {
        if let Ok(t) = kh3::parse(d) {
            return Some(t);
        }
    }
    if p4ps2::looks(d) {
        if let Ok(t) = p4ps2::parse(d) {
            return Some(t);
        }
    }
    if p4g::looks(d) {
        if let Ok(t) = p4g::parse(d) {
            return Some(t);
        }
    }
    if forspoken::looks(d) {
        if let Ok(t) = forspoken::parse(d) {
            return Some(t);
        }
    }
    if ao::looks(d) {
        if let Ok(t) = ao::parse(d) {
            return Some(t);
        }
    }
    if p3ps2::looks(d) {
        if let Ok(t) = p3ps2::parse(d) {
            return Some(t);
        }
    }
    if p3p::looks(d) {
        if let Ok(t) = p3p::parse(d) {
            return Some(t);
        }
    }
    if kenshi::looks(d) {
        if let Ok(t) = kenshi::parse(d) {
            return Some(t);
        }
    }
    if kenshi::looks_platoon(d) {
        if let Ok(t) = kenshi::parse_platoon(d) {
            return Some(t);
        }
    }
    if witcher3::looks(d) {
        if let Ok(t) = witcher3::parse(d) {
            return Some(t);
        }
    }
    if dl1::looks(d) {
        if let Ok(t) = dl1::parse(d) {
            return Some(t);
        }
    }
    if sgd::looks(d) {
        if let Ok(t) = sgd::parse(d) {
            return Some(t);
        }
    }
    if ff9::looks_ps(d) {
        if let Ok(t) = ff9::parse_ps(d) {
            return Some(t);
        }
    }
    if ff9_memoria::looks(d) {
        if let Ok(t) = ff9_memoria::parse(d) {
            return Some(t);
        }
    }
    if ff9::looks(d) {
        if let Ok(t) = ff9::parse(d) {
            return Some(t);
        }
    }
    if ff7r::looks(d) {
        if let Ok(t) = ff7r::parse(d) {
            return Some(t);
        }
    }
    if ff7::looks(d) || ff7::looks_ps(d) {
        if let Ok(t) = ff7::parse(d) {
            return Some(t);
        }
    }
    if grimdawn::looks(d) {
        if let Ok(t) = grimdawn::parse(d) {
            return Some(t);
        }
    }
    if titanquest::looks(d) {
        if let Ok(t) = titanquest::parse(d) {
            return Some(t);
        }
    }
    if torchlight1::looks(d) {
        if let Ok(t) = torchlight1::parse(d) {
            return Some(t);
        }
    }
    if torchlight2::looks(d) {
        if let Ok(t) = torchlight2::parse(d) {
            return Some(t);
        }
    }
    if ff16::looks_save(d) {
        if let Ok(t) = ff16::parse_save(d) {
            return Some(t);
        }
    }
    if nier::looks(d) {
        if let Ok(t) = nier::parse(d) {
            return Some(t);
        }
    }
    if jedi::looks(d) {
        if let Ok(t) = jedi::parse(d) {
            return Some(t);
        }
    }
    if wd2::looks(d) {
        if let Ok(t) = wd2::parse(d) {
            return Some(t);
        }
    }
    if serious_sam2::looks(d) {
        if let Ok(t) = serious_sam2::parse(d) {
            return Some(t);
        }
    }
    if danganronpa::looks(d) {
        if let Ok(t) = danganronpa::parse(d) {
            return Some(t);
        }
    }
    if danganronpa::looks_v3(d) {
        if let Ok(t) = danganronpa::parse_v3(d) {
            return Some(t);
        }
    }
    if cthulhu_2018::looks(d) {
        if let Ok(t) = cthulhu_2018::parse(d) {
            return Some(t);
        }
    }
    if code_vein::looks(d) {
        if let Ok(t) = code_vein::parse(d) {
            return Some(t);
        }
    }
    if sr4::is_gat(d) {
        if let Ok(t) = sr4::parse_gat(d) {
            return Some(t);
        }
    }
    if sr4::looks(d) {
        if let Ok(t) = sr4::parse(d) {
            return Some(t);
        }
    }
    if sr3::looks(d) {
        if let Ok(t) = sr3::parse(d) {
            return Some(t);
        }
    }
    if tov::looks(d) {
        if let Ok(t) = tov::parse(d) {
            return Some(t);
        }
    }
    if arkhamcity::looks(d) {
        if let Ok(t) = arkhamcity::parse(d) {
            return Some(t);
        }
    }
    if arkham_origins::looks(d) {
        if let Ok(t) = arkham_origins::parse(d) {
            return Some(t);
        }
    }
    if let Some(t) = detroit::parse(d).or_else(|| melvor2::parse(d)).or_else(|| dragonwilds::decode(d)) {
        return Some(t);
    }
    if gtade::looks(d) {
        if let Some(t) = gtade::parse(d) {
            return Some(t);
        }
    }
    if gtasa::looks(d) {
        if let Ok(t) = gtasa::parse(d) {
            return Some(t);
        }
    }
    if gta4::looks(d) {
        if let Ok(t) = gta4::parse(d) {
            return Some(t);
        }
    }
    if gtastories::looks(d) {
        if let Ok(t) = gtastories::parse(d) {
            return Some(t);
        }
    }
    if gta3::looks(d) {
        if let Ok(t) = gta3::parse(d) {
            return Some(t);
        }
    }
    if tos::looks(d) {
        if let Ok(t) = tos::parse(d) {
            return Some(t);
        }
    }
    if pvz::looks(d) {
        if let Ok(t) = pvz::parse(d) {
            return Some(t);
        }
    }
    if sims4::looks(d) {
        if let Ok(t) = sims4::parse(d) {
            return Some(t);
        }
    }
    if sims3::looks(d) {
        if let Ok(t) = sims3::parse(d) {
            return Some(t);
        }
    }
    if sims2::looks(d) {
        if let Ok(t) = sims2::parse(d) {
            return Some(t);
        }
    }
    if sims1::looks(d) {
        if let Ok(t) = sims1::parse(d) {
            return Some(t);
        }
    }
    if fos::looks(d) {
        if let Ok(t) = fos::parse(d) {
            return Some(t);
        }
    }
    if fallout12::looks(d) {
        if let Ok(t) = fallout12::parse(d) {
            return Some(t);
        }
    }
    if deusex_ps2::looks(d) {
        if let Ok(t) = deusex_ps2::parse(d) {
            return Some(t);
        }
    }
    if deusex::looks(d) {
        if let Ok(t) = deusex::parse(d) {
            return Some(t);
        }
    }
    if half_life::looks(d) {
        if let Ok(t) = half_life::parse(d) {
            return Some(t);
        }
    }
    if d2s::looks(d) {
        if let Ok(t) = d2s::parse(d) {
            return Some(t);
        }
    }
    if d2i::looks(d) {
        if let Ok(t) = d2i::parse(d) {
            return Some(t);
        }
    }
    if infinity::looks(d) {
        if let Ok(t) = infinity::parse(d) {
            return Some(t);
        }
    }
    if dragonage::looks(d) {
        if let Ok(t) = dragonage::parse(d) {
            return Some(t);
        }
    }
    if greedfall::looks(d) {
        if let Ok(t) = greedfall::parse(d) {
            return Some(t);
        }
    }
    if civ5::looks(d) {
        if let Ok(t) = civ5::parse(d) {
            return Some(t);
        }
    }
    if civ6::looks(d) {
        if let Ok(t) = civ6::parse(d) {
            return Some(t);
        }
    }
    if atomic_heart::stream_looks(d) {
        if let Ok(t) = atomic_heart::parse(d) {
            return Some(t);
        }
    }
    if sn2::looks(d) {
        if let Ok(t) = sn2::parse(d) {
            return Some(t);
        }
    }
    if xcom2::looks(d) {
        if let Ok(t) = xcom2::parse(d) {
            return Some(t);
        }
    }
    if xcom_eu::looks(d) {
        if let Ok(t) = xcom_eu::parse(d) {
            return Some(t);
        }
    }
    if me1::looks(d) {
        if let Ok(t) = me1::parse(d) {
            return Some(t);
        }
    }
    if me1le::looks(d) {
        if let Ok(t) = me1le::parse(d) {
            return Some(t);
        }
    }
    if masseffect::looks(d) {
        if let Ok(t) = masseffect::parse(d) {
            return Some(t);
        }
    }
    if fromsoft::detect(d).is_some() {
        if let Ok(t) = fromsoft::parse(d) {
            return Some(t);
        }
    }
    if ds2_world::looks(d) {
        if let Ok(t) = ds2_world::parse(d) {
            return Some(t);
        }
    }
    if cairn::looks(d) {
        if let Ok(t) = cairn::parse(d) {
            return Some(t);
        }
    }
    if terraria::looks(d) {
        if let Ok(t) = terraria::parse(d) {
            return Some(t);
        }
    }
    if terraria_world::looks(d) {
        if let Ok(t) = terraria_world::parse(d) {
            return Some(t);
        }
    }
    if oni::looks(d) {
        if let Ok(t) = oni::parse(d) {
            return Some(t);
        }
    }
    if wasteland3::looks(d) {
        if let Ok(t) = wasteland3::parse(d) {
            return Some(t);
        }
    }
    if subnautica::looks(d) {
        if let Ok(t) = subnautica::parse(d) {
            return Some(t);
        }
    }
    if ark::looks(d) {
        if let Ok(t) = ark::parse(d) {
            return Some(t);
        }
    }
    if astroneer::looks(d) {
        if let Ok(t) = astroneer::parse(d) {
            return Some(t);
        }
    }
    if dyson_sphere::looks(d) {
        if let Ok(t) = dyson_sphere::parse(d) {
            return Some(t);
        }
    }
    if enshrouded::looks(d) {
        if let Ok(t) = enshrouded::parse(d) {
            return Some(t);
        }
    }
    if valheim::looks(d) {
        if let Ok(t) = valheim::parse(d) {
            return Some(t);
        }
    }
    if rimworld::looks(d) {
        if let Ok(t) = rimworld::parse(d) {
            return Some(t);
        }
    }
    if pdx::looks(d) {
        if let Ok(t) = pdx::parse(d) {
            return Some(t);
        }
    }
    if borderlands::looks(d) {
        if let Ok(t) = borderlands::parse(d) {
            return Some(t);
        }
    }
    if mgsv::looks(d) {
        if let Ok(t) = mgsv::parse(d) {
            return Some(t);
        }
    }
    if ground_zeroes::looks(d) {
        if let Ok(t) = ground_zeroes::parse(d) {
            return Some(t);
        }
    }
    if totalwar::looks(d) {
        if let Ok(t) = totalwar::parse(d) {
            return Some(t);
        }
    }
    if borderlands3::looks(d) {
        if let Ok(t) = borderlands3::parse(d) {
            return Some(t);
        }
    }
    if darkest::looks(d) {
        if let Ok(t) = darkest::parse(d) {
            return Some(t);
        }
    }
    if epic_mickey_rebrushed::looks(d) {
        if let Ok(t) = epic_mickey_rebrushed::parse(d) {
            return Some(t);
        }
    }
    if octopath::looks(d) {
        if let Ok(t) = octopath::parse(d) {
            return Some(t);
        }
    }
    if p3r::looks(d) {
        if let Ok(t) = p3r::parse(d) {
            return Some(t);
        }
    }
    if midnight_suns::looks(d) {
        if let Ok(t) = midnight_suns::parse(d) {
            return Some(t);
        }
    }
    if gears_tactics::looks(d) {
        if let Ok(t) = gears_tactics::parse(d) {
            return Some(t);
        }
    }
    if zero_company::looks(d) {
        if let Ok(t) = zero_company::parse(d) {
            return Some(t);
        }
    }
    if rama::looks(d) {
        if let Ok(t) = rama::parse(d) {
            return Some(t);
        }
    }
    if the_ascent::looks(d) {
        if let Ok(t) = the_ascent::parse(d) {
            return Some(t);
        }
    }
    if mafia_toc::looks(d) {
        if let Some(t) = mafia_toc::parse(d) {
            return Some(t);
        }
    }
    if samson::looks(d) {
        if let Ok(t) = samson::parse(d) {
            return Some(t);
        }
    }
    if triangle::looks(d) {
        if let Ok(t) = triangle::parse(d) {
            return Some(t);
        }
    }
    if tc_savepoint::looks(d) {
        if let Ok(t) = tc_savepoint::parse(d) {
            return Some(t);
        }
    }
    if d.starts_with(b"GVAS") {
        let mut t = gvas::parse(d).ok()?;
        if ttgames::is_lego(&t.view) {
            t.kind_name = ttgames::KIND.into();
        } else if t.view.pointer("/Player/currentMoney").is_some() && t.view.pointer("/unitParameterList").is_some() && t.view.pointer("/visionList").is_some() {
            t.kind_name = ffr::KIND.into();
        }
        expedition33::offer(&mut t, d);
        return Some(t);
    }
    if d.starts_with(gvas::MILESTONE) {
        if let Ok(t) = gvas::parse_milestone(d) {
            return Some(t);
        }
    }
    if d.starts_with(&[1, 0, 0, 0]) || gvas::starts_with_property(d) {
        if let Ok(t) = gvas::parse_bare(d) {
            return Some(t);
        }
    }
    if let Ok(t) = gvas::parse_headed(d) {
        return Some(t);
    }
    if let Ok(t) = gvas::parse_multi_save(d) {
        return Some(t);
    }
    if autostrong::is_plain(d) {
        if let Ok(t) = ree::parse_at(d, 0x20) {
            return Some(t);
        }
    }
    if ree::is_plain_dsss(d) {
        if let Ok(t) = ree::parse_at(d, ree::PLAIN_DSSS_HEADER) {
            return Some(t);
        }
    }
    if ree::looks(d) {
        if let Ok(t) = ree::parse(d) {
            return Some(t);
        }
    }
    if lcf::looks(d) {
        if let Ok(t) = lcf::parse(d) {
            return Some(t);
        }
    }
    if d.starts_with(&[4, 8]) {
        if let Ok(t) = marshal::parse(d) {
            return Some(t);
        }
    }
    if numenera::looks(d) {
        if let Ok(t) = numenera::parse(d) {
            return Some(t);
        }
    }
    if pillars::looks(d) {
        if let Ok(t) = pillars::parse(d) {
            return Some(t);
        }
    }
    if nrbf::looks(d) {
        if let Ok(t) = narita_boy::parse(d) {
            return Some(t);
        }
        if let Ok(t) = nrbf::parse(d) {
            // GRIME keeps what the player has in one text.
            return Some(monster_sanctuary::offer(deaths_door::offer(tabs::offer(t))).open_texts([("/playerDataJson".to_string(), None)]));
        }
    }
    if let Ok(t) = nbt::parse(d) {
        return Some(t);
    }
    if bsonf::looks(d) {
        if let Ok(t) = bsonf::parse(d) {
            return Some(t);
        }
    }
    if godot_res::looks(d) {
        return godot_res::parse(d).ok();
    }
    None
}

/// Saves that need the files beside them, found from `path`: BioWare Aurora (KOTOR 1 and 2,
/// Neverwinter Nights; KOTOR's savenfo.res names the module the player is in), WOLF RPG Editor and
/// 7 Days to Die (the world's item list).
pub fn parse_aurora(d: &[u8], path: Option<&std::path::Path>) -> Option<TreeDoc> {
    if wolf::looks(d) {
        return wolf::parse(d, path).ok();
    }
    if kotor::looks(d) {
        return kotor::parse(d, path).ok();
    }
    if nwn::looks(d) {
        return nwn::parse(d, path).ok();
    }
    if sdtd::looks(d) {
        return sdtd::parse(d, path).ok();
    }
    if xcomdat::looks(d, path) {
        return xcomdat::parse(d, path).ok();
    }
    None
}

/// Binary formats without a signature: only tried on data that isn't text, and each
/// one must decode the whole input exactly.
pub fn parse_binary_late(d: &[u8]) -> Option<TreeDoc> {
    if d.len() > 2 && (1..=16).contains(&d[0]) && b"T-01NS".contains(&d[1]) {
        if let Ok(t) = luabins::parse(d) {
            return Some(t);
        }
    }
    if ninesols::looks(d) {
        if let Ok(t) = ninesols::parse(d) {
            return Some(t);
        }
    }
    godot::parse(d).ok().or_else(|| msgpack::parse(d).ok()).or_else(|| cbor::parse(d).ok())
}

/// Is this a JSON save that one of the readers below names and checks?
pub fn is_json_game(text: &str) -> bool {
    suikoden::looks(text) || vampire_crawlers::looks(text) || signalis::looks(text) || infraspace::looks(text)
}

/// A JSON save with a reader of its own. Any other JSON is shown as it is.
pub fn parse_json_game(text: &str) -> Option<TreeDoc> {
    match text {
        t if suikoden::looks(t) => suikoden::parse(t),
        t if vampire_crawlers::looks(t) => vampire_crawlers::parse(t),
        t if signalis::looks(t) => signalis::parse(t),
        t if infraspace::looks(t) => infraspace::parse(t),
        _ => None,
    }
}

/// Text formats. Ambiguous ones (YAML, TOML) are only trusted by file extension.
pub fn parse_text(text: &str, ext: &str) -> Option<TreeDoc> {
    // First, since these are up to 150 MB and every other check would read them through.
    if x4::looks(text) {
        if let Ok(doc) = x4::parse(text) {
            return Some(doc);
        }
    }
    if let Some(doc) = gamemaker::parse(text).or_else(|| kirikiri::parse(text)).or_else(|| adventure_creator::parse(text)) {
        return Some(doc);
    }
    if openxcom::looks(text) {
        if let Ok(doc) = openxcom::parse(text) {
            return Some(doc);
        }
    }
    if roadhog::looks(text.as_bytes()) {
        if let Ok(doc) = roadhog::parse(text.as_bytes()) {
            return Some(doc);
        }
    }
    if necesse::looks(text.as_bytes()) {
        if let Ok(doc) = necesse::parse(text.as_bytes()) {
            return Some(doc);
        }
    }
    if obsidian::looks(text) {
        if let Ok(doc) = obsidian::parse(text) {
            return Some(doc);
        }
    }
    if let Some(doc) = undertale::parse(text) {
        return Some(doc);
    }
    if let Some(doc) = es3::parse(text) {
        return Some(doc);
    }
    if tunic::looks(text) {
        if let Ok(doc) = tunic::parse(text) {
            return Some(doc);
        }
    }
    if sii::looks(text) {
        if let Ok(doc) = sii::parse(text) {
            return Some(doc);
        }
    }
    let t = text.trim_start();
    if mechanicus::looks(text) {
        if let Ok(doc) = mechanicus::parse(text) {
            return Some(doc);
        }
    }
    if planet_crafter::looks(text) {
        if let Ok(doc) = planet_crafter::parse(text) {
            return Some(doc);
        }
    }
    if prison::looks(text) {
        if let Ok(doc) = prison::parse(text) {
            return Some(doc);
        }
    }
    if ksp::looks(text) {
        if let Ok(doc) = ksp::parse(text) {
            return Some(doc);
        }
    }
    if moai::looks(t) {
        if let Ok(doc) = moai::parse(text) {
            return Some(doc);
        }
    }
    if lua::looks_dst_session(t) {
        if let Ok(doc) = lua::parse_dst_session(text) {
            return Some(doc);
        }
    }
    if lua::looks_objects(text) {
        if let Ok(doc) = lua::parse_objects(text) {
            return Some(doc);
        }
    }
    if lua::looks(t) {
        if let Ok(doc) = lua::parse(text) {
            return Some(doc);
        }
    }
    if t.starts_with("<save><version>") {
        if let Ok(doc) = wasteland2::parse(text) {
            return Some(doc);
        }
    }
    if t.starts_with("<?xml") && t.get(..400).is_some_and(|h| h.contains("type=\"sSave::saveDataAllDA\"")) {
        return xml::parse_named(text, "Dragon's Dogma: Dark Arisen save").ok();
    }
    // Noita's player.xml: every nested `Entity` is a list even when it holds one (a lone quick-slot item or a one-spell wand), so the screen's pointers stay the same.
    if t.starts_with("<Entity") && t.get(..400).is_some_and(|h| h.contains("name=\"DEBUG_NAME:player\"")) {
        if let Ok(doc) = xml::parse_with(text, text.as_bytes(), &["Entity"]) {
            return Some(doc);
        }
    }
    // Door Kickers 2's roster.xml: squads and troopers are lists even when there is only one, so the screen shows them all.
    if t.starts_with("<Roster ") && t.contains("<Squad ") {
        if let Ok(doc) = xml::parse_with(text, text.as_bytes(), &["Squad", "Trooper"]) {
            return Some(doc);
        }
    }
    if penumbra::looks(t) {
        if let Ok(doc) = penumbra::parse(text) {
            return Some(doc);
        }
    }
    if t.starts_with("<SaveGame>") && t.get(..300).is_some_and(|h| h.contains("type=\"cLuxSaveGame_SaveData\"")) {
        return xml::parse_named(text, "Amnesia save").ok();
    }
    if t.starts_with('<') {
        if geometrydash::looks(t) {
            if let Ok(doc) = geometrydash::parse(text) {
                return Some(doc);
            }
        }
        if timespinner::looks(t) {
            if let Ok(doc) = timespinner::parse(text) {
                return Some(doc);
            }
        }
        if t.contains("<plist") {
            if let Ok(doc) = plistf::parse(text.as_bytes()) {
                return Some(doc);
            }
        }
        return match xml::parse(text) {
            Ok(doc) => Some(doc),
            Err(_) => None,
        };
    }
    if bl4::looks(t) {
        if let Ok(doc) = bl4::parse(text) {
            return Some(doc);
        }
    }
    match ext {
        "yaml" | "yml" => return yaml::parse(text).ok(),
        "toml" => return tomlf::parse(text).ok(),
        _ => {}
    }
    if let Some(doc) = godot_text::parse(text) {
        return Some(doc);
    }
    if t.starts_with(['{', '[', '/']) {
        if let Some(doc) = laxjson::parse(text) {
            return Some(doc);
        }
    }
    ini::parse(text, ext).ok().or_else(|| keyvalues::parse(text))
}

/// Windows-1252 byte to character (older Paradox and Bethesda text).
pub(crate) fn bethesda_cp1252(b: u8) -> char {
    bethesda::cp1252(b)
}

/// Text in the player's Windows code page: UTF-8, Windows-1251 for Cyrillic, else Windows-1252.
pub(crate) fn bethesda_legacy_text(b: &[u8]) -> String {
    bethesda::legacy_text(b)
}

/// Character to Windows-1252 byte, if it has one.
pub(crate) fn bethesda_cp1252_encode(c: char) -> Option<u8> {
    if (c as u32) < 0x80 || (0xA0..=0xFF).contains(&(c as u32)) {
        return Some(c as u32 as u8);
    }
    (0x80..=0x9Fu8).find(|&b| bethesda::cp1252(b) == c)
}

/// The most bytes `packed` packed bytes can hold, with room to spare: LZ4 and LZO give at most
/// a few hundred bytes for one. A larger plain size in a header is damage, and making room for
/// it could ask for gigabytes, which stops the program.
pub(crate) fn plain_limit(packed: usize) -> usize {
    packed.saturating_mul(1024).saturating_add(1 << 20)
}

/// Unpacks one LZ4 block that says it holds `size` bytes.
pub(crate) fn lz4_block(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    if size > plain_limit(packed.len()) {
        return None;
    }
    lz4_flex::block::decompress(packed, size).ok()
}

pub(crate) use sums::{adler32, crc16_arc, crc16_ccitt, crc32, crc32_bzip2, crc32_msb, crc32_raw, crc32c};

/// Where `needle` first appears in `hay`: `hay.windows(needle.len()).position(|w| w == needle)`, but faster.
pub(crate) fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    assert!(!needle.is_empty(), "nothing to search for");
    memchr::memmem::find(hay, needle)
}

#[cfg(test)]
mod helper_tests {
    /// A header naming a plain size the packed data can't hold is refused before room for it is
    /// made (running out of memory there would stop the program).
    #[test]
    fn impossible_unpacked_sizes_are_refused() {
        let plain = vec![7u8; 3_000_000];
        let packed = lz4_flex::block::compress(&plain);
        assert_eq!(super::lz4_block(&packed, plain.len()).as_deref(), Some(&plain[..]));
        assert!(super::lz4_block(&packed[..100], u32::MAX as usize).is_none());
        assert!(super::lz4_block(&packed, usize::MAX).is_none());
        assert_eq!(super::plain_limit(usize::MAX), usize::MAX);
    }

    #[test]
    fn find_bytes_matches_windows() {
        let hay: Vec<u8> = (0..3000u32).map(|i| b"abcab\0zabq"[(i.wrapping_mul(2_654_435_761) >> 20) as usize % 10]).collect();
        for needle in [&b"a"[..], b"ab", b"abc", b"zab\0", b"cabab", b"abcabc", b"\0\0\0", b"q", b"bz", b"qq", b"x"] {
            for from in [0, 1, 7, 8, 9, 2990, 2995, 2999, 3000] {
                let h = &hay[from..];
                assert_eq!(super::find_bytes(h, needle), h.windows(needle.len()).position(|w| w == needle), "{needle:?} from {from}");
            }
        }
        assert_eq!(super::find_bytes(b"xxxxxxxxxxxxxxxxxxxxxxxxxxxab", b"ab"), Some(27));
    }
}
