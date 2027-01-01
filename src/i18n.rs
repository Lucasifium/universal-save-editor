//! Interface translations.
//!
//! Text in the program is written in English and passed through `tr`, which looks it up in
//! the chosen language's catalog (`src/i18n/<code>.txt`) and falls back to the English text
//! when there is no translation. Game names and value names stay as they are; the texts of game screens are translated.
//!
//! Catalog format: an English line, then a line starting with "= " holding its translation,
//! then a blank line. "\n" stands for a line break. Lines starting with "#" are comments.
//! `{0}`, `{1}`… in a text are filled in by `trf`, in whatever order the translation needs.
//!
//! build.rs packs the catalogs (see `pack_catalogs` there): one list of text ids for all of them,
//! and each language's translations in that order, compressed. A language is unpacked the first
//! time it is used.

use std::collections::HashMap;
use std::sync::OnceLock;

#[cfg_attr(not(test), allow(dead_code))]
pub mod pack;

mod counts;
use counts::ONE;

/// The id (`pack::text_id`) of every English text, eight bytes each.
static TEXT_IDS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/i18n_ids.bin"));

pub struct Lang {
    /// BCP 47 code ("de", "pt-BR").
    pub code: &'static str,
    /// The language's own name for itself.
    pub name: &'static str,
    /// Needs the Japanese/Chinese/Korean fonts.
    pub cjk: bool,
    /// The translations, one a line in the order of `TEXT_IDS`, packed (.lzma).
    packed: &'static [u8],
    /// The catalog as written, for the tests that check it.
    #[cfg(test)]
    catalog: &'static str,
}

macro_rules! lang {
    ($code:literal, $name:literal, $cjk:literal) => {
        Lang {
            code: $code,
            name: $name,
            cjk: $cjk,
            packed: include_bytes!(concat!(env!("OUT_DIR"), "/i18n_", $code, ".lzma")),
            #[cfg(test)]
            catalog: include_str!(concat!("i18n/", $code, ".txt")),
        }
    };
}

pub const LANGS: &[Lang] = &[
    Lang {
        code: "en",
        name: "English",
        cjk: false,
        packed: &[],
        #[cfg(test)]
        catalog: "",
    },
    lang!("de", "Deutsch", false),
    lang!("es", "Español", false),
    lang!("fr", "Français", false),
    lang!("pt-BR", "Português (Brasil)", false),
    lang!("ja", "日本語", true),
    lang!("zh-CN", "简体中文", true),
    lang!("zh-TW", "繁體中文", true),
    lang!("ko", "한국어", true),
    lang!("it", "Italiano", false),
    lang!("pl", "Polski", false),
    lang!("tr", "Türkçe", false),
    lang!("ru", "Русский", false),
];

/// The language in use, as an index in `LANGS`.
#[cfg(not(test))]
mod chosen {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CURRENT: AtomicUsize = AtomicUsize::new(0);
    pub fn get() -> usize {
        CURRENT.load(Ordering::Relaxed)
    }
    pub fn set(i: usize) {
        CURRENT.store(i, Ordering::Relaxed);
    }
}

/// Every test runs on its own thread and has its own language there, so tests that switch it
/// don't have to wait for each other.
#[cfg(test)]
mod chosen {
    thread_local!(static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    pub fn get() -> usize {
        CURRENT.get()
    }
    pub fn set(i: usize) {
        CURRENT.set(i);
    }
}

/// Not needed since each test has its own language; here for tests that still take it.
#[cfg(test)]
pub static LANG_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The translations of language `i` by text id, unpacked the first time that language is used
/// (only the language in use, not all of them).
fn table(i: usize) -> Option<&'static HashMap<u64, &'static str>> {
    Some(&unpacked(i)?.by_id)
}

struct Unpacked {
    by_id: HashMap<u64, &'static str>,
    /// Where the translations are in memory.
    at: std::ops::Range<usize>,
}

fn unpacked(i: usize) -> Option<&'static Unpacked> {
    static T: OnceLock<Vec<OnceLock<Unpacked>>> = OnceLock::new();
    let all = T.get_or_init(|| LANGS.iter().map(|_| OnceLock::new()).collect());
    Some(all.get(i)?.get_or_init(|| unpack(LANGS[i].packed)))
}

fn unpack(packed: &[u8]) -> Unpacked {
    let text = crate::packed_text::unpack(packed);
    let ids = TEXT_IDS.chunks_exact(8).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]));
    // An empty line is a text that isn't in this catalog.
    let by_id = ids.zip(text.split('\n')).filter(|(_, t)| !t.is_empty()).collect();
    let start = text.as_ptr() as usize;
    Unpacked { by_id, at: start..start + text.len() }
}

/// (English, translation) pairs of a catalog, in file order.
#[cfg(test)]
pub fn parse(text: &'static str) -> Vec<(String, &'static str)> {
    use std::borrow::Cow;
    pack::parse(text).into_iter().map(|(k, t)| (k, match t { Cow::Borrowed(t) => t, Cow::Owned(t) => &*t.leak() })).collect()
}

/// The language in use.
pub fn current() -> &'static Lang {
    &LANGS[chosen::get().min(LANGS.len() - 1)]
}

/// Index of the language in use in `LANGS`.
pub fn current_index() -> usize {
    chosen::get().min(LANGS.len() - 1)
}

/// Picks the language by code (`None`: the system's language, when there is a catalog for it).
pub fn set(code: Option<&str>) {
    let want = code.map(str::to_string).or_else(system_language);
    let i = want.as_deref().and_then(find).unwrap_or(0);
    chosen::set(i);
}

/// The catalog matching a locale such as "de-AT", "pt_BR.UTF-8" or "zh-Hans-CN".
pub fn find(locale: &str) -> Option<usize> {
    let l = locale.split('.').next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    if let Some(i) = LANGS.iter().position(|x| x.code.to_ascii_lowercase() == l) {
        return Some(i);
    }
    let base = l.split('-').next().unwrap_or("");
    // Traditional Chinese (Taiwan, Hong Kong, Macau, or an explicit Hant script) has its own catalog.
    if base == "zh" && !l.contains("hans") && (l.contains("hant") || l.ends_with("-tw") || l.ends_with("-hk") || l.ends_with("-mo")) {
        return LANGS.iter().position(|x| x.code == "zh-TW");
    }
    LANGS.iter().position(|x| x.code.split('-').next() == Some(base))
}

fn system_language() -> Option<String> {
    if let Ok(v) = std::env::var("SAVE_EDITOR_LANG") {
        return Some(v);
    }
    sys_locale::get_locale()
}

/// `tr` for text that is not a literal (the texts of the data-driven game screens): translated
/// when the catalog has it, as written otherwise. A text that `tr` already translated stays as it
/// is: German "Held" (Hero) is also an English text of the program, and came out as "In Besitz".
pub fn tr_any(s: &str) -> &str {
    let i = chosen::get();
    if i == 0 {
        return s;
    }
    let Some(t) = unpacked(i) else { return s };
    if t.at.contains(&(s.as_ptr() as usize)) {
        return s;
    }
    t.by_id.get(&pack::text_id(s)).copied().unwrap_or(s)
}

/// Whether the catalog of the language in use has `s`, be it a text that stays the same there.
pub fn known(s: &str) -> bool {
    table(chosen::get()).is_some_and(|t| t.contains_key(&pack::text_id(s)))
}

/// Whether at least half of these names are in the catalog of the language in use. A list of a
/// game's own item names has only a few that match a word of the editor, and keeps the names the
/// game uses rather than mixing two languages.
pub fn mostly_known<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let Some(t) = table(chosen::get()) else { return false };
    let (mut known, mut all) = (0, 0);
    for n in names {
        all += 1;
        known += usize::from(t.contains_key(&pack::text_id(n)));
    }
    known > 0 && known * 2 >= all
}

/// Marks a text of a data-driven game screen as translatable (the screen shows it through `tr_any`).
pub const fn tx(s: &'static str) -> &'static str {
    s
}

/// `s` in the language in use.
pub fn tr(s: &'static str) -> &'static str {
    let i = chosen::get();
    if i == 0 {
        return s;
    }
    table(i).and_then(|t| t.get(&pack::text_id(s)).copied()).unwrap_or(s)
}

/// `tr`, then `{0}`, `{1}`… replaced by `args`.
pub fn trf(s: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let single = ONE.iter().find(|(many, count, _)| *many == s && args.get(*count).is_some_and(|a| a.to_string() == "1"));
    let mut out = tr(single.map_or(s, |(_, _, one)| one)).to_string();
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), &a.to_string());
    }
    out
}

/// `label` and what it names, with a colon spaced as the language in use writes it.
pub fn labelled(label: &str, what: &str) -> String {
    let space = if current().code == "fr" { "\u{a0}" } else { "" };
    format!("{label}{space}: {what}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every Rust source file of the program, concatenated, with the test modules left in
    /// (they hold no `tr` calls).
    fn program_source() -> String {
        let mut src = String::new();
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                    src.push_str(&std::fs::read_to_string(&p).unwrap());
                }
            }
        }
        src
    }

    /// Every text the program shows that has to be translated: the literals passed to
    /// `tr`/`trf`, the literal labels given to the game-screen helpers (which translate them
    /// themselves), and the texts of the table-driven game screens.
    pub fn all_keys() -> std::collections::HashSet<String> {
        let src = program_source();
        let mut keys = keys_in(&src);
        keys.extend(helper_literals(&src));
        keys.extend(label_literals());
        keys.extend(crate::problem::texts().map(str::to_string));
        keys.extend(crate::game_ui::spec_texts().into_iter().map(str::to_string));
        keys.extend(crate::games::translatable_texts().into_iter().map(str::to_string));
        keys.extend(data_file_words());
        keys
    }

    /// Lists in the data files that hold a game's own names (items, characters, places): they
    /// read as the game writes them. Every other list of choices holds words, which are
    /// translated. A new list goes here only if it is made of names.
    const NAME_LISTS: &[&str] = &[
        "final_fantasy_6_advance:@who",
        "monster_rancher_2:@type",
        "breath_of_fire_gba:@names",
        "final_fantasy_4:@who",
        "parasite_eve_2:@ammo",
        "parasite_eve_2:@item",
        "boktai:@items",
        "agent_under_fire:@missions",
        "krazy_racers:@classes",
        "krazy_racers:@titles",
        "krazy_racers:@characters",
        "krazy_racers:@items",
        "lostmagic:@item",
        "rayman_2:@levels",
        "super_mario_advance_4:@item",
        "tomb_raider_2:@locations",
        "wild_arms_4:@battle",
        "wild_arms_4:@guard",
        "wild_arms_4:@badge",
        "wild_arms_4:@field",
        "wild_arms_4:@book",
        "breath_of_fire:@names",
        "dragon_warrior:@item",
        "dragon_warrior:@weapon",
        "dragon_warrior:@armor",
        "dragon_warrior:@shield",
        "looney_tunes_collector_alert:@items",
        "looney_tunes_collector_revenge:@items",
        "majoras_mask_3d:@sword",
        "majoras_mask_3d:@shield",
        "majoras_mask_3d:@wallet",
        "majoras_mask_3d:@quiver",
        "majoras_mask_3d:@bombs",
        "maximo:@sword",
        "maximo:@boxers",
        "metroid_2:@beams",
        "ocarina_of_time_3d:@quest",
        "ocarina_of_time_3d:@strength",
        "ocarina_of_time_3d:@scale",
        "onimusha_warlords:@items",
        "onimusha_warlords_pc:@items",
        "picross_3d_round_2:@background",
        "picross_3d_round_2:@music",
        "resident_evil_survivor:@items",
        "suikoden_5:@rank",
        "sw_racer_dreamcast:@part0",
        "sw_racer_dreamcast:@part1",
        "sw_racer_dreamcast:@part2",
        "sw_racer_dreamcast:@part3",
        "sw_racer_dreamcast:@part4",
        "sw_racer_dreamcast:@part5",
        "sw_racer_dreamcast:@part6",
        "tenchu_wrath_of_heaven:@items",
        "zone_of_the_enders:@weapons",
        "chaos_legion:@legion",
        "road_rash:@bike",
        "road_rash:@rider",
        "sonic_cd:@character",
        "sonic_cd:@rounds",
        "sonic_cd:@spin",
        "sonic_cd:@stage",
        "sonic_cd_sega_cd:@round",
        "sonic_cd_sega_cd:@rounds",
        "xenoblade_wii:@who",
        "among-the-sleep:/gameProgress/currentCheckpoint",
        "among-the-sleep:/gameProgress/currentLevel",
        "bonelab:/progression/level_state/*/SLZ.Bonelab.final_inventory/SideLf",
        "bonelab:/progression/level_state/*/SLZ.Bonelab.final_inventory/BackLf",
        "bonelab:/player_settings/current_avatar",
        "bonelab:/progression/current_campaign_level",
        "deltatraveler:/items/*",
        "deltatraveler:/weapon/*",
        "deltatraveler:/armor/*",
        "supertux:/Tux/Bonus",
        "undertale-yellow:/Save1/Weapon",
        "undertale-yellow:/Save1/Ammo",
        "undertale-yellow:/Save1/Armor",
        "undertale-yellow:/Save1/Accessory",
        "undertale-yellow:/Items/*",
    ];

    /// Screens whose table rows are named in the editor's own words ("Warrior 3", "Parry
    /// damage 1") rather than by the game.
    const WORDED_ROWS: &[&str] = &[
        "dakar-18", "gods-will-fall", "knights-of-braveland", "no-straight-roads", "unruly-heroes", "x-morph-defense",
    ];

    /// The words held in data files: the choices of the drop-downs (`@list` lines of the table
    /// files, `[[picks]]` of data/games) and the row names of the screens above.
    fn data_file_words() -> Vec<String> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let files = |dir: &str| {
            let mut v: Vec<_> = std::fs::read_dir(root.join(dir)).unwrap().flatten().map(|e| e.path()).collect();
            v.sort();
            v
        };
        let stem = |p: &std::path::Path| p.file_stem().unwrap().to_string_lossy().into_owned();
        let mut lists: Vec<(String, Vec<String>)> = vec![];
        for dir in ["src/fmt/tables", "src/fmt/layouts"] {
            for p in files(dir) {
                for line in std::fs::read_to_string(&p).unwrap().lines().filter(|l| l.starts_with('@')) {
                    let mut parts = line.split('|');
                    let list = parts.next().unwrap_or_default();
                    lists.push((format!("{}:{list}", stem(&p)), parts.filter_map(|x| x.split_once('=').map(|(_, n)| n.to_string())).collect()));
                }
            }
        }
        let mut out = vec![];
        for p in files("data/games").into_iter().filter(|p| p.extension().is_some_and(|x| x == "toml")) {
            let (picks, rows) = crate::game_ui::definition_words(&std::fs::read_to_string(&p).unwrap());
            lists.extend(picks.into_iter().map(|(at, names)| (format!("{}:{at}", stem(&p)), names)));
            if WORDED_ROWS.contains(&stem(&p).as_str()) {
                out.extend(rows);
            }
        }
        let gone: Vec<&&str> = NAME_LISTS.iter().filter(|n| !lists.iter().any(|(id, _)| id == *n)).collect();
        assert!(gone.is_empty(), "NAME_LISTS names lists that are not there: {gone:?}");
        // A list too long to be shown translated (see `choices_in_words`) keeps its own words.
        for (id, names) in lists {
            if names.len() <= 100 && !NAME_LISTS.contains(&id.as_str()) {
                out.extend(names);
            }
        }
        out.retain(|t| t.chars().filter(|c| c.is_alphabetic()).count() >= 2);
        out
    }

    #[test]
    fn doubled_backslashes_in_translations_show_once() {
        let all = parse("From AppData\\\\Local\\\\Game\n= Aus AppData\\\\Local\\Game\n");
        assert_eq!(all, vec![(r"From AppData\Local\Game".to_owned(), r"Aus AppData\Local\Game")]);
    }

    /// Every text reads the same from the packed catalogs as from the files they are made from.
    #[test]
    fn packed_catalogs_match_the_files() {
        for (i, l) in LANGS.iter().enumerate().skip(1) {
            let packed = table(i).unwrap();
            let file: HashMap<String, &str> = parse(l.catalog).into_iter().collect();
            for (k, t) in &file {
                assert_eq!(packed.get(&pack::text_id(k)).copied(), Some(*t), "{}: {k:?}", l.code);
            }
            assert_eq!(packed.len(), file.len(), "{}", l.code);
        }
    }

    #[test]
    fn catalogs_match_the_program() {
        let keys = all_keys();
        let placeholders = |s: &str| {
            let mut v: Vec<String> = (0..9).map(|i| format!("{{{i}}}")).filter(|p| s.contains(p.as_str())).collect();
            v.sort();
            v
        };
        for l in &LANGS[1..] {
            let pairs = parse(l.catalog);
            assert!(!pairs.is_empty(), "{} catalog is empty", l.code);
            let gone: Vec<&String> = pairs.iter().map(|(k, _)| k).filter(|k| !keys.contains(*k)).collect();
            assert!(gone.is_empty(), "{}: not in the program any more: {gone:?}", l.code);
            for (k, t) in &pairs {
                assert_eq!(placeholders(k), placeholders(t), "{}: placeholders differ for \"{k}\"", l.code);
            }
        }
    }

    /// Every text the program shows must have a translation in every catalog, so a new screen
    /// can't ship with a language silently falling back to English. Add the missing entries to
    /// all of src/i18n/*.txt (English line, "= translation", blank line); a name that reads
    /// the same in every language is entered as itself.
    #[test]
    fn every_text_is_translated_in_every_language() {
        let keys = all_keys();
        for l in &LANGS[1..] {
            let have: std::collections::HashSet<String> = parse(l.catalog).into_iter().map(|(k, _)| k).collect();
            let mut missing: Vec<&String> = keys.iter().filter(|k| !have.contains(*k)).collect();
            missing.sort();
            assert!(missing.is_empty(), "{}: {} text(s) have no translation, e.g. {:?}", l.code, missing.len(), &missing[..missing.len().min(8)]);
        }
    }

    /// Catches a catalogue holding the wrong language: a sentence left in English, one with
    /// none of its language's own script, or a long one that another language has word for word.
    #[test]
    fn catalogues_hold_their_own_language() {
        // Names that read like a sentence.
        const NAMES: &[&str] = &[
            r"AppData\LocalLow\Duke of alpha centauri\Duke of alpha centauri",
            "Power Star: Chompworks Galaxy - Where the Chomps are Made of Gold",
            r"Documents\Harry Potter and the Prisoner of Azkaban\Save",
            r"%LOCALAPPDATA%\Ori and the Will of The Wisps",
        ];
        let words = |k: &str| {
            k.split_whitespace()
                .map(|w| w.trim_end_matches([',', '.', ';', ':']))
                .filter(|w| w.len() >= 2 && w.bytes().all(|b| b.is_ascii_lowercase()))
                .count()
        };
        let in_script = |code: &str, c: char| match code {
            "ja" => matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'),
            "zh-CN" | "zh-TW" => matches!(c, '\u{3400}'..='\u{9fff}'),
            "ko" => matches!(c, '\u{ac00}'..='\u{d7af}'),
            "ru" => matches!(c, '\u{0400}'..='\u{04ff}'),
            _ => true,
        };
        let mut seen: std::collections::HashMap<(String, &str), &str> = Default::default();
        let mut bad = vec![];
        for l in &LANGS[1..] {
            let catalog: std::collections::HashMap<String, &str> = parse(l.catalog).into_iter().collect();
            for (k, v) in catalog {
                let n = words(&k);
                if n < 3 || NAMES.contains(&k.as_str()) {
                    continue;
                }
                if v == k || !v.chars().any(|c| in_script(l.code, c)) {
                    bad.push(format!("{}: {k:?} is {v:?}", l.code));
                } else if n >= 6 && !l.code.starts_with("zh") {
                    if let Some(other) = seen.insert((k.clone(), v), l.code) {
                        bad.push(format!("{} and {other}: {k:?} has the same text", l.code));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} text(s) in the wrong language, e.g. {:#?}", bad.len(), &bad[..bad.len().min(8)]);
    }

    /// Each catalogue addresses the player one way (du, vous, tú, tu, você), uses one word for
    /// a thing the program keeps naming, and follows its language's quotes and spacing.
    #[test]
    fn catalogues_keep_one_style() {
        // What a catalogue must not contain: a word on its own, or any piece of text.
        const WORDS: &[(&str, &[&str])] = &[
            ("de", &["Ihnen", "Speicherstand", "Speicherstände", "Speicherständen"]),
            ("fr", &["tu", "toi", "ton", "ta", "tes"]),
            ("es", &["usted", "ustedes", "ordenador", "ordenadores"]),
            ("pt-BR", &["ecrã", "ficheiro", "ficheiros", "utilizador"]),
        ];
        const PIECES: &[(&str, &[&str])] = &[
            ("de", &["”", "«", "»", "Spielbildschirm:"]),
            ("fr", &["’", "“", "”", "\u{202f}", " ;", " :", " !", " ?", "« ", " »", "Écran du jeu\u{a0}:"]),
            ("es", &["“", "”", "suma de verificación", "sumas de verificación", "Pantalla de juego:"]),
            ("it", &["«", "»", "somma di controllo", "Schermata del gioco:"]),
            ("pt-BR", &["«", "»", "soma de verificação", "somas de verificação", "Tela de jogo:"]),
        ];
        const CLOSE_FIRST: &[(&str, &str)] = &[
            ("de", "Schließe zuerst das Spiel."),
            ("fr", "Fermez d'abord le jeu."),
            ("es", "Cierra primero el juego."),
            ("it", "Chiudi prima il gioco."),
            ("pt-BR", "Feche o jogo primeiro."),
        ];
        const SCREEN: &[(&str, &[&str])] = &[
            ("de", &["Eigener Editor: "]),
            ("fr", &["Éditeur dédié\u{a0}: "]),
            ("es", &["Editor dedicado: "]),
            ("it", &["Editor dedicato: "]),
            ("pt-BR", &["Editor dedicado: "]),
            ("ja", &["専用エディター"]),
            ("ko", &["전용 편집기"]),
            ("pl", &["Dedykowany edytor"]),
            ("ru", &["Отдельный редактор"]),
            ("tr", &["Özel düzenleyici"]),
            ("zh-CN", &["专用编辑器"]),
            ("zh-TW", &["專用編輯器"]),
        ];
        let of = |code: &str, table: &[(&str, &'static [&'static str])]| table.iter().find(|t| t.0 == code).map_or(&[][..], |t| t.1);
        let mut bad = vec![];
        for l in &LANGS[1..] {
            let (words, pieces) = (of(l.code, WORDS), of(l.code, PIECES));
            let screen = of(l.code, SCREEN);
            let close = CLOSE_FIRST.iter().find(|c| c.0 == l.code);
            for (k, v) in parse(l.catalog) {
                if let Some(w) = v.split(|c: char| !c.is_alphanumeric()).find(|w| words.contains(w)) {
                    bad.push(format!("{}: {w:?} in {v:?}", l.code));
                }
                if let Some(p) = pieces.iter().find(|p| v.contains(**p) && !k.contains(**p)) {
                    bad.push(format!("{}: {p:?} in {v:?}", l.code));
                }
                if l.code == "de" && says_sie(v) {
                    bad.push(format!("de: formal address in {v:?}"));
                }
                if k.starts_with("Dedicated editor: ") && !screen.iter().any(|s| v.starts_with(s)) {
                    bad.push(format!("{}: a dedicated editor text starts otherwise: {v:?}", l.code));
                }
                if close.is_some_and(|c| k.contains("Close the game first.") && !v.contains(c.1)) {
                    bad.push(format!("{}: {:?} missing from {v:?}", l.code, close.unwrap().1));
                }
            }
        }
        assert!(bad.is_empty(), "{} text(s) off style, e.g. {:#?}", bad.len(), &bad[..bad.len().min(8)]);
    }

    /// Whether a German text has a capital Sie or Ihr in the middle of a sentence, where it can
    /// only be the formal "you".
    fn says_sie(text: &str) -> bool {
        ["Sie", "Ihr", "Ihre", "Ihren", "Ihrem", "Ihrer", "Ihres"].iter().any(|w| {
            text.match_indices(w).any(|(at, _)| {
                let whole = !text[at + w.len()..].starts_with(char::is_alphanumeric);
                let before = text[..at].trim_end_matches(' ');
                whole && before.len() < at && before.ends_with(|c: char| c.is_alphanumeric() || c == ',')
            })
        })
    }

    /// Game screens must not print English straight from a literal: a text shown through
    /// `ui.label`, `RichText::new`, `CollapsingHeader::new`, a hero subtitle push and the like
    /// has to be wrapped in `tr(..)`/`trf(..)` (or be a name/symbol). A line that really is not
    /// text can carry `// i18n-ok`.
    #[test]
    fn game_screens_print_no_untranslated_literals() {
        const SHOWN: &[&str] = &[
            "ui.label(", "ui.weak(", "ui.strong(", "ui.heading(", "ui.small(", "ui.monospace(", "ui.button(", "ui.small_button(", "small_button(ui, ", "ui.checkbox(",
            "ui.colored_label(", "ui.selectable_value(", "RichText::new(", "Label::new(", "Button::new(", "CollapsingHeader::new(", "on_hover_text(",
            "on_disabled_hover_text(", "hint_text(", "sub.push(", "line.push(", "facts.push(", "parts.push(", "notice(ui, ",
        ];
        let mut bad = vec![];
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src/game_ui"))];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    if !p.ends_with("simple") {
                        stack.push(p);
                    }
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap();
                let text = text.split("#[cfg(test)]").next().unwrap_or("");
                // A call whose text starts on a later line is read as one line.
                let mut lines: Vec<(usize, String)> = vec![];
                for (n, line) in text.lines().enumerate() {
                    match lines.last_mut() {
                        Some((_, open)) if !open.trim_start().starts_with("//") && (open.ends_with('(') || open.ends_with("(ui,")) => {
                            if open.ends_with(',') {
                                open.push(' ');
                            }
                            open.push_str(line.trim_start());
                        }
                        _ => lines.push((n, line.to_string())),
                    }
                }
                for (n, line) in &lines {
                    let t = line.trim_start();
                    if t.starts_with("//") || line.contains("i18n-ok") {
                        continue;
                    }
                    for call in SHOWN {
                        let mut from = 0;
                        while let Some(i) = line[from..].find(call) {
                            let at = from + i + call.len();
                            from = at;
                            // The first argument (or the first selectable_value text) up to the call's closing paren.
                            let rest = &line[at..];
                            let arg = rest.trim_start().trim_start_matches('&');
                            let lit = if let Some(r) = arg.strip_prefix("format!(") { r } else { arg };
                            let Some(r) = lit.strip_prefix('"') else { continue };
                            let body = r.split('"').next().unwrap_or("");
                            let words = body.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() >= 3).count();
                            if words > 0 {
                                bad.push(format!("{}:{}: {}", p.file_name().unwrap().to_string_lossy(), n + 1, line.trim()));
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} game-screen line(s) print English without tr()/trf():\n{}", bad.len(), bad.join("\n"));
    }

    /// A text put together with `format!` must not hold English words either: a
    /// `format!("{n} rooms")` shows in English whatever the language. Build it with
    /// `trf("{0} rooms", ..)`. Pointer paths, ids and file names (words joined by `_`, `/` or
    /// `#`) are left alone, and a line that really is not text can carry `// i18n-ok`.
    #[test]
    fn built_texts_hold_no_english_words() {
        let mut bad = vec![];
        for dir in ["game_ui", "app"] {
            let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).join(dir)];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).unwrap().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    let name = p.file_name().unwrap().to_string_lossy().to_string();
                    if !name.ends_with(".rs") || name.contains("tests") {
                        continue;
                    }
                    let text = std::fs::read_to_string(&p).unwrap();
                    let text = text.split("#[cfg(test)]").next().unwrap_or("");
                    for (n, line) in text.lines().enumerate() {
                        if line.trim_start().starts_with("//") || line.contains("i18n-ok") || line.contains("tr(") || line.contains("trf(") || line.contains("tx(") || line.contains("tr_any(") || line.contains("Err") {
                            continue;
                        }
                        let mut from = 0;
                        while let Some(i) = line[from..].find("format!(\"") {
                            let at = from + i + 9;
                            from = at;
                            let mut body = String::new();
                            let mut depth = 0;
                            let mut esc = false;
                            for c in line[at..].chars() {
                                if esc {
                                    esc = false;
                                    continue;
                                }
                                match c {
                                    '\\' => esc = true,
                                    '"' => break,
                                    '{' => depth += 1,
                                    '}' => depth = (depth - 1).max(0),
                                    c if depth == 0 => body.push(c),
                                    _ => {}
                                }
                            }
                            if body.contains(['_', '/', '#']) {
                                continue;
                            }
                            let word = body.split(|c: char| !c.is_ascii_alphabetic()).any(|w| w.len() >= 3 && w.chars().all(|c| c.is_ascii_lowercase()));
                            if word {
                                bad.push(format!("{}:{}: {}", name, n + 1, line.trim()));
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} line(s) build English text with format!(); use trf(..) or add `// i18n-ok`:\n{}", bad.len(), bad.join("\n"));
    }

    /// A game screen must not print a bare variable either (`ui.label(k)` in a loop over a list
    /// of English labels skipped translation unnoticed): it goes through `tr_any(..)`, with the
    /// list's texts marked `tx(..)` so the catalogs must have them, or the line says
    /// `// i18n-ok` because it prints a name or value from the save or a text translated earlier.
    #[test]
    fn game_screens_print_no_bare_variables() {
        const SHOWN: &[&str] = &["ui.label(", "ui.weak(", "ui.strong(", "ui.heading(", "ui.small(", "ui.button(", "ui.small_button(", "small_button(ui, "];
        let mut bad = vec![];
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src/game_ui"))];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    if !p.ends_with("simple") {
                        stack.push(p);
                    }
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap();
                let text = text.split("#[cfg(test)]").next().unwrap_or("");
                for (n, line) in text.lines().enumerate() {
                    if line.trim_start().starts_with("//") || line.contains("i18n-ok") {
                        continue;
                    }
                    for call in SHOWN {
                        let mut from = 0;
                        while let Some(i) = line[from..].find(call) {
                            let at = from + i + call.len();
                            from = at;
                            let Some(arg) = line[at..].split(')').next() else { continue };
                            let name = arg.trim().trim_start_matches(['&', '*']);
                            if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit()) {
                                bad.push(format!("{}:{}: {}", p.file_name().unwrap().to_string_lossy(), n + 1, line.trim()));
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} game-screen line(s) print a variable without tr_any() or an i18n-ok note:\n{}", bad.len(), bad.join("\n"));
    }

    /// A file note must be wrapped in `tr`/`tx` so it is translated when it is shown: a bare
    /// literal in `with_note("...")` would show in English whatever the language.
    #[test]
    fn file_notes_are_marked_for_translation() {
        let src = program_source();
        let bare: Vec<&str> = src.lines().filter(|l| l.contains("with_note(\"") || l.contains("with_note( \"") || l.contains(".note = Some(\"")).collect();
        assert!(bare.is_empty(), "{} file note(s) are bare literals; wrap them in crate::i18n::tx(..): {:?}", bare.len(), &bare[..bare.len().min(3)]);
    }

    /// Writes every text the program shows (`TRANSLATION_KEYS=<file>`), one per line.
    #[test]
    fn dump_all_texts() {
        if let Ok(path) = std::env::var("TRANSLATION_KEYS") {
            let text: String = all_keys().iter().map(|k| k.replace('\\', "\\\\").replace('\n', "\\n") + "\n").collect();
            std::fs::write(path, text).unwrap();
        }
    }

    /// Writes the texts missing from a catalog (`TRANSLATION_DUMP=<file>`), for translators.
    #[test]
    fn dump_missing_texts() {
        if let Ok(path) = std::env::var("TRANSLATION_DUMP") {
            let have: std::collections::HashSet<String> = parse(LANGS[1].catalog).into_iter().map(|(k, _)| k).collect();
            let mut missing: Vec<String> = all_keys().into_iter().filter(|k| !have.contains(k)).collect();
            missing.sort();
            let text: String = missing.iter().map(|k| k.replace('\\', "\\\\").replace('\n', "\\n") + "\n").collect();
            std::fs::write(path, text).unwrap();
        }
    }

    /// Capitalised label-like string literals in the game screens' code (names of stats,
    /// difficulties, sections; item and place names too, which may translate as themselves).
    /// Pointers, ids and other code strings are told apart by their shape.
    fn label_literals() -> std::collections::HashSet<String> {
        const SKIP: &[&str] = &[
            "assert", "panic!", "Id::new", "id_salt", "Grid::new", "ScrollArea", "ui.data", "expect(", "starts_with", "ends_with", "contains(", "pointer(",
            "cx.get", "cx.int", "cx.num", "cx.text", "cx.flag", "cx.set", "join(", "println", "write!", "env!", "include", "static ", "extern", "#[",
            "ctx.data", "memory(", "mod ", "use ",
        ];
        let mut out = std::collections::HashSet::new();
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src/game_ui"))];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                // The data-driven screens list their texts through `simple::texts()`.
                if p.extension().is_none_or(|x| x != "rs") || p.to_string_lossy().contains("/simple/") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap();
                let text = text.split("#[cfg(test)]").next().unwrap_or("");
                for line in text.lines() {
                    let t = line.trim_start();
                    if t.starts_with("//") || SKIP.iter().any(|s| line.contains(s)) {
                        continue;
                    }
                    for k in keys_in_all_literals(line) {
                        let ok_chars = k.chars().all(|c| c.is_alphanumeric() || " -'’:(),.&+%!?–—·/".contains(c));
                        let first = k.chars().next().is_some_and(char::is_uppercase);
                        let letters = k.chars().filter(|c| c.is_alphabetic()).count();
                        // CamelCase words are identifiers, not labels.
                        let camel = k.split(' ').any(|w| w.chars().skip(1).any(char::is_uppercase) && w.chars().any(char::is_lowercase) && w.chars().zip(w.chars().skip(1)).any(|(a, b)| a.is_lowercase() && b.is_uppercase()));
                        if ok_chars && first && letters >= 3 && k.len() <= 80 && !camel && !k.starts_with('/') {
                            out.insert(k);
                        }
                    }
                }
            }
        }
        out
    }

    /// Every plain string literal on a line, escapes resolved.
    fn keys_in_all_literals(line: &str) -> Vec<String> {
        let mut out = vec![];
        let mut rest = line;
        while let Some(i) = rest.find('"') {
            let before = rest[..i].chars().last();
            let after = &rest[i + 1..];
            // Skip char literals like '"' and raw/format prefixes we can't read.
            if before == Some('\'') {
                rest = after;
                continue;
            }
            let mut end = None;
            let mut esc = false;
            for (j, c) in after.char_indices() {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    end = Some(j);
                    break;
                }
            }
            let Some(j) = end else { break };
            let lit = &after[..j];
            out.extend(keys_in(&format!("tr(\"{lit}\")")));
            rest = &after[j + 1..];
        }
        out
    }

    /// The literal text arguments of calls to the game-screen helpers.
    fn helper_literals(src: &str) -> std::collections::HashSet<String> {
        const HELPERS: &[&str] = &[
            "panel", "grid_row", "row_fixed", "label", "tile", "attribute", "capped_attribute", "attribute_open", "difficulty", "chip", "fact", "meter", "quick_button",
            "quick_action", "materials_button", "hero",
        ];
        let b = src.as_bytes();
        let mut out = std::collections::HashSet::new();
        for h in HELPERS {
            let pat = format!("{h}(");
            let mut from = 0;
            while let Some(i) = src[from..].find(&pat) {
                let at = from + i;
                from = at + pat.len();
                if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') {
                    continue;
                }
                // Split the arguments at top-level commas.
                let (mut depth, mut instr, mut cur, mut args) = (0i32, false, String::new(), vec![]);
                let mut chars = src[from..].chars();
                while let Some(c) = chars.next() {
                    if instr {
                        cur.push(c);
                        if c == '\\' {
                            cur.extend(chars.next());
                        } else if c == '"' {
                            instr = false;
                        }
                        continue;
                    }
                    match c {
                        '"' => {
                            instr = true;
                            cur.push(c);
                        }
                        '(' | '[' | '{' => {
                            depth += 1;
                            cur.push(c);
                        }
                        ')' | ']' | '}' => {
                            if depth == 0 {
                                args.push(std::mem::take(&mut cur));
                                break;
                            }
                            depth -= 1;
                            cur.push(c);
                        }
                        ',' if depth == 0 => args.push(std::mem::take(&mut cur)),
                        _ => cur.push(c),
                    }
                }
                for a in args {
                    let a = a.trim();
                    if a.len() < 3 || !a.starts_with('"') || !a.ends_with('"') {
                        continue;
                    }
                    let inner = &a[1..a.len() - 1];
                    if inner.contains('"') && !inner.contains("\\\"") {
                        continue;
                    }
                    let k = keys_in(&format!("tr(\"{inner}\")"));
                    for k in k {
                        if k.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !k.starts_with('/') && !k.starts_with('@') && !k.contains('{') {
                            out.insert(k);
                        }
                    }
                }
            }
        }
        out
    }

    /// The texts passed to `tr(...)`/`trf(...)` as literals, with Rust escapes resolved.
    pub fn keys_in(src: &str) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        for start in ["tr(", "trf(", "tx("] {
            let mut rest = src;
            while let Some(i) = rest.find(start) {
                let before = rest[..i].chars().last();
                rest = &rest[i + start.len()..];
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                // The literal may start on a later line, and `trf` may borrow it.
                let Some(literal) = rest.trim_start().strip_prefix('"') else { continue };
                rest = literal;
                let mut s = String::new();
                let mut chars = rest.char_indices();
                while let Some((_, c)) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next().map(|x| x.1) {
                            Some('n') => s.push('\n'),
                            Some('u') => {
                                let mut hex = String::new();
                                for (_, h) in chars.by_ref() {
                                    if h == '}' {
                                        break;
                                    }
                                    if h != '{' {
                                        hex.push(h);
                                    }
                                }
                                s.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                            }
                            // A `\` at the end of a line joins it to the next without its indent.
                            Some('\n' | '\r') => {
                                let tail = chars.as_str().trim_start();
                                chars = rest[rest.len() - tail.len()..].char_indices();
                            }
                            Some(o) => s.push(o),
                            None => {}
                        },
                        c => s.push(c),
                    }
                }
                out.insert(s);
            }
        }
        out
    }

    #[test]
    fn reads_texts_written_over_several_lines() {
        let src = "tr(\n    \"One \\\n     two.\",\n)\ntrf(\n    \"{0} left\", &[&n])";
        let keys = keys_in(src);
        assert!(keys.contains("One two.") && keys.contains("{0} left"), "{keys:?}");
    }

    /// Some translations are English texts of the program too. A title that `tr` already
    /// translated is not looked up again by the panel, tab or row that shows it. (And no text is in
    /// a catalog twice with two translations.)
    #[test]
    fn a_translated_text_is_not_translated_again() {
        for l in &LANGS[1..] {
            set(Some(l.code));
            for (k, t) in parse(l.catalog) {
                let once = tr_any(&k);
                assert_eq!(once, t, "{}: {k}", l.code);
                assert_eq!(tr_any(once), t, "{}: {k}", l.code);
            }
        }
    }

    #[test]
    fn finds_languages() {
        assert_eq!(find("de_AT.UTF-8").map(|i| LANGS[i].code), Some("de"));
        assert_eq!(find("pt-PT").map(|i| LANGS[i].code), Some("pt-BR"));
        assert_eq!(find("zh-Hans-CN").map(|i| LANGS[i].code), Some("zh-CN"));
        assert_eq!(find("zh-TW").map(|i| LANGS[i].code), Some("zh-TW"));
        assert_eq!(find("zh-Hant-HK").map(|i| LANGS[i].code), Some("zh-TW"));
        assert_eq!(find("zh").map(|i| LANGS[i].code), Some("zh-CN"));
        assert_eq!(find("ko-KR").map(|i| LANGS[i].code), Some("ko"));
        assert_eq!(find("it-CH").map(|i| LANGS[i].code), Some("it"));
        assert_eq!(find("pl_PL").map(|i| LANGS[i].code), Some("pl"));
        assert_eq!(find("tr-TR").map(|i| LANGS[i].code), Some("tr"));
        assert_eq!(find("ru_RU.UTF-8").map(|i| LANGS[i].code), Some("ru"));
        assert_eq!(find("nl-NL"), None);
    }
}
