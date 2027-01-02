//! Builds the project website in `docs/` (served by GitHub Pages): a home page and one page per
//! game in the catalog, from the catalog itself and the README's "Dedicated editors" table, plus a
//! sitemap. Run after adding games:
//!
//!     cargo test --profile tests -p site build_site -- --ignored

mod guides;
mod console;
mod lang;

use crate::games::{GameInfo, GAMES};
use std::fmt::Write as _;

/// The top folder of the repository.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The version of the program.
fn version() -> &'static str {
    let mut package = include_str!("../../../Cargo.toml").lines().skip_while(|l| *l != "[package]");
    package.find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"')).expect("its version")
}

const SITE: &str = "https://universalsaveeditor.com";
/// Public: served at {SITE}/{key}.txt.
const INDEXNOW_KEY: &str = "7c0fcf00800db5fd15744abb0d1bf7e3";
const REPO: &str = "https://github.com/Lucasifium/universal-save-editor";
const DOWNLOAD: &str = "https://github.com/Lucasifium/universal-save-editor/releases/latest";
/// The browser version (built by `web/build.sh` into `docs/app/`, which `build_site` keeps).
const WEB_APP: &str = "app/";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// README cell text (a little Markdown) to HTML.
fn md(s: &str) -> String {
    let mut out = String::new();
    let (mut em, mut strong, mut code) = (false, false, false);
    let escaped = esc(s);
    let mut chars = escaped.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '`' => {
                out.push_str(if code { "</code>" } else { "<code>" });
                code = !code;
            }
            '*' if !code && chars.peek() == Some(&'*') => {
                chars.next();
                out.push_str(if strong { "</strong>" } else { "<strong>" });
                strong = !strong;
            }
            '*' if !code => {
                out.push_str(if em { "</em>" } else { "<em>" });
                em = !em;
            }
            c => out.push(c),
        }
    }
    out
}

fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().replace(['\'', '\u{2019}'], "").replace('ö', "o").replace('é', "e").replace('&', " and ").chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    s.trim_end_matches('-').to_string()
}

/// The words people type: "Cairn save editor"; a few catalog names read better shortened.
fn search_name(name: &str) -> String {
    if let Some(me) = name.strip_prefix("Mass Effect Legendary Edition (ME").and_then(|r| r.strip_suffix(')')) {
        return format!("Mass Effect {me} Legendary Edition");
    }
    let n = name.split(" (").next().unwrap_or(name);
    match n {
        "Terraria" if name.contains("worlds") => "Terraria world".into(),
        "Terraria" => "Terraria character".into(),
        // Remakes, told apart from the older game.
        "Secret of Mana" if name.ends_with("(2018)") => "Secret of Mana 2018".into(),
        "System Shock" if name.ends_with("(2023)") => "System Shock 2023".into(),
        "Onimusha 2: Samurai's Destiny" if name.ends_with("(2025)") => "Onimusha 2: Samurai's Destiny 2025".into(),
        "Onimusha: Warlords" if name.ends_with("(2019)") => "Onimusha: Warlords 2019".into(),
        "Silent Hill 2" if name.ends_with("(2001)") => "Silent Hill 2 2001".into(),
        "Painkiller" if name.ends_with("(2025)") => "Painkiller 2025".into(),
        "XIII" if name.ends_with("(2020)") => "XIII 2020".into(),
        "Quake II" if name.ends_with("(2023)") => "Quake II Remastered".into(),
        // The original game, told apart from the Unity remake.
        "The Elder Scrolls II: Daggerfall" if n == name => "The Elder Scrolls II: Daggerfall DOS".into(),
        "Devil May Cry HD Collection" if name.ends_with("2)") => "Devil May Cry 2".into(),
        "Final Fantasy III" => "Final Fantasy III 3D Remake".into(),
        "Final Fantasy" | "Final Fantasy VI" | "Final Fantasy VII" | "Final Fantasy IX" | "Chrono Trigger" | "Legend of Mana" | "Breath of Fire IV" | "Dino Crisis 2" if name.contains("PlayStation") => format!("{n} PlayStation"),
        "Devil May Cry 3" | "Star Wars: The Force Unleashed" | "Tomb Raider: The Angel of Darkness" | "Mega Man X4" | "Mega Man X8" | "God of War" | "Resident Evil 2" | "Resident Evil 4" | "Tomb Raider II" | "Silent Hill 2" | "Onimusha 3: Demon Siege" | "Beyond Good & Evil" | "Grand Theft Auto III" | "Grand Theft Auto: Vice City" if name.contains("PlayStation") => format!("{n} PlayStation"),
        "Tales of Symphonia" | "Beyond Good & Evil" | "The SpongeBob SquarePants Movie" | "LEGO Star Wars: The Video Game" | "LEGO Star Wars II: The Original Trilogy" if name.contains("GameCube") => format!("{n} GameCube"),
        "Grand Theft Auto 2" | "Star Wars Episode I: Racer" | "Tokyo Xtreme Racer" | "Tomb Raider Chronicles" | "Tony Hawk's Pro Skater 2" if name.contains("Dreamcast") => format!("{n} Dreamcast"),
        "Sonic CD" if name.contains("Sega CD") => "Sonic CD Sega CD".into(),
        "Breath of Fire" | "Breath of Fire II" if name.contains("GBA") => format!("{n} Game Boy Advance"),
        "Final Fantasy IV" if name.contains("(DS") => format!("{n} DS"),
        "Sushi Striker: The Way of Sushido" | "Super Mario Galaxy" | "Super Mario Galaxy 2" if name.contains("Switch") => format!("{n} Switch"),
        "Sid Meier's Pirates!" | "Sid Meier's Civilization" if name.contains("Amiga") => format!("{n} Amiga"),
        "LEGO Star Wars: The Video Game" if name.contains("PlayStation") => format!("{n} PlayStation"),
        "Omikron: The Nomad Soul" if name.contains("Dreamcast") => format!("{n} Dreamcast"),
        "One Piece: Pirate Warriors 4" if name.contains("Switch") => format!("{n} Switch"),
        "Turok: Dinosaur Hunter" if name.contains("N64") => format!("{n} N64"),
        // A second entry for the same game's other save folder, or a game with the name of another, gets a page name of its own.
        _ if [" (1992)", " (account)", " (skills)", " (2006)", " (1996)", " (2007)"].iter().any(|end| name.ends_with(end)) => format!("{n} {}", name.rsplit('(').next().unwrap_or("").trim_end_matches(')')),
        _ => n.to_string(),
    }
}

/// Game-screen rows from the README: (names in the first cell, description).
fn readme_rows() -> Vec<(String, String)> {
    let readme = include_str!("../../../GAMES.md");
    let table = readme.split("## Dedicated editors").nth(1).unwrap_or("").split("\n## ").next().unwrap_or("");
    table
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Game |"))
        .filter_map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split(" | ").collect();
            (cells.len() >= 2).then(|| (cells[0].trim().to_string(), cells[1].trim().trim_end_matches('|').trim().to_string()))
        })
        .collect()
}

fn norm(s: &str) -> String {
    s.to_lowercase().replace('ö', "o").chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Games that open on a screen of their own ("Dedicated editor", or "Dedicated editor: what it shows").
fn has_screen(g: &GameInfo) -> bool {
    g.has_screen()
}

/// What the page says can be edited: the README row for this game, or else (for games whose
/// catalog text says it) the catalog text.
fn description(g: &GameInfo, rows: &[(String, String)]) -> Option<String> {
    // The README points to its own sections ("see below"); a game page has none.
    let row = readme_row(g, rows).map(|(s, d)| (s, d.replace(", see below", "")));
    if g.support == "Dedicated editor" {
        return row.map(|r| r.1);
    }
    // Catalog text that describes the screen is more exact than a loosely matched row.
    if let Some((_, r)) = row.filter(|r| r.0 >= 90) {
        return Some(r);
    }
    has_screen(g).then(|| {
        let t = g.support.trim_start_matches("Dedicated editor").trim_start_matches([':', ' ']);
        let t = t.split_once(". Checked on ").map_or(t, |(t, _)| t);
        let mut c = t.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>() + ".").unwrap_or_default()
    })
}

/// The README row describing this catalog game, if any.
fn readme_row(g: &GameInfo, rows: &[(String, String)]) -> Option<(usize, String)> {
    // The table describes the game screens; other games get the general note.
    if !has_screen(g) {
        return None;
    }
    // Games the table lists under another name.
    let alias = match g.name {
        n if n.starts_with("Enderal") => Some("Skyrim, Fallout 4"),
        "Final Fantasy X / X-2 HD Remaster" => Some("Final Fantasy X (HD Remaster"),
        n if n.starts_with("Mass Effect Legendary Edition (ME2") || n.starts_with("Mass Effect Legendary Edition (ME3") => Some("Mass Effect 2, Mass Effect 3"),
        "Yakuza: Like a Dragon" => Some("Yakuza Kiwami 2, Like a Dragon"),
        n if n.starts_with("Metro") => Some("Metro 2033"),
        "Mass Effect (2008)" | "Mass Effect Legendary Edition (ME1)" => Some("Mass Effect (2008)"),
        n if n.starts_with("Diablo II") => Some("Diablo II"),
        n if n.starts_with("Pathfinder") => Some("Pathfinder"),
        "Yakuza Kiwami 3 & Dark Ties" => Some("Yakuza 6, Kiwami 3"),
        _ => None,
    };
    if let Some(a) = alias {
        return rows.iter().find(|(g, _)| g.starts_with(a)).map(|(_, d)| (100, d.clone()));
    }
    let name = norm(g.name);
    let short = norm(g.name.split(" (").next().unwrap_or(g.name));
    let mut best: Option<(usize, &String)> = None;
    for (games, desc) in rows {
        let cell = norm(games);
        // Pieces of the first cell: "Fable, Fable II / III" -> each listed game.
        let pieces: Vec<String> = games.split([',', '/']).map(norm).filter(|p| !p.is_empty()).collect();
        let score = if cell == name || cell == short {
            100
        } else if pieces.iter().any(|p| *p == short || *p == name) {
            90
        } else if pieces.iter().any(|p| p.len() > 4 && (short.starts_with(p.as_str()) || p.starts_with(short.as_str()))) {
            60
        } else if short.len() > 5 && cell.contains(&short) {
            50
        } else {
            0
        };
        if score > 0 && best.is_none_or(|(s, _)| score > s) {
            best = Some((score, desc));
        }
    }
    best.map(|(s, d)| (s, d.clone()))
}

/// Games with no online or multiplayer mode: the "don't use edited saves online" notes are left
/// off their pages. Games not listed keep the note.
pub(crate) fn single_player_only(name: &str) -> bool {
    static LIST: std::sync::OnceLock<std::collections::HashSet<&'static str>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| include_str!("site/single_player_only.txt").lines().filter(|l| !l.is_empty()).collect()).contains(name)
}

/// Games whose saves need the downloaded app.
fn needs_app(g: &GameInfo) -> bool {
    NEEDS_APP.contains(&g.name)
}

/// Saves the browser version can't open: databases, Flash shared objects, and saves packed with
/// a compression library that only an installed game provides.
const NEEDS_APP: &[&str] = &[
    "Atomic Heart",
    "Blood Bowl 2",
    "Car Dealer Simulator",
    "Death Stranding (Director's Cut)",
    "Deathloop",
    "Drakensang: River of Time",
    "Drakensang: The Dark Eye",
    "F1 Manager 2022",
    "Flash and AIR games (.sol saves)",
    "Hogwarts Legacy",
    "Madballs in Babo: Invasion",
    "Mewgenics",
    "Palworld",
    "Project Zomboid",
    "Subnautica 2",
    "The Elder Scrolls IV: Oblivion Remastered",
    "Vintage Story",
    "Youtubers Life",
];

/// One short line for a game card: what the page says can be edited, without asides
/// (parentheses) or notes on how the file is unpacked and checked.
fn card_blurb(what: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0;
    for c in what.replace(['*', '`'], "").chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            c if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let plain = plain.replace("  ", " ").replace(" ,", ",").replace(" ;", ";").replace(" :", ":").replace(", changed in place", "").replace(" changed in place", "");
    let mut w = plain.split(". ").next().unwrap_or("").trim();
    // "Kiryu & Majima: money…" -> "money…"; "A map editor: pan…" keeps its label.
    if let Some((label, rest)) = w.split_once(": ") {
        if label.chars().count() < 30 && !label.contains(',') && !label.starts_with("A ") {
            w = rest;
        }
    }
    let technical = |p: &str| {
        let l = p.to_lowercase();
        ["decrypted", "unpacked", "packed again", "encrypted", "checksum", "scrambled", "aren't mapped", "not yet", "can't be"].iter().any(|t| l.contains(t))
    };
    let parts: Vec<&str> = w.split("; ").map(str::trim).filter(|p| !p.is_empty() && !technical(p)).collect();
    let w = parts.join(", ");
    let w = w.trim_end_matches(['.', ',', ' ', '\u{2026}']);
    const MAX: usize = 64;
    let mut out = if w.chars().count() <= MAX {
        w.to_string()
    } else {
        let cut: String = w.chars().take(MAX).collect();
        let at = cut.rfind([',', ' ']).unwrap_or(cut.len());
        let cut = cut[..at].trim_end_matches([',', ' ', '/']);
        let cut = cut.strip_suffix(" and").or(cut.strip_suffix(" the")).unwrap_or(cut);
        format!("{}\u{2026}", cut.trim_end_matches([',', ' ']))
    };
    if let Some(f) = out.chars().next() {
        out = f.to_uppercase().chain(out.chars().skip(1)).collect();
    }
    out
}

/// Splits README cell text (a little Markdown) at semicolons, or with `sentences` after the full
/// stops that end a sentence, but never inside brackets, `code` or *emphasis*. Pieces are trimmed;
/// empty ones are left out.
fn split_top(s: &str, sentences: bool) -> Vec<&str> {
    const ABBREVIATIONS: [&str; 14] = ["vs", "inc", "dr", "mr", "mrs", "ms", "st", "no", "e.g", "i.e", "etc", "jr", "vol", "approx"];
    let mut out = vec![];
    let (mut depth, mut code, mut em, mut strong) = (0i32, false, false, false);
    let mut start = 0;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'`' => code = !code,
            b'*' if !code && b.get(i + 1) == Some(&b'*') => {
                strong = !strong;
                i += 1;
            }
            b'*' if !code => em = !em,
            b'(' | b'[' if !code => depth += 1,
            b')' | b']' if !code => depth = (depth - 1).max(0),
            c if depth == 0 && !code && !em && !strong => {
                if !sentences && c == b';' {
                    out.push(&s[start..i]);
                    start = i + 1;
                } else if sentences && c == b'.' && b.get(i + 1) == Some(&b' ') && b.get(i + 2).is_some_and(|n| n.is_ascii_uppercase() || *n == b'*' || *n == b'`') {
                    let word = s[start..i].rsplit(' ').next().unwrap_or("").to_lowercase();
                    let short = word.chars().count() == 1 || ABBREVIATIONS.contains(&word.as_str());
                    if !short {
                        out.push(&s[start..=i]);
                        start = i + 2;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[start..]);
    out.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// "*Party*: …" -> ("*Party*", "…"): a short label before the first colon, with no list or aside in it.
fn item_label(item: &str) -> Option<(&str, &str)> {
    let (label, rest) = item.split_once(": ")?;
    (label.chars().count() < 30 && !label.contains([',', '(', ';', '.']) && !rest.trim().is_empty()).then_some((label, rest.trim()))
}

/// What a game page says can be edited, as HTML: the first sentence's semicolon-separated parts as
/// a list (with a label they all share, such as "*Party*:", above it), and any sentences after it
/// as a note. Text with a single part stays a paragraph.
fn what_html(what: &str) -> String {
    // Notes end in a full stop like the sentences before them.
    let stop = |t: String| if t.ends_with(|c: char| c.is_alphanumeric() || c == ')') { t + "." } else { t };
    let sentences = split_top(what, true);
    let Some(first) = sentences.first() else { return String::new() };
    let first = first.strip_suffix('.').unwrap_or(first);
    let mut items = split_top(first, false);
    if items.len() < 2 {
        return format!("<p>{}</p>", md(&stop(what.trim().to_string())));
    }
    let mut lead = String::new();
    if let Some((label, rest)) = item_label(items[0]).filter(|_| items[1..].iter().all(|i| item_label(i).is_none())) {
        lead = format!("<p>{}:</p>\n", md(label));
        items[0] = rest;
    }
    let cap = |t: &str| -> String {
        let word = t.split([' ', ',']).next().unwrap_or("");
        match t.chars().next() {
            Some(c) if c.is_ascii_lowercase() && (word.len() > 2 || word == "a" || word == "an") && word.chars().all(|c| c.is_ascii_lowercase()) => c.to_ascii_uppercase().to_string() + &t[1..],
            _ => t.to_string(),
        }
    };
    let list: String = items.iter().map(|t| format!("<li>{}</li>\n", md(&cap(t.strip_suffix('.').unwrap_or(t))))).collect();
    let note = stop(sentences[1..].join(" "));
    let note = if note.is_empty() { String::new() } else { format!("<p>{}</p>", md(&note)) };
    format!("{lead}<ul>\n{list}</ul>{note}")
}

/// What the app's game search knows a game by besides its name, for the site's own search.
fn search_keys(name: &str) -> String {
    esc(&crate::game_search::site_keys(name))
}

/// The home page's search script without its comments and indentation.
fn search_js() -> String {
    include_str!("site/search.js").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).collect::<Vec<_>>().join("\n")
}

/// The letter a game is listed under, or `None` for digits and signs.
fn first_letter(name: &str) -> Option<char> {
    name.chars().next().and_then(|c| c.to_uppercase().next()).filter(|c| c.is_alphabetic())
}

/// A game's card in the list on the home page, linked to its page if it has one. `console` is the
/// console it is listed under.
fn list_card(g: &GameInfo, what: Option<&str>, console: Option<&str>, page: Option<&str>) -> String {
    let blurb = what.map(card_blurb).filter(|b| !b.is_empty()).map(|b| format!("<small>{}</small>", esc(&b))).unwrap_or_default();
    let tag = if has_screen(g) { "tag screen" } else { "tag" };
    let inner = format!(r#"<span>{}</span>{blurb}<span class="{tag}">{}</span>"#, esc(g.name), level(g).0);
    let inner = match page {
        Some(p) => format!(r#"<a href="{p}/">{inner}</a>"#),
        None => format!("<div>{inner}</div>"),
    };
    let group = match console {
        Some(c) => format!(r#" data-c data-g="{}""#, esc(c)),
        None => String::new(),
    };
    // The genre is what the search box filters on; a console card has its console as well.
    let genre = genre_of(g.name).map(|x| format!(r#" data-t="{}""#, x.0)).unwrap_or_default();
    format!(r#"<li data-k="{}"{group}{genre}>{inner}</li>"#, search_keys(g.name))
}

/// The choices beside the search box: every genre, then every console with games on the site.
fn only_options(consoles: &[usize]) -> String {
    let genres: String = GENRES.iter().map(|g| format!(r#"<option value="{}">{}</option>"#, g.0, esc(g.2))).collect();
    let consoles: String = consoles.iter().filter_map(|&at| crate::games::CONSOLES.get(at)).map(|(c, _)| format!(r#"<option value="{0}">{0}</option>"#, esc(c))).collect();
    format!(r#"<option value="">All games</option><optgroup label="Genre">{genres}</optgroup><optgroup label="Console">{consoles}</optgroup>"#)
}

fn level(g: &GameInfo) -> (&'static str, &'static str) {
    if has_screen(g) {
        ("Dedicated editor", "A dedicated editor laid out for this game, with names for its items and values.")
    } else if g.support.starts_with("Binary saves") {
        // Paradox games: the catalog text says what is and isn't named.
        ("Values editor", g.support)
    } else if g.support.starts_with("Hex") || g.support.starts_with("Unpacked") {
        ("Value search", "Find a number you know (money, ammo, experience), or one you don't by how it changes between saves, and change it. The save is shown as raw data: there is no dedicated editor for this game yet.")
    } else {
        ("Values editor", "Every value in the save, by name, with a filter. There is no dedicated editor for this game yet.")
    }
}

const STYLE: &str = r#":root{--bg:#0d111f;--bg2:#131930;--card:#161d36;--line:#27304d;--text:#eaeefb;--muted:#9ba6c6;--accent:#ffc247;--focus:#ffc247;--on-accent:#1a1400;--accent2:#9fb0ff;--track:#232c4b;--shadow:0 18px 50px rgba(0,0,0,.45);--r:14px;--head:ui-rounded,"SF Pro Rounded","Hiragino Maru Gothic ProN","Arial Rounded MT Bold","Segoe UI Variable Display","Segoe UI",system-ui,sans-serif}
html[data-theme="light"]{color-scheme:light;--bg:#eef1f8;--bg2:#e3e8f4;--card:#fff;--line:#d3daea;--text:#121a30;--muted:#4f5b78;--accent:#f2a900;--focus:#2a45d6;--on-accent:#1a1400;--accent2:#2a45d6;--track:#dbe1f1;--shadow:0 18px 40px rgba(30,45,100,.14)}
:root{color-scheme:dark}
.theme-btn{white-space:nowrap;background:none;border:1px solid var(--line);color:var(--muted);font:600 .9rem/1 system-ui,sans-serif;padding:8px 12px;border-radius:10px;cursor:pointer;min-height:36px}.theme-btn:hover{color:var(--text);border-color:var(--accent)}.theme-btn:focus-visible{outline:3px solid var(--focus);outline-offset:3px}
*{box-sizing:border-box}html{scroll-behavior:smooth}
body{margin:0;background:var(--bg);color:var(--text);font:16px/1.65 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;-webkit-text-size-adjust:100%}
a{color:var(--accent2);text-underline-offset:3px}a:focus-visible,summary:focus-visible,input:focus-visible,.btn:focus-visible{outline:3px solid var(--focus);outline-offset:3px;border-radius:8px}
main,header .in,footer .in{max-width:1040px;margin:0 auto;padding:0 20px}
header{position:sticky;top:0;z-index:5;background:color-mix(in srgb,var(--bg) 88%,transparent);backdrop-filter:blur(10px);border-bottom:1px solid var(--line)}
header .in{display:flex;align-items:center;gap:4px 16px;min-height:60px;flex-wrap:wrap;padding-top:6px;padding-bottom:6px}
.skip{position:absolute;left:12px;top:-80px;z-index:10;background:var(--accent);color:var(--on-accent);font-weight:700;padding:10px 16px;border-radius:10px;text-decoration:none}.skip:focus{top:12px;outline:3px solid var(--focus);outline-offset:3px}main:focus{outline:none}
header .brand{font:800 1.1rem/1 var(--head);color:var(--text);text-decoration:none;letter-spacing:-.01em;display:flex;align-items:center;gap:10px}
header .brand img{width:26px;height:26px;border-radius:6px;flex:none}
header nav{margin-left:auto;display:flex;flex-wrap:wrap;justify-content:flex-end;align-items:center;gap:0 20px}header nav a{color:var(--muted);text-decoration:none;font-weight:600;font-size:.95rem;padding:11px 2px;display:inline-block;white-space:nowrap}header nav a:hover{color:var(--text)}
h1{font:800 clamp(2rem,5vw,3.3rem)/1.08 var(--head);letter-spacing:-.025em;margin:0 0 16px;text-wrap:balance}
h2{font:800 1.55rem/1.2 var(--head);letter-spacing:-.015em;margin:48px 0 14px;padding-left:14px;border-left:5px solid var(--accent)}h3{font:700 1.15rem var(--head);margin:28px 0 8px}
p,li{max-width:70ch}
.hero{display:grid;grid-template-columns:minmax(0,1.15fr) minmax(0,.85fr);gap:40px;align-items:center;padding:56px 0 28px}
.hero.game{grid-template-columns:1fr;padding:44px 0 12px}
.lead{font-size:1.18rem;color:var(--muted);max-width:60ch}
.badges{display:flex;gap:8px;flex-wrap:wrap;margin:20px 0}.badge{border:1px solid var(--line);background:var(--card);border-radius:8px;padding:3px 12px;font-size:.88rem;color:var(--muted)}
.badge.ok{border-color:var(--accent);color:var(--text);font-weight:600}
.badge.free{background:var(--accent);border-color:var(--accent);color:var(--on-accent);font-weight:700}
.btn{display:inline-block;background:var(--accent);color:var(--on-accent);text-decoration:none;font-weight:800;padding:13px 24px;border-radius:12px;margin:8px 10px 8px 0;box-shadow:0 3px 0 rgba(0,0,0,.28);transition:transform .12s,box-shadow .12s}
.btn:hover{transform:translateY(-1px);box-shadow:0 5px 0 rgba(0,0,0,.28)}.btn:active{transform:translateY(2px);box-shadow:0 1px 0 rgba(0,0,0,.28)}
.btn.alt{background:var(--card);color:var(--text);border:1px solid var(--line);box-shadow:none}
.mock{background:var(--card);border:1px solid var(--line);border-radius:var(--r);box-shadow:var(--shadow);overflow:hidden;font-family:ui-monospace,"SF Mono",Consolas,monospace}
.mock .bar{display:flex;gap:6px;padding:10px 14px;background:var(--bg2);border-bottom:1px solid var(--line)}.mock .bar i{width:10px;height:10px;border-radius:50%;background:var(--line)}
.mock .row{padding:14px 18px;border-bottom:1px solid var(--line)}.mock .row:last-child{border:0}
.mock .k{display:flex;justify-content:space-between;font-size:.92rem;color:var(--muted)}.mock .k b{color:var(--text);font-weight:700}
.hero-shot{margin:0;min-width:0}.hero-shot .frame{position:relative;aspect-ratio:640/540;overflow:hidden;border:1px solid var(--line);border-radius:var(--r);box-shadow:var(--shadow);background:var(--bg2)}
.hero-shot .slide{position:absolute;inset:0;display:block;opacity:0;visibility:hidden;transition:opacity .6s,visibility 0s .6s}.hero-shot .slide.on{opacity:1;visibility:visible;transition:opacity .6s}
.hero-shot img{display:block;width:100%;height:100%;object-fit:cover;object-position:top left}.hero-shot .slide:focus-visible{outline:3px solid var(--focus);outline-offset:-3px;border-radius:var(--r)}
.hero-shot figcaption{margin-top:10px;color:var(--muted);font-size:.9rem}.hero-shot .picks{display:flex;flex-wrap:wrap;gap:6px}.hero-shot [hidden]{display:none}
.hero-shot button{font:600 .85rem/1 system-ui,sans-serif;color:var(--muted);background:var(--card);border:1px solid var(--line);border-radius:99px;padding:8px 14px;min-height:36px;cursor:pointer}.hero-shot button:hover{color:var(--text);border-color:var(--accent)}.hero-shot button[aria-pressed="true"]{color:var(--on-accent);background:var(--accent);border-color:var(--accent)}.hero-shot button:focus-visible{outline:3px solid var(--focus);outline-offset:3px}
@media (prefers-reduced-motion:reduce){html{scroll-behavior:auto}.btn,.hero-shot .slide,.hero-shot .slide.on{transition:none}}
.card{background:var(--card);border:1px solid var(--line);border-radius:var(--r);padding:18px 22px;margin:16px 0}
code{background:var(--bg2);border:1px solid var(--line);border-radius:6px;padding:1px 6px;font-size:.88em;word-break:break-all}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:12px;padding:0;list-style:none}
.grid li{margin:0;display:flex;max-width:none}
.grid a,.grid div{flex:1;display:flex;flex-direction:column;gap:2px;background:var(--card);border:1px solid var(--line);border-radius:12px;padding:12px 14px 10px;color:var(--text);text-decoration:none;line-height:1.35;font-weight:700;transition:transform .12s,border-color .12s}
.grid a:hover,.grid a:focus-visible{border-color:var(--accent);transform:translateY(-2px)}.grid small{display:block;color:var(--muted);font-size:.85rem;font-weight:400}
.grid .tag{align-self:flex-start;margin-top:auto;font-size:.76rem;font-weight:600;color:var(--muted);padding:2px 8px;margin-top:8px;border-radius:6px;background:var(--bg2)}.grid .tag.screen{background:var(--accent);color:var(--on-accent)}
.empty{color:var(--muted);display:none}
details#all{margin:12px 0}details#all>summary{cursor:pointer;display:inline-block;padding:11px 18px;border:1px solid var(--line);border-radius:12px;background:var(--card);font-weight:700;list-style:none}
details#all>summary::-webkit-details-marker,details.letter>summary::-webkit-details-marker{display:none}details#all>summary::before{content:"\25B8";display:inline-block;margin-right:8px;transition:transform .15s}
details#all[open]>summary::before{transform:rotate(90deg)}details#all>summary:hover{border-color:var(--accent)}
details.letter{margin:10px 0;border-top:1px solid var(--line)}details.letter>summary{cursor:pointer;font:800 1.2rem var(--head);padding:12px 0;list-style:none}details.letter>summary::before{content:"\25B8";display:inline-block;width:1.2em;color:var(--accent);transition:transform .15s}details.letter[open]>summary::before{transform:rotate(90deg)}details.letter>summary span{color:var(--muted);font:400 .95rem system-ui}
.find{display:flex;flex-wrap:wrap;gap:10px}#note{color:var(--muted);margin:12px 0}#note:empty{display:none}#only{max-width:100%;padding:12px 14px;border-radius:12px;border:1px solid var(--line);background:var(--card);color:var(--text);font:inherit;font-size:1rem}
#q{width:100%;max-width:440px;padding:12px 16px;border-radius:12px;border:1px solid var(--line);background:var(--card);color:var(--text);font:inherit;font-size:1rem}
ol li,ul li{margin:6px 0}
.what>:first-child{margin-top:0}.what>:last-child{margin-bottom:0}.what>p{margin:0 0 6px}.what ul{margin:0;padding-left:1.3em}.what li{margin:5px 0}.what li::marker{color:var(--accent)}.what ul+p{margin:14px 0 0;color:var(--muted);font-size:.95rem}
h2 .ver{display:block;font:600 .85rem/1.4 system-ui,sans-serif;color:var(--muted);letter-spacing:.02em;margin-bottom:4px}
h1,h2,h3,[id]{scroll-margin-top:112px}
@media (min-width:761px) and (max-width:1100px){header{position:static}h1,h2,h3,[id]{scroll-margin-top:12px}header nav{order:3;flex-basis:100%;margin-left:0;justify-content:flex-start}header .theme-btn{order:2;margin-left:auto}}
@media (max-width:600px){.shot{max-width:340px}}
.feature{background:var(--card);border:1px solid var(--line);border-left:4px solid var(--accent);border-radius:var(--r);padding:8px 24px 16px;margin:8px 0 24px}.feature h2{margin-top:16px}
.dl-more{margin:4px 0 0;font-size:.92rem;color:var(--muted);line-height:1.9}.dl-more span{font-weight:600;margin-right:4px}.dl-more a{white-space:nowrap}
.shot{margin:32px auto;max-width:760px}.shot img{display:block;width:100%;max-width:100%;height:auto;border:1px solid var(--line);border-radius:var(--r);box-shadow:var(--shadow)}.shot figcaption{color:var(--muted);font-size:.9rem;margin-top:8px}
.gshot{margin:24px 0}.gshot img{display:block;width:100%;height:auto;border:1px solid var(--line);border-radius:var(--r);box-shadow:var(--shadow)}.gshot figcaption{color:var(--muted);font-size:.9rem;margin-top:8px}
footer{border-top:1px solid var(--line);margin-top:64px;color:var(--muted);font-size:.9rem}footer .in{padding:24px 20px}
@media (max-width:760px){.hero{grid-template-columns:1fr;gap:28px;padding-top:32px}header nav{margin-left:0;gap:4px 14px;flex-wrap:wrap;justify-content:flex-start}header nav a{padding:6px 2px}header .in{padding-top:8px;padding-bottom:8px;gap:6px}header{position:static}h1,h2,h3,[id]{scroll-margin-top:12px}}
@media (max-width:760px){header nav{order:3;flex-basis:100%}header .theme-btn{order:2;margin-left:auto}}
@media (max-width:400px){header .brand{font-size:1rem}}
"#;

const DOWNLOAD_BUTTON: &str = r#"<a class="btn" href="https://github.com/Lucasifium/universal-save-editor/releases/latest">Download for free</a>"#;
/// How every page's main download button starts (its text differs by language).
const DOWNLOAD_BUTTON_OPEN: &str = r#"<a class="btn" href="https://github.com/Lucasifium/universal-save-editor/releases/latest">"#;
const RELEASES: &str = "https://github.com/Lucasifium/universal-save-editor/releases";
const DISCUSSIONS: &str = "https://github.com/Lucasifium/universal-save-editor/discussions";
const IN_GAME_REPORT: &str = "https://github.com/Lucasifium/universal-save-editor/issues/new?template=worked-in-game.yml";
/// Games reported to work in the game itself (data/confirmed-in-game.txt, one name per line).
const CONFIRMED_IN_GAME: &str = include_str!("../../../data/confirmed-in-game.txt");

fn confirmed_in_game(name: &str) -> bool {
    CONFIRMED_IN_GAME.lines().map(str::trim).any(|l| !l.starts_with('#') && l == name)
}

fn url_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The "did it work in game?" box at the end of a game page.
fn in_game_html(name: &str) -> String {
    let done = if confirmed_in_game(name) { "<p>Edited saves of this game have been reported to load and work in the game.</p>" } else { "" };
    format!(
        r#"<h2>Did it work in your game?</h2>
<div class="card">{done}<p>Tried an edit in {n}? <a href="{IN_GAME_REPORT}&amp;game={q}">Tell us whether it worked</a>. It takes a minute, and no save is sent.</p></div>
"#,
        n = esc(name),
        q = url_encode(name),
    )
}

const REPORT: &str = "https://github.com/Lucasifium/universal-save-editor/issues/new/choose";

/// The direct downloads of the current version: (id, label, file name ending).
const DOWNLOADS: &[(&str, &str, &str)] = &[
    ("win-x64", "Windows (64-bit)", "windows-x64.exe"),
    ("win-arm64", "Windows on ARM", "windows-arm64.exe"),
    ("linux-x64", "Linux (64-bit)", "linux-x64.tar.gz"),
    ("linux-arm64", "Linux on ARM", "linux-arm64.tar.gz"),
    ("macos", "macOS", "macos.zip"),
    ("android", "Android", "android.apk"),
];

fn download_url(end: &str) -> String {
    let v = version();
    format!("{RELEASES}/download/v{v}/UniversalSaveEditor-{v}-{end}")
}

/// Turns a page's main "Download for free" button into the Windows download, with every other
/// download (and all releases) listed under the buttons. The script picks the visitor's system
/// and, once the latest release is known, points the links at its files.
fn with_downloads(body: &str, c: &Chrome) -> String {
    let Some(at) = body.find(DOWNLOAD_BUTTON_OPEN) else { return body.to_string() };
    let button_len = body[at..].find("</a>").map_or(0, |i| i + 4);
    let main = format!(r#"<a class="btn" data-dl-main href="{}">{}</a>"#, download_url(DOWNLOADS[0].2), c.dl_windows);
    let links: String = DOWNLOADS
        .iter()
        .map(|(id, label, end)| format!(r#"<a data-dl="{id}" data-end="{end}" href="{}">{label}</a>"#, download_url(end)))
        .collect::<Vec<_>>()
        .join(" · ");
    let more = format!(
        r#"<p class="dl-more" id="download"><span>{version}</span> {links}<br><a href="{RELEASES}">{all}</a><br><small>{free}</small></p>"#,
        version = c.dl_version.replace("{0}", version()),
        all = c.dl_all,
        free = c.dl_free,
    );
    let after = at + button_len;
    let close = body[after..].find("</div>").map_or(body.len(), |i| after + i);
    format!("{}{main}{}{more}{}", &body[..at], &body[after..close], &body[close..])
}

const DOWNLOAD_SCRIPT: &str = r#"<script>(function(){var m=document.querySelectorAll('[data-dl-main]');if(!m.length)return;var ua=navigator.userAgent,d=navigator.userAgentData,p=((d&&d.platform)||navigator.platform||'')+' '+ua;var os=/iPhone|iPad/i.test(ua)?null:/Android/i.test(ua)?'android':/Win/i.test(p)?'win':/Mac/i.test(p)?'mac':/Linux|X11|CrOS/i.test(p)?'linux':null;var arch=/arm|aarch64/i.test(p)?'arm64':'x64';function pick(){if(!os)return;var a=document.querySelector('[data-dl="'+(os==='mac'?'macos':os==='android'?os:os+'-'+arch)+'"]');if(!a)return;m.forEach(function(b){b.href=a.href;b.textContent='Download for '+a.textContent})}if(d&&d.getHighEntropyValues){d.getHighEntropyValues(['architecture']).then(function(v){if(v.architecture)arch=v.architecture==='arm'?'arm64':'x64';pick()},pick)}else pick();if(window.fetch)fetch('https://api.github.com/repos/Lucasifium/universal-save-editor/releases/latest').then(function(r){return r.ok?r.json():null}).then(function(j){if(!j||!j.assets)return;document.querySelectorAll('[data-dl]').forEach(function(a){j.assets.forEach(function(x){if(x.name.slice(-a.dataset.end.length)===a.dataset.end)a.href=x.browser_download_url})});var s=document.querySelector('.dl-more span');if(s&&j.tag_name)s.textContent='Version '+j.tag_name.replace(/^v/,'')+':';pick()}).catch(function(){})})()</script>"#;

fn page(title: &str, desc: &str, path: &str, body: &str, schema: &str) -> String {
    page_in(&Chrome::english(path), title, desc, path, body, schema, &[])
}

/// What a page's frame says (menu, footer, theme button, download labels), which differs by
/// language, and where the site's root is from the page.
pub(super) struct Chrome {
    pub html_lang: String,
    /// Path from the page up to the site's root: "./", "../", "../../".
    pub root: String,
    pub brand_href: String,
    pub games: String,
    pub games_href: String,
    pub save_manager: String,
    pub whats_new: String,
    pub browser: String,
    pub download: String,
    pub source: String,
    pub light: String,
    pub dark: String,
    pub to_light: String,
    pub to_dark: String,
    /// The footer's text and links, as HTML.
    pub footer: String,
    pub og_alt: String,
    pub dl_windows: String,
    /// "Version {0}:" and the label the script puts on the main button ("Download for ").
    pub dl_version: String,
    pub dl_for: String,
    pub dl_all: String,
    /// The line under the download links saying the editor costs nothing.
    pub dl_free: String,
    /// The link that jumps past the menu to the page's content.
    pub skip: String,
}

impl Chrome {
    fn english(path: &str) -> Chrome {
        let root = "../".repeat(path.split('/').filter(|p| !p.is_empty()).count());
        let root = if root.is_empty() { "./".to_string() } else { root };
        Chrome {
            html_lang: "en".into(),
            brand_href: root.clone(),
            games: "Games".into(),
            games_href: format!("{root}#games"),
            save_manager: "Save manager".into(),
            whats_new: "What's new".into(),
            browser: "Online editor".into(),
            download: "Download".into(),
            source: "Source".into(),
            light: "Light theme".into(),
            dark: "Dark theme".into(),
            to_light: "Switch to light theme".into(),
            to_dark: "Switch to dark theme".into(),
            footer: format!(r#"Universal Save Editor is free and open source under the GPL-3.0. It isn't affiliated with any game developer or publisher, and game names and trademarks belong to their owners.<br><a href="{root}app/">Save editor online</a> · <a href="{root}faq/">FAQ</a> · <a href="{DISCUSSIONS}">Questions and ideas</a> · <a href="{REPORT}">Report a problem</a> · <a href="{root}whats-new/">What's new</a> · <a href="{RELEASES}">All versions and release notes</a> · <a href="{REPO}">Source code on GitHub</a> · <a href="{root}code-signing/">Code signing policy</a>"#),
            og_alt: format!("Universal Save Editor: free, offline save editor for {}", crate::games::count_label()),
            dl_windows: "Download for Windows".into(),
            dl_version: "Version {0}:".into(),
            dl_for: "Download for ".into(),
            dl_all: "All versions and release notes".into(),
            dl_free: "This editor is free. If someone charged you for it, you paid for something that costs nothing. Official downloads are only on this site and on GitHub.".into(),
            skip: "Skip to content".into(),
            root,
        }
    }
}

/// A page in the site's frame. `alternates` are the same page in other languages: (hreflang, address).
pub(super) fn page_in(c: &Chrome, title: &str, desc: &str, path: &str, body: &str, schema: &str, alternates: &[(String, String)]) -> String {
    let body = with_downloads(body, c);
    let footer = if alternates.len() > 1 {
        let links: Vec<String> = alternates.iter().filter(|(l, _)| l != "x-default").filter_map(|(l, u)| Some(format!(r#"<a href="{u}" hreflang="{l}" lang="{l}">{}</a>"#, lang::display_name(l)?))).collect();
        format!("{}<br>{}", c.footer, links.join(" · "))
    } else {
        c.footer.clone()
    };
    let alt_links: String = alternates.iter().map(|(l, u)| format!("<link rel=\"alternate\" hreflang=\"{l}\" href=\"{u}\">\n")).collect();
    let has_dl = body.contains("data-dl-main");
    format!(
        r##"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{t}</title>
<meta name="description" content="{d}">
<link rel="canonical" href="{SITE}/{path}">
{alt_links}<meta property="og:type" content="website">
<meta property="og:site_name" content="Universal Save Editor">
<meta property="og:title" content="{t}">
<meta property="og:description" content="{d}">
<meta property="og:url" content="{SITE}/{path}">
<meta property="og:image" content="{SITE}/social-preview.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{og_alt}">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:image" content="{SITE}/social-preview.png">
<link rel="icon" href="/favicon.ico" sizes="48x48">
<link rel="icon" type="image/png" href="/favicon-48.png" sizes="48x48">
<link rel="icon" type="image/png" href="/favicon-96.png" sizes="96x96">
<link rel="icon" type="image/png" href="/icon-192.png" sizes="192x192">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="manifest" href="{root}site.webmanifest">
<meta name="theme-color" content="#0d111f">
<script>try{{if(localStorage.getItem("use-theme")==="light")document.documentElement.setAttribute("data-theme","light")}}catch(e){{}}</script>
<link rel="stylesheet" href="{root}style.css">
<script type="application/ld+json">{schema}</script>
</head>
<body>
<a class="skip" href="#main">{skip}</a>
<header><div class="in"><a class="brand" href="{brand_href}"><img src="{root}logo-64.png" width="26" height="26" alt="">Universal Save Editor</a><nav><a href="{games_href}">{games}</a><a href="{root}save-manager/">{save_manager}</a><a href="{root}whats-new/">{whats_new}</a><a href="{root}{WEB_APP}">{browser}</a><a href="{dl_nav}">{download}</a><a href="{REPO}">{source}</a></nav><button type="button" class="theme-btn" id="theme-toggle" aria-label="{to_light}">{light}</button></div></header>
<main id="main" tabindex="-1">
{body}
</main>
<footer><div class="in">{footer}</div></footer>
{script}
<script>(function(){{var b=document.getElementById("theme-toggle"),h=document.documentElement,m=document.querySelector('meta[name="theme-color"]');if(!b)return;function paint(){{var l=h.getAttribute("data-theme")==="light";b.textContent=l?{dark_js}:{light_js};b.setAttribute("aria-label",l?{to_dark_js}:{to_light_js});if(m)m.setAttribute("content",l?"#eef1f8":"#0d111f")}}b.addEventListener("click",function(){{var l=h.getAttribute("data-theme")==="light";if(l)h.removeAttribute("data-theme");else h.setAttribute("data-theme","light");try{{localStorage.setItem("use-theme",l?"dark":"light")}}catch(e){{}}paint()}});paint()}})();</script>
</body>
</html>
"##,
        t = esc(title),
        d = esc(desc),
        lang = c.html_lang,
        root = c.root,
        brand_href = c.brand_href,
        games_href = c.games_href,
        games = c.games,
        save_manager = c.save_manager,
        whats_new = c.whats_new,
        browser = c.browser,
        download = c.download,
        source = c.source,
        skip = c.skip,
        light = c.light,
        to_light = c.to_light,
        footer = footer,
        og_alt = esc(&c.og_alt),
        light_js = serde_json::to_string(&c.light).unwrap_or_default(),
        dark_js = serde_json::to_string(&c.dark).unwrap_or_default(),
        to_light_js = serde_json::to_string(&c.to_light).unwrap_or_default(),
        to_dark_js = serde_json::to_string(&c.to_dark).unwrap_or_default(),
        dl_nav = if has_dl { "#download".to_string() } else { format!("{}#download", c.root) },
        script = if has_dl { download_script(c) } else { String::new() },
    )
}

/// A text as a JavaScript string in single quotes.
fn js_str(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// The download script with its two texts in the page's language.
fn download_script(c: &Chrome) -> String {
    let (pre, post) = c.dl_version.split_once("{0}").unwrap_or((&c.dl_version, ""));
    DOWNLOAD_SCRIPT
        .replace("'Download for '", &js_str(&c.dl_for))
        .replace("'Version '+j.tag_name.replace(/^v/,'')+':'", &format!("{}+j.tag_name.replace(/^v/,'')+{}", js_str(pre), js_str(post)))
}

fn schema(name: &str, desc: &str, url: &str) -> String {
    serde_json::json!({
        "@context": "https://schema.org",
        "@type": "SoftwareApplication",
        "name": name,
        "description": desc,
        "url": url,
        "applicationCategory": "UtilitiesApplication",
        "operatingSystem": "Windows, Linux, macOS, Android, web browser",
        "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
        "isAccessibleForFree": true,
        "image": format!("{SITE}/social-preview.png"),
        "license": "https://www.gnu.org/licenses/gpl-3.0.html",
        "downloadUrl": DOWNLOAD,
    })
    .to_string()
    .replace("</", "<\\/")
}

/// The site's name and, on game pages, the page's place in the site.
fn website_schema(app: &str, crumb: Option<(&str, &str)>) -> String {
    let mut app: serde_json::Value = serde_json::from_str(app).unwrap();
    app.as_object_mut().unwrap().remove("@context");
    app["isPartOf"] = serde_json::json!({"@id": format!("{SITE}/#website")});
    let mut graph = vec![serde_json::json!({
                "@type": "WebSite",
                "@id": format!("{SITE}/#website"),
                "url": format!("{SITE}/"),
                "name": "Universal Save Editor",
                "alternateName": ["Universal Save Editor (offline)", "Offline Universal Save Editor"],
                "inLanguage": "en"
            }), app];
    if let Some((name, url)) = crumb {
        graph.push(serde_json::json!({
            "@type": "BreadcrumbList",
            "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": "Universal Save Editor", "item": format!("{SITE}/")},
                {"@type": "ListItem", "position": 2, "name": name, "item": url}
            ]
        }));
    }
    serde_json::json!({"@context": "https://schema.org", "@graph": graph})
    .to_string()
    .replace("</", "<\\/")
}

/// What the editor does besides the game screens, for the home page. The translated home pages
/// show the first `lang::FEATURES_SHOWN` items.
pub(super) const FEATURES: &[&str] = &[
    "It lists the games whose saves are on your computer, newest first. It also looks in Steam libraries on other drives, and in the Proton and Wine folders used by Linux and the Steam Deck.",
    "If the game or a cloud sync changes a save after you open it, the editor asks before writing over it.",
    "For games without a dedicated editor, value search finds a number you know, like your gold, or one you don't, like a health bar: save, play, save again and keep what went up or down. An older save can narrow the results too.",
    "You can name the values you found and use those names for every save of that game, or share them with others as a small template file.",
    "Saves from the Xbox app and PC Game Pass open in the same dedicated editors as Steam saves, and can be copied to where the Steam version of the game looks for them.",
    "You can open several saves in tabs and copy a value, or a whole inventory, from one to another.",
    "It can set, add to or multiply many values at once, and keep a set of changes as a preset for your next save.",
    "Menus and messages come in 13 languages and follow your system language.",
    "You can pick the editor's colours from ready-made looks or set your own.",
    "Unity games that keep coins and unlocks in PlayerPrefs, Flash <code>.sol</code> files and Haxe saves open with every value by name.",
    "PlayStation 1 and 2 memory cards, Dreamcast VMU files and Sega Saturn saves open one save at a time and are written back into the card.",
    "About 2,400 PlayStation, PSP, Vita and Dreamcast games have cheat patches from the Apollo collection built in, and encrypted saves from about 80 PS3, PS4, PSP and Vita games open ready to edit.",
    "You can copy a slot inside a save, such as an Elden Ring character or a Final Fantasy VII file.",
    "It can move a save to another Steam account by changing the Steam IDs inside it.",
    "The <em>Save changes?</em> list lets you untick a change to leave it out of this save.",
    "Ctrl+K (Cmd+K on a Mac) searches menu commands, games, recent files and the values of the open save.",
    "You can use the whole program with a game controller, on a Steam Deck or from the couch.",
    "There's a command line with the same checks and backups, and a portable mode for a USB stick.",
    "Saves from many game engines open with their values by name, among them RPG Maker, Ren'Py, Unity, Unreal Engine, Godot, GameMaker, KiriKiri, Twine, TyranoScript and Naninovel.",
];

fn features_html(items: &[String]) -> String {
    let items: String = items.iter().map(|i| format!("<li>{i}</li>\n")).collect();
    format!("<ul>\n{items}</ul>\n")
}

const SAVE_MANAGER_DESC: &str = "Free, offline save manager for PC games: automatic and named backups, one-click restore, compare, and start a new game without losing your old save.";

fn save_manager_body() -> String {
    format!(
        r#"<section class="hero game"><div><h1>Save manager for your game saves</h1>
<p class="lead">Universal Save Editor keeps backups of your saves on your own computer. Make a named backup before a hard fight or a big choice, restore any backup in one click, or put a save aside to start a new game and come back to it later. It works for every game the editor opens, whether or not you edit anything.</p>
<div class="badges"><span class="badge free">Free</span><span class="badge">Offline</span></div>
<a class="btn" href="{DOWNLOAD}">Download for free</a></div>
<div class="mock" aria-hidden="true"><div class="bar"><i></i><i></i><i></i></div><div class="row"><div class="k"><span>Before the final boss</span><b>Named</b></div></div><div class="row"><div class="k"><span>Today 14:02</span><b>Automatic</b></div></div><div class="row"><div class="k"><span>Today 13:47</span><b>Automatic</b></div></div><div class="row"><div class="k"><span>Restore this backup</span><b>&#8634;</b></div></div></div></section>
<h2>What it does</h2>
<h3>Automatic backups</h3>
<p>Every time the editor saves a file, it first backs up the file as it was. The last 30 are kept, and you can change that number in <em>Edit › Preferences</em>.</p>
<h3>Named backups</h3>
<p><em>Backups › Back up now…</em> makes a backup with a name you choose, such as "before the final boss". It's kept until you delete it.</p>
<h3>Restore</h3>
<p>The <em>Save manager</em> button in the toolbar (or <em>Backups › Save manager…</em>) lists every backup of the open save. <em>Restore this backup</em> puts it back, and the current file is backed up first, so a restore can be undone too.</p>
<h3>Quick restore</h3>
<p><em>Backups › Quick restore</em> puts back a recent backup without opening the list.</p>
<h3>Compare</h3>
<p>See what changed between a backup and the current save, byte by byte or value by value.</p>
<h3>Start a new game, keep the old one</h3>
<p>Many games only have one save. <em>Back up and start a new game…</em> makes a named backup and then moves the current save out of the way, so the game starts fresh. Restore the backup whenever you want your old game back.</p>
<h3>If the save is gone</h3>
<p><em>Recent files</em> offers <em>Restore a backup…</em> even when the save itself no longer exists.</p>
<h3>Whole save folders</h3>
<p>For games that keep one save as several files or a folder, <em>Whole save folder</em> in the save manager backs up every file in the save's folder as one backup, and restoring puts the folder back exactly as it was (the folder as it is now is backed up first). These backups are kept in the editor's own folder, never in the game's save folder.</p>
<h3>Check your backups</h3>
<p><em>Check backups</em> reads every backup of the open save and marks any that are damaged or read differently from the save, so you know they can still be restored.</p>
<h3>Move them to a new PC</h3>
<p><em>Export backups…</em> puts every backup of a save into one zip file, and <em>Import backups…</em> adds them back on another computer. Importing never replaces a backup or touches the save.</p>
<h3>See and limit the space</h3>
<p><em>Backups › Backup space…</em> shows how much room the backups of every save take, deletes automatic backups older than an age you pick, and can keep all backups under a size limit. Named backups and the newest automatic backup of each save are always kept.</p>
<h2>Where the backups are kept</h2>
<div class="card"><p>Next to each save, in a folder of its own: <code>Save Editor Backups/&lt;file name&gt;/</code>. The backups have a <code>.sebak</code> extension, so no game loads them or writes over them. If the save's folder can't be written to, they go to the editor's own folder instead. Saves from the Xbox app (PC Game Pass) are backed up in the editor's own folder, so nothing is added to the folder the Xbox app syncs. You can also choose another folder, such as a synced folder or another drive.</p></div>
<h2>Why you can trust it with your saves</h2>
<ul>
<li>Every backup and every restore is written to a temporary file, flushed to disk, read back and compared before it replaces anything.</li>
<li>Nothing is replaced if the current save can't be read and backed up first, for example while a game holds it locked.</li>
<li>If the game or a cloud sync changes a save after you opened it, the editor stops and asks before writing.</li>
<li>A save in a Steam Cloud, OneDrive, Dropbox, Google Drive, iCloud or Ubisoft Connect folder is labelled, with a reminder to choose the local copy if the service asks.</li>
<li>Everything stays on your computer. Nothing is uploaded.</li>
</ul>
<p>The save manager is part of the downloaded app for Windows, macOS and Linux. <a href="../{WEB_APP}">The browser version</a> can edit saves but has no save manager (in Chrome and Edge it keeps only the original of a file it saves in place), so keep your own copy when you use it.</p>
<p><a href="../#games">See all {n}</a></p>
"#,
        n = crate::games::count_label(),
    )
}

const WHATS_NEW_DESC: &str = "What changed in each version of Universal Save Editor, the free, offline save editor: new dedicated editors, features and fixes, newest first.";

/// The "What's new" page, from CHANGELOG.md: one section per version, headed by its one-line
/// summary (the `> ` line) where it has one, with its list of changes.
fn whats_new_body(log: &str) -> String {
    let mut out = format!(
        r#"<section class="hero game"><div><h1>What's new</h1>
<p class="lead">What changed in each version of Universal Save Editor, newest first. Every version is free, and the downloads and full release notes are on the <a href="{RELEASES}">releases page</a>.</p>
<a class="btn" href="{DOWNLOAD}">Download for free</a><a class="btn alt" href="../{WEB_APP}">Use it in your browser</a></div></section>
"#
    );
    for block in log.split("\n## ").skip(1) {
        let mut lines = block.lines();
        let version = lines.next().unwrap_or("").trim();
        // Changes not in a numbered version yet stay off the page.
        if version.is_empty() || version.eq_ignore_ascii_case("unreleased") {
            continue;
        }
        let rest: Vec<&str> = lines.collect();
        let id = format!("v{}", version.replace(|c: char| !c.is_ascii_alphanumeric(), "-"));
        match rest.iter().find_map(|l| l.strip_prefix("> ")) {
            Some(summary) => {
                let _ = writeln!(out, r#"<h2 id="{id}"><span class="ver">Version {}</span>{}</h2>"#, esc(version), md(summary.trim()));
            }
            None => {
                let _ = writeln!(out, r#"<h2 id="{id}">Version {}</h2>"#, esc(version));
            }
        }
        let mut open = false;
        for l in rest.iter().map(|l| l.trim_end()) {
            if let Some(item) = l.strip_prefix("- ") {
                if !open {
                    out.push_str("<ul>\n");
                    open = true;
                }
                let _ = writeln!(out, "<li>{}</li>", md(item.trim()));
                continue;
            }
            if l.starts_with("> ") || (l.is_empty() && open) {
                continue;
            }
            if open {
                out.push_str("</ul>\n");
                open = false;
            }
            if let Some(h) = l.strip_prefix("### ") {
                let _ = writeln!(out, "<h3>{}</h3>", md(h.trim()));
            } else if !l.is_empty() {
                let _ = writeln!(out, "<p>{}</p>", md(l.trim()));
            }
        }
        if open {
            out.push_str("</ul>\n");
        }
    }
    let _ = write!(out, r#"<p><a href="{RELEASES}">All versions and release notes</a> · <a href="../#games">See all {}</a></p>
"#, crate::games::count_label());
    out
}

/// The name a guide page of its own goes by in the page queue (`SITE_SKIP`).
fn guide_queue_name(g: &guides::Guide) -> String {
    format!("{} games", g.engine)
}

/// Where an engine's saves live, as a list.
fn guide_where_html(g: &guides::Guide) -> String {
    let rows: String = g.where_rows.iter().map(|(os, path)| format!("<li><strong>{}:</strong> <code>{}</code></li>\n", esc(os), esc(path))).collect();
    format!("<ul>\n{rows}</ul>\n")
}

/// An engine guide inside the page of the catalog game it belongs to.
fn guide_block(g: &guides::Guide) -> String {
    format!(
        "<h2 id=\"{}\">{} saves: a guide</h2>\n<h3>Where the files are</h3>\n{}{}\n",
        g.anchor,
        esc(g.engine),
        guide_where_html(g),
        g.body
    )
}

/// The page of an engine guide that has no catalog entry: what the engine's saves are and how to
/// edit one, in the layout of a game page.
fn guide_page_body(g: &guides::Guide, skip: &[String]) -> String {
    let faq: String = g.faq.iter().map(|(q, a)| format!("<h3>{q}</h3>\n<p>{a}</p>\n")).collect();
    let faq = if faq.is_empty() { faq } else { format!("<h2>Questions about {} saves</h2>\n{faq}", esc(g.engine)) };
    let others: String = guides::GUIDES
        .iter()
        .filter(|o| o.anchor != g.anchor && !skip.contains(&o.game.map_or_else(|| guide_queue_name(o), String::from)))
        .map(|o| match o.game {
            Some(name) => format!(r#"<li><a href="../{}-save-editor/#{}"><span>{}</span><small>{}</small></a></li>"#, slug(&search_name(name)), o.anchor, esc(o.engine), esc(o.blurb)),
            None => format!(r#"<li><a href="../{}/"><span>{}</span><small>{}</small></a></li>"#, o.slug, esc(o.engine), esc(o.blurb)),
        })
        .collect();
    format!(
        r#"<section class="hero game"><div><h1>{engine} save editor</h1>
<p class="lead">{lead}</p>
<div class="badges"><span class="badge free">Free</span><span class="badge">Offline</span></div>
{DOWNLOAD_BUTTON}<a class="btn alt" href="../{WEB_APP}">Use it in your browser</a></div></section>
<h2 id="{anchor}">Where {engine} saves live</h2>
{where_list}{body}
<h2>How to edit a {engine} save</h2>
<ol>
<li><a href=#download>Download the editor</a> and run it, or <a href="../{WEB_APP}">open it in your browser</a>.</li>
<li>Close the game, so it doesn't write over your changes.</li>
<li>Choose <em>Find my game's saves</em> and pick your game, or open the file yourself (or drag it onto the window).</li>
<li>Change what you want, then <em>Save</em>. The editor checks the new file and backs up the old one first.</li>
</ol>
{faq}<p>Questions that apply to every game are answered in the <a href="../faq/">FAQ</a>.</p>
<h2>More guides</h2>
<ul class="grid more">{others}</ul>
<p><a href="../#games">See all {total}</a></p>
"#,
        engine = esc(g.engine),
        lead = format!("{} {FREE_LINE}", g.lead),
        anchor = g.anchor,
        where_list = guide_where_html(g),
        body = g.body,
        total = crate::games::count_label(),
    )
}

const POKEMON_ITEM: &str = r#"<li data-k="pkmn|ポケモン,宝可梦,покемон|pokemon|1" data-t="rpg"><a href="pokemon-save-editor/"><span>Pokémon (Gen 1-9)</span><small>Every mainline game, Red and Blue to Scarlet and Violet: trainer, money, badges, bag, party and PC boxes</small><span class="tag screen">Dedicated editor</span></a></li>"#;

const POKEMON_DESC: &str = "Free, offline Pokémon save editor for every generation, Red and Blue to Scarlet and Violet: trainer, money, badges, bag, party and PC boxes, IVs, EVs and moves.";

fn pokemon_body(rows: &[(String, String)], pages: &[(&str, String)]) -> String {
    let row = |prefix: &str| rows.iter().find(|r| r.0.starts_with(prefix)).map(|r| md(&r.1)).unwrap_or_default();
    let fusion = pages.iter().find(|p| p.0.starts_with("Pokémon Infinite Fusion")).map(|p| format!(r#"<p>Looking for the fan game? <a href="../{}/">Pokémon Infinite Fusion save editor</a>.</p>"#, p.1)).unwrap_or_default();
    format!(
        r#"<section class="hero game"><div><h1>Pokémon save editor</h1>
<p class="lead">Edit the mainline Pokémon games of every generation, from Red and Blue to Scarlet and Violet, with Universal Save Editor. Change your trainer, money and badges, fill your bag, and edit any Pokémon in your party or PC boxes. {FREE_LINE}</p>
<div class="badges"><span class="badge free">Free</span><span class="badge">Offline</span><span class="badge">Dedicated editor</span></div>
<a class="btn" href="{DOWNLOAD}">Download for free</a><a class="btn alt" href="../{WEB_APP}">Use it in your browser</a></div></section>
<h2>Generations I to III</h2>
<p>Red, Blue and Yellow; Gold, Silver and Crystal; Ruby, Sapphire, Emerald, FireRed and LeafGreen.</p>
<div class="card">{gen13}</div>
<h2>Generations IV to IX</h2>
<p>Diamond, Pearl and Platinum; HeartGold and SoulSilver; Black and White, Black 2 and White 2; X and Y; Omega Ruby and Alpha Sapphire; Sun and Moon, Ultra Sun and Ultra Moon; Let's Go, Pikachu! and Let's Go, Eevee!; Sword and Shield; Scarlet and Violet.</p>
<div class="card">{gen49}</div>
<h2>How to edit your Pokémon save</h2>
<ol>
<li>Get the save file. On an emulator, it's the game's save file (often <code>.sav</code>). On a console, back the save up to your computer with a save manager tool first.</li>
<li>Keep a copy of the original somewhere safe.</li>
<li><a href=#download>Download Universal Save Editor</a>, or <a href="../{WEB_APP}">use it in your browser</a>, and open the save (or drag it onto the window).</li>
<li>Change what you want, then <em>Save</em>. The editor checks the new file and, in the downloaded app, backs up the old one first.</li>
<li>Put the edited save back where it came from.</li>
</ol>
<h2>Questions</h2>
<h3>Which games does it open?</h3>
<p>The mainline games listed above. It recognises the game from the save itself, so you don't pick it from a list.</p>
<h3>Will the game still accept the save?</h3>
<p>Yes. The editor saves the file the way the game expects it, and keeps linked values in step: a Pokémon's level sets its experience and stats. Keep a copy of the original anyway.</p>
<h3>Can I use edited Pokémon online?</h3>
<p>No. Edited saves are for single-player play. Don't trade or battle online with edited Pokémon.</p>
<p>Questions that apply to every game are answered in the <a href="../faq/">FAQ</a>.</p>
{fusion}
<p>Pokémon is a trademark of its owners. This editor is not affiliated with or endorsed by them.</p>
<p><a href="../#games">See all {n}</a></p>
"#,
        gen13 = row("Pokémon (Gen I–"),
        gen49 = row("Pokémon (Gen IV–"),
        n = crate::games::count_label(),
    )
}

/// The questions the home page answers, from the FAQ page's list: (question, answer as HTML).
fn home_questions() -> Vec<(String, String)> {
    FAQ[HOME_FAQ].iter().map(|(q, a)| (q.to_string(), faq_answer(a, ""))).collect()
}

/// How many games players have confirmed an edit in.
pub(super) fn confirmed_count() -> usize {
    CONFIRMED_IN_GAME.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).count()
}

/// The texts of "Did it work for you?": heading, the players' reports, and how many games players
/// confirmed (`{0}`, shown once there are any).
pub(super) const REPORTS: [&str; 3] = [
    "Did it work for you?",
    "When you try an edit in your game, the form at the end of that game's page lets you tell us whether it worked.",
    "Players have confirmed {0} games so far.",
];

/// The "Did it work for you?" paragraph as HTML, with its texts passed through `t` (a translation).
pub(super) fn reports_html(t: &dyn Fn(&str) -> String) -> String {
    let confirmed = confirmed_count();
    let mut out = format!("<p>{}", t(REPORTS[1]));
    if confirmed > 0 {
        let _ = write!(out, " {}", t(REPORTS[2]).replace("{0}", &confirmed.to_string()));
    }
    out.push_str("</p>\n");
    out
}

/// The home page's first lines.
pub(super) const HOME_LEAD: &str = "Universal Save Editor opens the save files of PC games so you can change money, levels, items and stats, then save them back. It runs on your own computer, as a download or in your browser.";

/// Said once on the home page and on each game page.
pub(super) const FREE_LINE: &str = "The offline download and the browser version are both free, with no ads or tracking.";

/// The home page's text about the browser version, with `{0}` for its address.
pub(super) const BROWSER_TEXT: &str = "Don't want to install anything? <a href=\"{0}\">The online save editor</a> is the same program, running inside the page on your own computer. It can't look through your folders or keep backups, so open the save yourself and keep a copy. Saving downloads the edited file, and Chrome and Edge can also write it back in place.";

/// The last step of "How to edit a save file".
pub(super) const HOW_SAVE: &str = "Save, then load the save in your game. In the browser version, keep a copy of the original yourself.";

/// The line under the home page's questions, with `{0}` for the FAQ page.
pub(super) const MORE_QUESTIONS: &str = "More questions, from Windows warnings to Scoop, are answered in the <a href=\"{0}\">FAQ</a>.";

/// The home page's list of engine guides (the ones whose own pages are still queued are left out).
fn engine_guides_html(skip: &[String]) -> String {
    let items: String = guides::GUIDES
        .iter()
        .filter(|g| !skip.contains(&g.game.map_or_else(|| guide_queue_name(g), String::from)))
        .map(|g| {
            let href = match g.game {
                Some(name) => format!("{}-save-editor/#{}", slug(&search_name(name)), g.anchor),
                None => format!("{}/", g.slug),
            };
            format!(r#"<li><a href="{href}"><span>{}</span><small>{}</small></a></li>"#, esc(g.engine), esc(g.blurb))
        })
        .collect();
    format!("<h2 id=\"guides\">Engine guides</h2>\n<p>Games built on the same engine keep their saves in much the same way. These guides say where each engine's saves live and what is in them, which helps for games that aren't listed too.</p>\n<ul class=\"grid more\">{items}</ul>\n")
}

/// The home page's structured data: the app with what it does, and the questions answered on the page.
fn home_schema(desc: &str) -> String {
    let mut app: serde_json::Value = serde_json::from_str(&schema("Universal Save Editor", desc, &format!("{SITE}/"))).unwrap();
    app["applicationSubCategory"] = "Game save editor".into();
    app["screenshot"] = format!("{SITE}/screenshot.png").into();
    app["sameAs"] = serde_json::json!([REPO]);
    app["featureList"] = serde_json::json!([
        "Edit money, levels, items, stats and unlocks in game saves",
        "Works offline: saves are never uploaded",
        "Automatic and named backups with one-click restore",
        "Finds the saves of installed games",
        "Value search for games that aren't listed",
        "Runs offline on Windows, Linux, macOS and Android, and online in the browser",
    ]);
    let mut all: serde_json::Value = serde_json::from_str(&website_schema(&app.to_string(), None)).unwrap();
    all["@graph"].as_array_mut().unwrap().push(faq_schema(&format!("{SITE}/"), &home_questions()));
    all.to_string().replace("</", "<\\/")
}

/// The questions every game shares, answered once on the FAQ page: (question, answer as HTML).
/// In the answers `{0}` is the browser version, `{1}` the place to ask for a game, `{2}` the
/// releases page and `{3}` the save manager page, each as seen from the page.
pub(super) const FAQ: &[(&str, &str)] = &[
    ("Does it cost anything?", "No. There's no price, no ads, no account and no paid version. The code is open source under the GPL-3.0."),
    ("Do I have to upload my save?", "No. The download is a program that runs on your own computer, offline. <a href=\"{0}\">The browser version</a> runs inside the page, also on your computer, and never sends the save anywhere."),
    ("Will the game still load an edited save?", "The editor writes the save back in the game's own format and reads the new file back to check it before anything is replaced. The download also backs up the old file first, so if the game doesn't like a change, restore it from <em>Backups</em>. A game can still trip over a value it never expects, like an item you can't have yet, so change a little at a time."),
    ("Does it work on Steam Deck, Linux and Mac?", "Yes. There are downloads for Windows, Linux and macOS. On Linux and the Steam Deck, <em>Find my game's saves</em> also looks in the Proton and Wine folders where Steam Play keeps the saves of Windows games. The downloads also work with a game controller, and the window fits the Deck's screen."),
    ("Is there an Android app?", "Yes, for 64-bit phones and tablets with Android 8 or later. Download the APK, open it on the device and allow the install when Android asks. The app then asks for access to all files, so that it can open saves from emulators and shared folders. Android keeps the private folders of other apps closed, so saves that a phone game keeps there can't be opened."),
    ("Is there an online version of the save editor?", "Yes. <a href=\"{0}\">The online save editor</a> is the same program running in your browser. Nothing is installed and nothing is uploaded."),
    ("Does the save editor work offline?", "Yes. The download edits saves without a connection and only goes online for the optional update check. The browser version needs a connection for the first visit; after that it opens without one."),
    ("What can't the browser version do?", "<a href=\"{0}\">The browser version</a> can't search your folders for saves or back them up, so open the save yourself and keep a copy. Saving downloads the edited file. In Chrome and Edge it can write to the same file instead. After the first visit it works without a connection. Database saves, Flash saves, some compressed saves (Palworld and Hogwarts Legacy among them) and files over 512 MB need the download."),
    ("Can I use edited saves online?", "Keep them to single-player. In online or multiplayer modes an edited save can break the game's rules or get your account flagged."),
    ("My game isn't listed. Can I still edit it?", "Often, yes. Saves in common formats open as a list of named values. For the rest, value search finds a number you know, like your gold, so you can change it. You can also <a href=\"{1}\">ask for the game</a>."),
    ("Why does Windows warn me about the download?", "The downloads aren't code-signed yet, so Windows doesn't recognise them. Click <em>More info</em>, then <em>Run anyway</em>. To check a download, compare it with <code>SHA256SUMS.txt</code> on the <a href=\"{2}\">releases page</a>, using <code>certutil -hashfile &lt;file&gt; SHA256</code> on Windows, <code>shasum -a 256 &lt;file&gt;</code> on macOS or <code>sha256sum &lt;file&gt;</code> on Linux."),
    ("Can I install it with Scoop?", "Yes. Run <code>scoop install https://raw.githubusercontent.com/Lucasifium/universal-save-editor/main/packaging/scoop/universal-save-editor.json</code>. Scoop checks the download and adds a Start menu shortcut, and <code>scoop update universal-save-editor</code> gets new versions."),
    ("Does the program connect to the internet?", "Only to check for updates, and only if you say yes when the start page asks. It then asks GitHub at startup whether there's a newer version and shows a link if there is. Nothing else is sent. You can turn it off in <em>Preferences</em>."),
    ("How do I get a backup back?", "In the download, press <em>Save manager</em> in the toolbar and pick the backup. The save you have now is backed up before it's replaced, so you can go back again. <a href=\"{3}\">More about the save manager</a>."),
    ("Which languages does it come in?", "English, German, Spanish, French, Italian, Polish, Turkish, Russian, Brazilian Portuguese, Japanese, Korean, Simplified Chinese and Traditional Chinese. It follows your system language, and you can change it in <em>Preferences</em>."),
];

/// The FAQ page's title, description, heading and first line.
pub(super) const FAQ_TITLE: &str = "Save Editor FAQ: Cost, Safety, Steam Deck and More | Universal Save Editor";
pub(super) const FAQ_DESC: &str = "Answers about Universal Save Editor that apply to every game: cost, uploads, backups, Steam Deck and Linux, the browser version, online play and Windows warnings.";
pub(super) const FAQ_H1: &str = "Questions about Universal Save Editor";
pub(super) const FAQ_LEAD: &str = "These answers apply to every game. Each game's own page says where its saves are and what you can change.";

/// The questions the home page answers itself; the rest are on the FAQ page. The first one (cost)
/// is left out because the home page's first lines already say it.
pub(super) const HOME_FAQ: std::ops::Range<usize> = 1..4;

/// An FAQ answer with its links filled in; `up` is the way from the page to the site's root.
pub(super) fn faq_answer(a: &str, up: &str) -> String {
    a.replace("{0}", &format!("{up}{WEB_APP}")).replace("{1}", &format!("{REPO}/issues")).replace("{2}", RELEASES).replace("{3}", &format!("{up}save-manager/"))
}

/// Questions and answers as HTML.
pub(super) fn qa_html(qa: &[(String, String)]) -> String {
    qa.iter().map(|(q, a)| format!("<h3>{q}</h3>\n<p>{a}</p>\n")).collect()
}

/// HTML as plain text: tags dropped, the few entities the answers use turned back into characters.
fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// Structured data for a page of questions, with the answers as plain text.
pub(super) fn faq_schema(url: &str, qa: &[(String, String)]) -> serde_json::Value {
    serde_json::json!({
        "@type": "FAQPage",
        "@id": format!("{url}#questions"),
        "mainEntity": qa.iter().map(|(q, a)| serde_json::json!({
            "@type": "Question",
            "name": q,
            "acceptedAnswer": {"@type": "Answer", "text": plain_text(a)}
        })).collect::<Vec<_>>()
    })
}

/// Rewrites "N+ PC games and M+ console games" to the catalog's counts, each rounded down to ten.
fn with_game_count(text: &str) -> String {
    const MID: &str = "+ PC games and ";
    const TAIL: &str = "+ console games";
    let digits_before = |s: &str| s.len() - s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(MID) {
        let after = &rest[i + MID.len()..];
        let console = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let pc = digits_before(&rest[..i]);
        if pc > 0 && console > 0 && after[console..].starts_with(TAIL) {
            out.push_str(&rest[..i - pc]);
            out.push_str(&crate::games::count_label());
            rest = &after[console + TAIL.len()..];
        } else {
            out.push_str(&rest[..i + MID.len()]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The consoles a README row's game is for: from its own name, or else from the registry entry it
/// names ("Mario Kart 7" is "Mario Kart 7 (3DS, decrypted saves)").
fn row_consoles(name: &str) -> Vec<&'static str> {
    let own = crate::games::consoles_of(name);
    if !own.is_empty() {
        return own;
    }
    // The PC game keeps its row when a console version has the same name.
    if GAMES.iter().any(|g| g.name == name) {
        return own;
    }
    let lower = name.to_lowercase();
    GAMES
        .iter()
        .find(|g| {
            let n = g.name.to_lowercase();
            n.strip_prefix(&lower).is_some_and(|rest| rest.starts_with(" ("))
        })
        .map(|g| crate::games::consoles_of(g.name))
        .unwrap_or_default()
}

/// The README's "Dedicated editors" section as one collapsible table per first letter (digits and
/// symbols under #) for PC games, then one per console for console games, rows sorted by name.
/// Rows added anywhere in the section, in any order, are folded into their group and listed once; `build_site`
/// rewrites the README with this.
fn group_readme_screens(text: &str) -> String {
    let Some(at) = text.find("## Dedicated editors") else { return text.to_string() };
    let end = text[at..].find("\n## ").map_or(text.len(), |e| at + e);
    let section = &text[at..end];
    let intro: Vec<&str> = section.lines().take_while(|l| !l.starts_with("<details") && !l.starts_with('|')).collect();
    let mut rows: Vec<(char, String, &str)> = vec![];
    let mut console_rows: Vec<(usize, String, &str)> = vec![];
    for l in section.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| Game |")) {
        let raw = l[2..].split(" | ").next().unwrap_or("").trim();
        let name = raw.to_lowercase();
        let consoles = row_consoles(raw);
        if consoles.is_empty() {
            let c = name.chars().next().and_then(|c| c.to_uppercase().next()).filter(|c| c.is_alphabetic()).unwrap_or('#');
            rows.push((c, name.clone(), l));
        }
        for c in consoles {
            let at = crate::games::CONSOLES.iter().position(|(n, _)| *n == c).unwrap_or(usize::MAX);
            console_rows.push((at, name.clone(), l));
        }
    }
    rows.sort_by(|a, b| ((a.0 != '#'), a.0, &a.1).cmp(&((b.0 != '#'), b.0, &b.1)));
    rows.dedup_by(|a, b| a.2 == b.2);
    console_rows.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    console_rows.dedup_by(|a, b| a.0 == b.0 && a.2 == b.2);
    let mut out = intro.join("\n").trim_end().to_string();
    out.push_str("\n\n");
    let mut i = 0;
    while i < rows.len() {
        let c = rows[i].0;
        let n = rows[i..].iter().take_while(|r| r.0 == c).count();
        let _ = write!(out, "<details>\n<summary><strong>{c}</strong> ({n})</summary>\n\n| Game | Dedicated editor |\n|---|---|\n");
        for r in &rows[i..i + n] {
            out.push_str(r.2);
            out.push('\n');
        }
        out.push_str("\n</details>\n\n");
        i += n;
    }
    if !console_rows.is_empty() {
        out.push_str("**Console games**, grouped by console (emulator, memory card and decrypted console saves):\n\n");
    }
    let mut i = 0;
    while i < console_rows.len() {
        let c = console_rows[i].0;
        let n = console_rows[i..].iter().take_while(|r| r.0 == c).count();
        let title = crate::games::CONSOLES.get(c).map_or("Other", |c| c.0);
        let _ = write!(out, "<details>\n<summary><strong>{title}</strong> ({n})</summary>\n\n| Game | Dedicated editor |\n|---|---|\n");
        for r in &console_rows[i..i + n] {
            out.push_str(r.2);
            out.push('\n');
        }
        out.push_str("\n</details>\n\n");
        i += n;
    }
    format!("{}{}{}", &text[..at], out.trim_end_matches('\n'), &text[end..])
}

/// Folder of the editor pictures shown on game pages (`<slug>-640.webp`, `-1200.webp` and `-2000.webp`).
/// They are made once from the editor's own window and kept here between site builds.
fn shots_dir() -> std::path::PathBuf {
    std::path::Path::new(ROOT).join("docs").join("shots")
}

/// Width every game picture is made at; each page gets the height from `docs/shots/index.txt`
/// (`<slug> <height at 1200 wide>` per line), so the pictures are cut to their content.
const SHOT_W: u32 = 1200;

fn shot_heights() -> std::collections::HashMap<String, u32> {
    let text = std::fs::read_to_string(shots_dir().join("index.txt")).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once(' ')).filter_map(|(k, v)| Some((k.to_string(), v.trim().parse().ok()?))).collect()
}

/// The game's screen as the editor draws it, when there is a picture for it (none for games without a
/// public sample save). The page works the same without it.
fn shot_html(slug_dir: &str, game: &str, what: Option<&str>) -> String {
    let name = slug_dir.trim_end_matches("-save-editor");
    let shows = what.map(card_blurb).filter(|b| !b.is_empty()).map(|b| format!(": {}", b.trim_end_matches('\u{2026}').to_lowercase())).unwrap_or_default();
    let alt = format!("{game} save editor screen with a save open{shows}");
    let caption = format!("The {} screen in Universal Save Editor, opened on an example save. Select the picture to see it full size.", esc(game));
    shot_html_with("../", name, &alt, &caption)
}

/// The picture of a game's screen, if there is one: `up` is the way up to the site's root from the page.
/// `caption` is HTML.
fn shot_html_with(up: &str, name: &str, alt: &str, caption: &str) -> String {
    let Some(h) = shot_heights().get(name).copied() else { return String::new() };
    format!(
        r#"<figure class="gshot"><a href="{up}shots/{name}-2000.webp"><img src="{up}shots/{name}-{SHOT_W}.webp" srcset="{up}shots/{name}-640.webp 640w, {up}shots/{name}-{SHOT_W}.webp {SHOT_W}w, {up}shots/{name}-2000.webp 2000w" sizes="(min-width: 960px) 1040px, 100vw" width="{SHOT_W}" height="{h}" alt="{}" loading="lazy" decoding="async"></a><figcaption>{caption}</figcaption></figure>
"#,
        esc(alt),
    )
}

/// Game screens shown in turn beside the home page's heading: (picture name, game, page slug).
const HERO_SHOTS: &[(&str, &str, &str)] = &[
    ("elden-ring", "Elden Ring", "elden-ring-save-editor"),
    ("stardew-valley", "Stardew Valley", "stardew-valley-save-editor"),
    ("the-witcher-3", "The Witcher 3", "the-witcher-3-save-editor"),
];

/// The home page's hero pictures: real game screens from `docs/shots/`, cut to one frame size so
/// nothing moves while they load. Without the script only the first shows; the others are fetched
/// once the page has loaded, and turn every few seconds unless the visitor prefers less motion.
fn hero_shots_html() -> String {
    let heights = shot_heights();
    let mut slides = String::new();
    let mut picks = String::new();
    for (i, (shot, game, page)) in HERO_SHOTS.iter().enumerate() {
        let h = heights.get(*shot).copied().unwrap_or(SHOT_W) * 640 / SHOT_W;
        let first = i == 0;
        let _ = write!(
            slides,
            r#"<a href="{page}/" class="slide{on}"{hide}><img {src}="shots/{shot}-640.webp" {set}="shots/{shot}-640.webp 640w, shots/{shot}-{SHOT_W}.webp {SHOT_W}w" sizes="(min-width: 1040px) 420px, (min-width: 761px) 42vw, calc(100vw - 40px)" width="640" height="{h}" alt="The {game} screen in Universal Save Editor, with a save open" decoding="async"{prio}></a>"#,
            on = if first { " on" } else { "" },
            hide = if first { "" } else { r#" tabindex="-1" aria-hidden="true""# },
            src = if first { "src" } else { "data-src" },
            set = if first { "srcset" } else { "data-srcset" },
            prio = if first { r#" fetchpriority="high""# } else { "" },
        );
        let _ = write!(picks, r#"<button type="button" aria-pressed="{first}">{game}</button>"#);
    }
    format!(
        r#"<figure class="hero-shot" id="hero-shot"><div class="frame">{slides}</div><figcaption><span class="now">{name} in the editor</span><span class="picks" hidden>{picks}</span></figcaption></figure>
<script>(function(){{var f=document.getElementById('hero-shot');if(!f)return;var s=f.querySelectorAll('.slide'),b=f.querySelectorAll('.picks button'),at=0,timer=null;f.querySelector('.picks').hidden=false;f.querySelector('.now').hidden=true;function load(){{s.forEach(function(a){{var i=a.querySelector('img');if(i.dataset.src){{i.srcset=i.dataset.srcset;i.src=i.dataset.src;i.removeAttribute('data-src')}}}})}}function show(k){{at=k;s.forEach(function(a,j){{var on=j===k;a.classList.toggle('on',on);if(on){{a.removeAttribute('tabindex');a.removeAttribute('aria-hidden')}}else{{a.setAttribute('tabindex','-1');a.setAttribute('aria-hidden','true')}}}});b.forEach(function(x,j){{x.setAttribute('aria-pressed',j===k?'true':'false')}})}}b.forEach(function(x,j){{x.addEventListener('click',function(){{load();clearInterval(timer);timer=null;show(j)}})}});var still=window.matchMedia&&matchMedia('(prefers-reduced-motion: reduce)').matches;function start(){{load();if(still)return;timer=setInterval(function(){{if(!f.matches(':hover,:focus-within'))show((at+1)%s.length)}},6000)}}if(document.readyState==='complete')start();else window.addEventListener('load',start)}})()</script>"#,
        name = HERO_SHOTS[0].1,
    )
}

/// The questions about one game, as far as they apply to it: (question, answer), with `{0}` for
/// the game's name. Questions every game shares are on the FAQ page.
pub(super) fn game_questions(g: &GameInfo) -> Vec<(&'static str, &'static str)> {
    let mut v = vec![];
    if needs_app(g) {
        v.push(("Can I edit my {0} save in the browser?", "No. The browser version can't open {0} saves. Use the download for Windows, macOS or Linux."));
    } else {
        v.push(("Is there an online save editor for {0}?", "Yes. The browser version opens {0} saves on your own computer, with nothing to install or upload. The download can also look for the save and backs it up first."));
    }
    if g.folder.contains(r"Steam\userdata") && g.folder.contains(r"\remote") {
        v.push(("Will Steam Cloud undo my {0} edits?", "It can. {0} keeps its saves in Steam's cloud folder. Close the game and wait for Steam to finish syncing before you edit. If Steam reports a cloud conflict the next time you play, keep the files on this computer."));
    }
    if !single_player_only(g.name) {
        v.push(("Can I use an edited {0} save online?", "Use it in single-player only. Online or multiplayer modes can treat an edited save as cheating and flag your account."));
    }
    v
}

/// The first line of a game page: what the editor offers for the game, with `{0}` for its name.
pub(super) fn game_lead(g: &GameInfo) -> &'static str {
    match level(g).0 {
        "Dedicated editor" => "Universal Save Editor has a dedicated editor for {0}, with names for its items and values. Open your save, change what you want and load it in the game.",
        "Value search" => "Change the numbers in your {0} save, like money or ammo, with the value search in Universal Save Editor.",
        _ => "Universal Save Editor opens your {0} save as a list of every value by name, so you can find the one you want and change it.",
    }
}

/// The game's own questions, then a line pointing to the FAQ page.
fn faq_html(g: &GameInfo) -> String {
    let n = esc(g.name);
    let qa: Vec<(String, String)> = game_questions(g).iter().map(|(q, a)| (q.replace("{0}", &n), a.replace("{0}", &n))).collect();
    let head = if qa.is_empty() { String::new() } else { format!("<h2>Questions about {n} saves</h2>\n{}", qa_html(&qa)) };
    format!("{head}<p>Questions that apply to every game are answered in the <a href=\"../faq/\">FAQ</a>.</p>\n")
}

/// Genre pages: (key, page slug, heading, short description).
const GENRES: &[(&str, &str, &str, &str)] = &[
    ("rpg", "rpg-save-editors", "RPG", "role-playing games, from classic party RPGs to open worlds and action RPGs"),
    ("soulslike", "soulslike-save-editors", "Soulslike and Metroidvania", "soulslikes and Metroidvanias, where runes, souls and upgrade materials are the usual edits"),
    ("action", "action-adventure-save-editors", "Action and adventure", "action and adventure games, open worlds, platformers and brawlers"),
    ("shooter", "shooter-save-editors", "Shooter", "first- and third-person shooters, looter shooters and co-op shooters"),
    ("roguelike", "roguelike-save-editors", "Roguelike, roguelite and idle", "roguelikes, roguelites, deckbuilders and idle games, where unlocks and meta currency carry between runs"),
    ("survival", "survival-crafting-save-editors", "Survival and crafting", "survival, crafting and sandbox games"),
    ("simulation", "simulation-save-editors", "Simulation, farming and management", "simulation, farming, driving, building and management games"),
    ("strategy", "strategy-save-editors", "Strategy", "grand strategy, 4X, tactics and tower defense games"),
];

fn genre_of(name: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    let key = crate::genres::GAME_GENRES.iter().find(|(n, _)| *n == name)?.1;
    GENRES.iter().find(|g| g.0 == key)
}

/// The series with a page of their own: four or more PC games each. A page added here is new to the
/// site, so put its `series_queue_name` in SITE_SKIP until it should come out.
const SERIES_PAGES: &[&str] = &[
    "Age of Pirates and Sea Dogs",
    "Assassin's Creed",
    "Atelier",
    "Baldur's Gate",
    "Batman",
    "Borderlands",
    "Castlevania",
    "Civilization",
    "Command & Conquer",
    "Dark Souls",
    "Darksiders",
    "Dead Rising",
    "Divinity",
    "Dragon Age",
    "Dynasty Warriors",
    "Fallout",
    "Farming Simulator",
    "Final Fantasy",
    "Five Nights at Freddy's",
    "Grand Theft Auto",
    "Half-Life",
    "Harry Potter",
    "Heroes of Might and Magic",
    "Jagged Alliance",
    "Kingdom Hearts",
    "Kingdom Rush",
    "LEGO",
    "Mass Effect",
    "Monster Hunter",
    "Neptunia",
    "Penumbra and Amnesia",
    "Persona",
    "Resident Evil",
    "Saints Row",
    "Sniper Ghost Warrior",
    "Star Wars",
    "The Elder Scrolls",
    "The Legend of Heroes: Trails",
    "The Sims",
    "Tomb Raider",
    "Total War",
    "Undertale and Deltarune",
    "Unreal",
    "Warhammer 40,000",
    "XCOM",
    "Yakuza and Like a Dragon",
];

/// The series of a game in the list, worked out once for all of them.
fn series_of(name: &str) -> Option<usize> {
    static ALL: std::sync::OnceLock<std::collections::HashMap<&str, usize>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| GAMES.iter().filter_map(|g| Some((g.name, crate::series::series_of(g.name)?))).collect()).get(name).copied()
}

/// The PC games of a series.
fn series_games(series: usize) -> impl Iterator<Item = &'static GameInfo> {
    GAMES.iter().filter(move |g| series_of(g.name) == Some(series) && crate::games::consoles_of(g.name).is_empty())
}

fn has_series_page(series: usize) -> bool {
    SERIES_PAGES.contains(&crate::series::SERIES[series].name)
}

fn series_slug(series: usize) -> String {
    format!("{}-save-editors", slug(crate::series::SERIES[series].name))
}

/// The name that keeps a series page off the site while it is in SITE_SKIP.
fn series_queue_name(series: usize) -> String {
    format!("{} series", crate::series::SERIES[series].name)
}

/// The series that have a page now.
fn series_pages(skip: &[String]) -> Vec<usize> {
    (0..crate::series::SERIES.len()).filter(|&i| has_series_page(i) && !skip.contains(&series_queue_name(i))).collect()
}

/// "Browse by series" on the home page, or nothing while no series page is out.
fn series_links_html(skip: &[String]) -> String {
    let links: String = series_pages(skip)
        .into_iter()
        .map(|i| {
            let n = GAMES.iter().filter(|g| series_of(g.name) == Some(i)).count();
            format!(r#"<li><a href="{}/"><span>{}</span><small>{n} games</small></a></li>"#, series_slug(i), esc(crate::series::SERIES[i].name))
        })
        .collect();
    if links.is_empty() {
        return links;
    }
    format!("<h2>Browse by series</h2>\n<ul class=\"grid genres\">{links}</ul>\n")
}

/// A series page: (title, description, body). Games whose own page is not out yet are listed without a link.
fn series_page(series: usize, skip: &[String], rows: &[(String, String)]) -> (String, String, String) {
    let name = crate::series::SERIES[series].name;
    let mut games: Vec<&GameInfo> = GAMES.iter().filter(|g| series_of(g.name) == Some(series)).collect();
    games.sort_by_key(|g| (!crate::games::consoles_of(g.name).is_empty(), g.name.to_lowercase()));
    let (mut cards, mut folders) = (String::new(), String::new());
    for g in &games {
        let pc = crate::games::consoles_of(g.name).is_empty();
        let link = (pc && !skip.iter().any(|s| s == g.name)).then(|| format!("../{}-save-editor", slug(&search_name(g.name))));
        cards.push_str(&list_card(g, description(g, rows).as_deref(), None, link.as_deref()));
        if pc {
            let _ = writeln!(folders, "<li><strong>{}</strong>: <code>{}</code></li>", esc(g.name), esc(g.folder));
        }
    }
    let n = games.len();
    let h = esc(name);
    let title = [format!("{name} Save Editor: {n} games, free and offline"), format!("{name} Save Editor: {n} games")].into_iter().find(|t| t.chars().count() <= 60).unwrap_or_else(|| format!("{name} Save Editor"));
    let desc = format!("Free, offline save editor for {n} {name} games. See what you can change in each one and where it keeps its saves.");
    let genre = series_games(series).find_map(|g| genre_of(g.name)).map(|g| format!(r#"<a href="../{}/">All {} save editors</a> · "#, g.1, g.2)).unwrap_or_default();
    let body = format!(
        r#"<section class="hero game"><div><h1>{h} save editors</h1>
<p class="lead">Universal Save Editor opens the saves of {n} {h} games. Pick yours to see what it can change. It's free, works offline and backs up every save before changing it.</p>
<a class="btn" href="{DOWNLOAD}">Download for free</a><a class="btn alt" href="../{WEB_APP}">Use it in your browser</a></div></section>
<ul class="grid">{cards}</ul>
<h2>Where {h} games keep their saves</h2>
<ul>
{folders}</ul>
<p>{genre}<a href="../#games">See all {total}</a></p>
"#,
        total = crate::games::count_label(),
    );
    (title, desc, body)
}

/// Up to six links to other game pages: the same series first, then games of
/// the same genre, then others, ranked by a hash of the two names so they depend only on the catalog.
fn related_html(g: &GameInfo, pages: &[(&str, String)], skip: &[String]) -> String {
    let key = |n: &str| search_name(n).split_whitespace().next().unwrap_or("").to_lowercase();
    let mine = key(g.name);
    let series = series_of(g.name);
    let at = pages.iter().position(|p| p.0 == g.name).unwrap_or(0);
    // Candidates are ranked by a hash of the two game names, so the picks depend only on the catalog:
    // adding an unrelated game never reshuffles the list (unlike picking by position).
    let rank = |i: usize| -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in g.name.bytes().chain(std::iter::once(0)).chain(pages[i].0.bytes()) {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        h
    };
    let mut picked: Vec<usize> = vec![];
    if series.is_some() {
        picked.extend((0..pages.len()).filter(|&i| i != at && series_of(pages[i].0) == series));
        picked.sort_by_key(|&i| (rank(i), pages[i].0));
        picked.truncate(4);
    } else if mine.len() > 3 && !["the", "final", "super", "star", "dead"].contains(&mine.as_str()) {
        picked.extend((0..pages.len()).filter(|&i| i != at && key(pages[i].0) == mine).take(4));
    }
    // Then games of the same genre.
    let genre = genre_of(g.name).map(|x| x.0);
    let mut same: Vec<usize> = (0..pages.len()).filter(|&i| i != at && !picked.contains(&i) && genre.is_some() && genre_of(pages[i].0).map(|x| x.0) == genre).collect();
    same.sort_by_key(|&i| (rank(i), pages[i].0));
    for i in same {
        if picked.len() >= 6 {
            break;
        }
        picked.push(i);
    }
    let mut rest: Vec<usize> = (0..pages.len()).filter(|&i| i != at && !picked.contains(&i)).collect();
    rest.sort_by_key(|&i| (rank(i), pages[i].0));
    for i in rest {
        if picked.len() >= 6 {
            break;
        }
        picked.push(i);
    }
    let links: String = picked.iter().map(|&i| format!(r#"<li><a href="../{}/">{}</a></li>"#, pages[i].1, esc(pages[i].0))).collect();
    let mut hub = genre_of(g.name).map(|x| format!(r#"<a href="../{}/">All {} save editors</a> · "#, x.1, x.2)).unwrap_or_default();
    if let Some(i) = series.filter(|&i| has_series_page(i) && !skip.contains(&series_queue_name(i))) {
        hub.insert_str(0, &format!(r#"<a href="../{}/">All {} save editors</a> · "#, series_slug(i), esc(crate::series::SERIES[i].name)));
    }
    format!("<h2>More save editors</h2>\n<ul class=\"grid more\">{links}</ul>\n<p>{hub}<a href=\"../#games\">See all {}</a></p>\n", crate::games::count_label())
}

/// Game names added by each commit, newest commit first, from `git log -p` output of src/games.rs
/// (a name both removed and added in one commit was only edited).
fn added_names(log: &str) -> Vec<String> {
    fn name(line: &str) -> Option<&str> {
        let rest = line.trim_start().strip_prefix("game!(\"")?;
        rest.split('"').next()
    }
    let mut out = vec![];
    for block in log.split("@@commit").skip(1) {
        let mut plus: Vec<&str> = vec![];
        let mut minus: Vec<&str> = vec![];
        for l in block.lines() {
            if let Some(n) = l.strip_prefix('+').filter(|_| !l.starts_with("+++")).and_then(name) {
                plus.push(n);
            } else if let Some(n) = l.strip_prefix('-').filter(|_| !l.starts_with("---")).and_then(name) {
                minus.push(n);
            }
        }
        for n in plus.into_iter().rev() {
            if !minus.contains(&n) && !out.iter().any(|o| o == n) {
                out.push(n.to_string());
            }
        }
    }
    out
}

/// The most recently added games that have a page (or sit under a console), newest first.
fn newest_games(skip: &[String], limit: usize) -> Vec<&'static GameInfo> {
    
    let Ok(o) = std::process::Command::new("git").args(["-C", ROOT, "log", "-n", "400", "-p", "--no-color", "--format=format:@@commit", "--", "src/games.rs", "crates/games/src/games.rs"]).output() else { return vec![] };
    let log = String::from_utf8_lossy(&o.stdout);
    added_names(&log).iter().filter(|n| !skip.contains(n)).filter_map(|n| GAMES.iter().find(|g| g.name == n.as_str())).take(limit).collect()
}

fn newest_html(games: &[&GameInfo]) -> String {
    if games.is_empty() {
        return String::new();
    }
    let mut items = String::new();
    for g in games {
        let (lvl, _) = level(g);
        let tag_class = if has_screen(g) { "tag screen" } else { "tag" };
        let inner = format!(r#"<span>{}</span><span class="{tag_class}">{lvl}</span>"#, esc(g.name));
        if crate::games::consoles_of(g.name).is_empty() {
            let _ = write!(items, r#"<li><a href="{}-save-editor/">{inner}</a></li>"#, slug(&search_name(g.name)));
        } else {
            let _ = write!(items, "<li><div>{inner}</div></li>");
        }
    }
    format!("<h2>Newest added</h2>\n<ul class=\"grid newest\">{items}</ul>\n")
}

/// The page-queue names whose page is already published, given whether a path under docs/ exists.
/// A queued name that is already live must not be skipped: the rebuild starts from an empty docs/
/// and would delete the live page.
fn live_queue_names(skip: &[String], exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    let page = |dir: &str| exists(&format!("{dir}/index.html"));
    let game_dir = |g: &GameInfo| format!("{}-save-editor", slug(&search_name(g.name)));
    skip.iter()
        .filter(|name| {
            if let Some(g) = GAMES.iter().find(|g| g.name == name.as_str()) {
                return page(&game_dir(g));
            }
            if let Some(g) = guides::own_pages().find(|g| &guide_queue_name(g) == *name) {
                return page(g.slug.trim_end_matches('/'));
            }
            if let Some(i) = (0..crate::series::SERIES.len()).find(|&i| &series_queue_name(i) == *name) {
                return page(&series_slug(i));
            }
            lang::LANGS.iter().any(|l| {
                (&lang::queue_name(l, None) == *name && page(l.dir))
                    || lang::top_games().iter().any(|g| &lang::queue_name(l, Some(g)) == *name && page(&format!("{}/{}", l.dir, game_dir(g))))
            })
        })
        .cloned()
        .collect()
}

/// The file a sitemap address is served from.
fn page_file(out: &std::path::Path, url: &str) -> std::path::PathBuf {
    out.join(url.strip_prefix(SITE).unwrap_or(url).trim_start_matches('/')).join("index.html")
}

/// What a page says, for telling a real change from a rebuild: its main content without digits,
/// so a new version number or game count on every page doesn't count as a change.
fn page_content(html: &str) -> String {
    let main = html.find("<main").and_then(|a| html[a..].find("</main>").map(|b| &html[a..a + b])).unwrap_or(html);
    main.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// The pages as they were before a rebuild: the date each last changed and what it said.
#[derive(Default)]
struct PagesBefore {
    dates: std::collections::HashMap<String, String>,
    content: std::collections::HashMap<String, String>,
}

impl PagesBefore {
    fn read(out: &std::path::Path) -> Self {
        let mut me = Self::default();
        let sitemap = std::fs::read_to_string(out.join("sitemap.xml")).unwrap_or_default();
        for entry in sitemap.split("<url>").skip(1) {
            let field = |tag: &str| entry.split_once(&format!("<{tag}>")).and_then(|(_, r)| r.split_once(&format!("</{tag}>"))).map(|(v, _)| v.to_string());
            let Some(url) = field("loc") else { continue };
            if let Ok(html) = std::fs::read_to_string(page_file(out, &url)) {
                me.content.insert(url.clone(), page_content(&html));
            }
            if let Some(date) = field("lastmod") {
                me.dates.insert(url, date);
            }
        }
        me
    }

    /// The sitemap date for a page: its old date while the content is the same, today when it is
    /// new or changed. `committed` dates a page that was in the sitemap without one.
    fn last_changed(&self, url: &str, html_now: &str, today: &str, committed: &dyn Fn() -> Option<String>) -> String {
        match self.content.get(url) {
            Some(old) if *old == page_content(html_now) => self.dates.get(url).cloned().or_else(committed).unwrap_or_else(|| today.to_string()),
            _ => today.to_string(),
        }
    }
}

/// The day the page's file was last committed.
fn committed_on(url: &str) -> Option<String> {
    let root = std::path::Path::new(ROOT);
    let file = page_file(&root.join("docs"), url);
    let o = std::process::Command::new("git").arg("-C").arg(root).args(["log", "-1", "--format=%cs", "--"]).arg(file).output().ok()?;
    let day = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (day.len() == 10).then_some(day)
}

/// Today's date in UTC as YYYY-MM-DD.
fn today_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    ymd((secs / 86_400) as i64)
}

/// The calendar date of a day counted from 1970-01-01.
fn ymd(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

#[test]
fn sitemap_dates_follow_the_page_content() {
    assert_eq!(ymd(0), "1970-01-01");
    assert_eq!(ymd(19_782), "2024-02-29");
    assert_eq!(ymd(20_819), "2027-01-01");
    let page = |text: &str| format!("<header>v1.2.3</header><main id=\"main\">{text}</main><footer>680+ games</footer>");
    let url = format!("{SITE}/x-save-editor/");
    let mut before = PagesBefore::default();
    before.content.insert(url.clone(), page_content(&page("Edit gold. Version 0.9.1")));
    before.dates.insert(url.clone(), "2026-11-02".into());
    let none = || None;
    // A new version number or a change outside the main content keeps the date.
    assert_eq!(before.last_changed(&url, &page("Edit gold. Version 0.9.2").replace("680+", "700+"), "2026-12-01", &none), "2026-11-02");
    // New wording, and a page that wasn't there before, get today's date.
    assert_eq!(before.last_changed(&url, &page("Edit gold and gems. Version 0.9.2"), "2026-12-01", &none), "2026-12-01");
    assert_eq!(before.last_changed("https://example.com/new/", &page("x"), "2026-12-01", &none), "2026-12-01");
    // An unchanged page that had no date takes the day it was committed.
    before.dates.clear();
    assert_eq!(before.last_changed(&url, &page("Edit gold. Version 0.9.1"), "2026-12-01", &|| Some("2026-11-20".into())), "2026-11-20");
    assert_eq!(page_file(std::path::Path::new("docs"), &url), std::path::Path::new("docs/x-save-editor/index.html"));
    assert_eq!(page_file(std::path::Path::new("docs"), &format!("{SITE}/")), std::path::Path::new("docs/index.html"));
}

#[test]
#[ignore]
fn build_site() {
    // The newest games on the home page come from the git history, which a shallow clone cuts short.
    assert!(!std::path::Path::new(ROOT).join(".git/shallow").exists(), "this clone is shallow: run `git fetch --unshallow` first");
    let out = std::path::Path::new(ROOT).join("docs");
    // Keep the bracketed game count in the README and Cargo.toml current.
    for f in ["README.md", "GAMES.md", "Cargo.toml"] {
        let path = std::path::Path::new(ROOT).join(f);
        let text = std::fs::read_to_string(&path).unwrap();
        let mut fixed = with_game_count(&text);
        if f == "GAMES.md" {
            fixed = group_readme_screens(&fixed);
        }
        if fixed != text {
            std::fs::write(&path, fixed).unwrap();
        }
    }
    // SITE_SKIP="Game A|Game B" leaves those games off the site for now. A name whose page is
    // already live is not skipped (the rebuild would delete the page); it is reported instead so
    // the queue can be pruned.
    let mut skip: Vec<String> = std::env::var("SITE_SKIP").unwrap_or_default().split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let stale = live_queue_names(&skip, &|p| out.join(p).exists());
    if !stale.is_empty() {
        println!("page queue names whose page is already live (remove them from the queue): {stale:?}");
        skip.retain(|n| !stale.contains(n));
    }
    // Remember what each page said and when it last changed, for the sitemap dates.
    let before = PagesBefore::read(&out);
    // Start over, except for the browser version (web/build.sh builds it separately) and the game pictures.
    for e in std::fs::read_dir(&out).into_iter().flatten().flatten() {
        if e.file_name() != "app" && e.file_name() != "shots" {
            let p = e.path();
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        }
    }
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("style.css"), STYLE).unwrap();
    std::fs::write(out.join(".nojekyll"), "").unwrap();
    std::fs::write(out.join("CNAME"), format!("{}\n", SITE.trim_start_matches("https://"))).unwrap();
    // IndexNow key file (see .github/workflows/indexnow.yml).
    std::fs::write(out.join(format!("{INDEXNOW_KEY}.txt")), INDEXNOW_KEY).unwrap();
    // The picture shown when a page is shared (Open Graph / Twitter card).
    std::fs::write(out.join("social-preview.png"), include_bytes!("../../../assets/social-preview.png")).unwrap();
    std::fs::write(out.join("screenshot.png"), include_bytes!("../../../assets/screenshot.png")).unwrap();
    std::fs::write(out.join("screenshot.webp"), include_bytes!("../../../assets/screenshot.webp")).unwrap();
    std::fs::write(out.join("screenshot-phone.png"), include_bytes!("../../../assets/screenshot-phone.png")).unwrap();
    std::fs::write(out.join("screenshot-phone.webp"), include_bytes!("../../../assets/screenshot-phone.webp")).unwrap();
    // Site icons, drawn from the app's own icon.
    std::fs::write(out.join("favicon.ico"), crate::icon::ico(&[16, 32, 48])).unwrap();
    for (name, size) in [("logo-64.png", 64), ("favicon-16.png", 16), ("favicon-32.png", 32), ("favicon-48.png", 48), ("favicon-96.png", 96), ("apple-touch-icon.png", 180), ("icon-192.png", 192), ("icon-512.png", 512)] {
        std::fs::write(out.join(name), crate::icon::png(size)).unwrap();
    }
    std::fs::write(
        out.join("site.webmanifest"),
        serde_json::json!({
            "name": "Universal Save Editor",
            "short_name": "Save Editor",
            "id": "./app/",
            "start_url": "./app/",
            "scope": "./app/",
            "display": "standalone",
            "background_color": "#0d111f",
            "theme_color": "#0d111f",
            "icons": [
                {"src": "icon-192.png", "sizes": "192x192", "type": "image/png"},
                {"src": "icon-512.png", "sizes": "512x512", "type": "image/png"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    // Site ownership file.
    std::fs::write(out.join("google9d120e6c8e9d3fa5.html"), "google-site-verification: google9d120e6c8e9d3fa5.html").unwrap();
    let rows = readme_rows();
    let mut urls = vec![format!("{SITE}/"), format!("{SITE}/{WEB_APP}")];
    // The game list, one collapsible section per first letter (digits and symbols under #).
    let mut letters: std::collections::BTreeMap<(bool, char), (usize, String)> = Default::default();
    // Console games go under their console instead (by position in the console list).
    let mut console_cards: std::collections::BTreeMap<usize, (usize, String)> = Default::default();
    let mut unmatched = vec![];
    let skipped = |g: &GameInfo| skip.iter().any(|s| s == g.name);
    let mut games: Vec<&GameInfo> = GAMES.iter().collect();
    games.sort_by_key(|g| (!has_screen(g), g.name.to_lowercase()));

    // Every game that gets a page, for the "More save editors" lists.
    let pages: Vec<(&str, String)> = games.iter().filter(|g| !skipped(g) && crate::games::consoles_of(g.name).is_empty()).map(|g| (g.name, format!("{}-save-editor", slug(&search_name(g.name))))).collect();
    let mut pages = pages;
    let mut pokemon_listed = false;
    let mut genre_items: std::collections::HashMap<&str, Vec<(String, String)>> = Default::default();
    genre_items.entry("rpg").or_default().push(("pokémon".into(), POKEMON_ITEM.replace(r#"<a href=""#, r#"<a href="../"#)));
    pages.push(("Pokémon", "pokemon-save-editor".to_string()));
    let console_names = console::published();
    let console_pages: Vec<&GameInfo> = games.iter().filter(|g| console_names.iter().any(|n| n == g.name)).copied().collect();
    for g in &games {
        // Console and emulated games appear in their console's section, linked once they have a page.
        let consoles = crate::games::consoles_of(g.name);
        if !consoles.is_empty() {
            let what = description(g, &rows);
            let page_dir = console_pages.iter().any(|p| p.name == g.name).then(|| console::page_slug(g));
            if let Some(gen) = genre_of(g.name) {
                genre_items.entry(gen.0).or_default().push((g.name.to_lowercase(), list_card(g, what.as_deref(), None, page_dir.as_deref()).replace(r#"<a href=""#, r#"<a href="../"#)));
            }
            for c in consoles {
                let item = list_card(g, what.as_deref(), Some(c), page_dir.as_deref());
                let at = crate::games::CONSOLES.iter().position(|(n, _)| *n == c).unwrap_or(usize::MAX);
                let (count, cards) = console_cards.entry(at).or_default();
                *count += 1;
                cards.push_str(&item);
            }
            continue;
        }
        let s = format!("{}-save-editor", slug(&search_name(g.name)));
        let search = search_name(g.name);
        let (lvl, lvl_note) = level(g);
        let what = description(g, &rows);
        if what.is_none() && g.support == "Dedicated editor" {
            unmatched.push(g.name);
        }
        // A game whose page isn't out yet is in the list all the same, without a link.
        if skipped(g) {
            let first = first_letter(g.name);
            let (count, cards) = letters.entry((first.is_some(), first.unwrap_or('#'))).or_default();
            *count += 1;
            let item = list_card(g, what.as_deref(), None, None);
            if let Some(gen) = genre_of(g.name) {
                genre_items.entry(gen.0).or_default().push((g.name.to_lowercase(), item.clone()));
            }
            cards.push_str(&item);
            continue;
        }
        // For search results: the description without its tab label, short enough for a snippet.
        let clean_what = what.as_deref().map(|w| {
            let w = w.replace(['*', '`'], "");
            let w = match w.split_once(": ") {
                Some((label, rest)) if label.len() < 20 && !label.contains(' ') => rest.to_string(),
                _ => w,
            };
            w.replace("; ", ", ")
        });
        let intro = if needs_app(g) { format!("Free, offline {search} save editor for PC.") } else { format!("Free {search} save editor for PC, offline or online.") };
        let build_desc = |limit: usize, tail: bool| -> String {
            let tail = if tail { " Nothing is uploaded, no limits." } else { "" };
            let Some(w) = clean_what.as_deref() else {
                return format!("{intro} {lvl_note}{tail}");
            };
            let short = if w.chars().count() <= limit {
                w.trim_end_matches('.').to_string()
            } else {
                let cut: String = w.chars().take(limit).collect();
                // End on a whole list item where there is one, never on a dangling "/" or "(".
                // Never leave a "(" open: cut before it instead.
                let cut = match (cut.matches('(').count() > cut.matches(')').count(), cut.rfind('(')) {
                    (true, Some(open)) => cut[..open].trim_end().to_string(),
                    _ => cut,
                };
                match cut.rfind(", ").filter(|&e| e > limit / 3) {
                    Some(end) => format!("{} and more", cut[..end].trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')')),
                    None => {
                        let end = cut.rfind(' ').unwrap_or(cut.len());
                        format!("{}\u{2026}", cut[..end].trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')'))
                    }
                }
            };
            let first = short.chars().next().map_or(String::new(), |c| c.to_lowercase().collect());
            let dot = if short.ends_with('\u{2026}') { "" } else { "." };
            format!("{intro} Edit {first}{}{dot}{tail}", short.chars().skip(1).collect::<String>())
        };
        // Descriptions stay under 160 characters: keep the game name and what
        // can be edited, and drop the boilerplate first.
        let desc = [(120, true), (120, false), (80, false), (50, false)]
            .iter()
            .map(|&(l, t)| build_desc(l, t))
            .find(|d| d.chars().count() <= 160)
            .unwrap_or_else(|| build_desc(50, false));
        // Titles stay near 60 characters: the game name always comes first.
        let title = [
            format!("{search} Save Editor: free and offline | Universal Save Editor"),
            format!("{search} Save Editor | Universal Save Editor"),
            format!("{search} Save Editor: free and offline"),
        ]
        .into_iter()
        .find(|t| t.chars().count() <= 62)
        .unwrap_or_else(|| format!("{search} Save Editor"));
        let mut body = String::new();
        let _ = write!(
            body,
            r#"<section class="hero game"><div><h1>{h} save editor</h1>
<p class="lead">{lead}</p>
<div class="badges"><span class="badge free">Free</span><span class="badge">Offline</span><span class="badge">{lvl}</span>{confirmed}</div>
<a class="btn" href="{DOWNLOAD}">Download for free</a>{web_button}</div></section>
<h2>What you can edit</h2>
<div class="card what">{what}</div>
{shot}<h2>Where {n} keeps its saves</h2>
<div class="card"><p>Folder: <code>{folder}</code></p><p>Files: <code>{files}</code></p><p>{find}</p></div>
<h2>How to edit your {n} save</h2>
<ol>
<li><a href=#download>Download the editor</a> and run it{or_web}.</li>
<li>Close the game, so it doesn't write over your changes.</li>
<li>Choose <em>Find my game's saves</em>, pick <strong>{n}</strong> and open your save (or drag the save file onto the window).</li>
<li>Change what you want, then <em>Save</em>. The editor checks the new file and backs up the old one first.</li>
</ol>
{guide}{faq}{in_game}{related}"#,
            lead = format!("{} {FREE_LINE}", game_lead(g).replace("{0}", &esc(g.name))),
            web_button = if needs_app(g) { String::new() } else { format!(r#"<a class="btn alt" href="../{WEB_APP}">Use it in your browser</a>"#) },
            or_web = if needs_app(g) { String::new() } else { format!(r#", or use the <a href="../{WEB_APP}">online save editor</a> in your browser"#) },
            find = if needs_app(g) {
                "In the downloaded editor, <em>Find my game's saves</em> lists them for you.".to_string()
            } else {
                "In the downloaded editor, <em>Find my game's saves</em> lists them for you. In the browser version, open the file from this folder yourself.".to_string()
            },
            confirmed = if confirmed_in_game(g.name) { r#"<span class="badge ok">Confirmed in game</span>"# } else { "" },
            in_game = in_game_html(g.name),
            guide = guides::guide_for(g.name).map(guide_block).unwrap_or_default(),
            faq = faq_html(g),
            shot = shot_html(&s, g.name, what.as_deref()),
            related = related_html(g, &pages, &skip),
            h = esc(&search),
            n = esc(g.name),
            what = what.as_deref().map(what_html).unwrap_or_else(|| format!("<p>{}</p>", esc(lvl_note))),
            folder = esc(g.folder),
            files = esc(g.files),
        );
        let path = format!("{s}/");
        let dir = out.join(&s);
        std::fs::create_dir_all(&dir).unwrap();
        let schema_json = website_schema(&schema(&format!("Universal Save Editor ({search} save editor)"), &desc, &format!("{SITE}/{path}")), Some((&format!("{search} Save Editor"), &format!("{SITE}/{path}"))));
        std::fs::write(dir.join("index.html"), page_in(&Chrome::english(&path), &title, &desc, &path, &body, &schema_json, &lang::alternates(&skip, Some(g)))).unwrap();
        urls.push(format!("{SITE}/{path}"));
        let first = first_letter(g.name);
        let item = list_card(g, what.as_deref(), None, Some(&s));
        if let Some(gen) = genre_of(g.name) {
            genre_items.entry(gen.0).or_default().push((g.name.to_lowercase(), item.replace(r#"<a href=""#, r#"<a href="../"#)));
        }
        let (count, cards) = letters.entry((first.is_some(), first.unwrap_or('#'))).or_default();
        // The Pokémon page goes where "Pokémon" sorts among the game screens under P.
        if !pokemon_listed && first == Some('P') && (!has_screen(g) || g.name.to_lowercase().as_str() > "pokémon") {
            cards.push_str(POKEMON_ITEM);
            *count += 1;
            pokemon_listed = true;
        }
        *count += 1;
        cards.push_str(&item);
    }

    for g in &console_pages {
        urls.push(format!("{SITE}/{}", console::write_page(&out, g, &rows, &console_pages, &pages, &skip)));
    }

    if !pokemon_listed {
        let (count, cards) = letters.entry((true, 'P')).or_default();
        cards.push_str(POKEMON_ITEM);
        *count += 1;
    }
    let mut cards = String::new();
    for ((_, c), (count, items)) in &letters {
        let _ = write!(cards, r#"<details class="letter"><summary>{c} <span>({count})</span></summary><ul class="grid">{items}</ul></details>"#);
    }
    if !console_cards.is_empty() {
        cards.push_str(r#"<h3 id="consoles">Console games</h3>"#);
    }
    for (at, (count, items)) in &console_cards {
        let title = crate::games::CONSOLES.get(*at).map_or("Other", |c| c.0);
        let _ = write!(cards, r#"<details class="letter"><summary>{title} <span>({count})</span></summary><ul class="grid">{items}</ul></details>"#);
    }
    let full = GAMES.iter().filter(|g| has_screen(g)).count();
    let count = crate::games::count_label();
    let (pc, console) = crate::games::shown_counts();
    let desc = format!("Free save editor for {count}, online in your browser or as an offline download. Elden Ring, Skyrim, Stardew Valley and more: change money, items and stats. Nothing is uploaded.");
    let questions = home_questions();
    let questions_html = qa_html(&questions);
    let body = format!(
        r#"<section class="hero"><div><h1>Free save editor for {count}, online or offline</h1>
<p class="lead">{lead}</p>
<div class="badges"><span class="badge free">Free</span><span class="badge">Offline</span><span class="badge">Open source</span><span class="badge">Windows · Linux · macOS · Android · Browser</span></div>
<a class="btn" href="{DOWNLOAD}">Download for free</a><a class="btn alt" href="{WEB_APP}">Use it in your browser</a></div>{hero_shots}</section>
<section class="feature"><div><h2>Save manager built in</h2><p>Every time you save, the editor backs up the file first, automatically. Make a named backup before a boss or a big choice, restore any backup with one click, compare two of them, or put a save aside to start a new game and come back to it later. Backups stay next to your saves, on your computer.</p><a class="btn alt" href="save-manager/">How the save manager works</a></div></section>
<h2>Offline save editor</h2>
<p>The download runs on your own computer with no connection at all. It finds the saves of your installed games, backs up each file before changing it, and never sends a save anywhere. The only time it goes online is an optional check for a new version, which stays off until you say yes. There are builds for Windows, Linux, macOS and Android, and a portable mode for a USB stick.</p>
<h2>Save editor online</h2>
<p>{online}</p>
<p><a class="btn alt" href="{WEB_APP}">Open the save editor online</a></p>
<figure class="shot"><picture><source media="(max-width: 600px)" type="image/webp" srcset="screenshot-phone.webp" width="780" height="1500"><source media="(max-width: 600px)" srcset="screenshot-phone.png" width="780" height="1500"><source type="image/webp" srcset="screenshot.webp"><img src="screenshot.png" width="2000" height="1322" alt="The editor with a save open: named values in groups, with fields you can type in and buttons to raise or lower them" loading="lazy" decoding="async"></picture><figcaption>A save open in the editor: every value has a name and is edited where it sits.</figcaption></figure>
<h2>What is a save editor?</h2>
<p>A save editor opens the file a game writes when you save and lets you change what is stored in it: money, experience, items, stats, unlocks. Games keep their saves in many formats, often compressed, encrypted or guarded by a checksum, so each one needs its own handling. Universal Save Editor does that for {count} in one program and writes the file back the way the game expects it.</p>
<h2>How to edit a save file</h2>
<ol>
<li><a href="{DOWNLOAD}">Download the editor</a>, or open <a href="{WEB_APP}">the save editor online</a>.</li>
<li>In the downloaded app, choose <em>Find my game's saves</em> and pick your game. In the browser, open the save file yourself.</li>
<li>Change what you want. {full} games have a dedicated editor, with every value named; other saves open as a list of values, or through value search.</li>
<li>{how4}</li>
</ol>
<h2>What else it does</h2>
{features}<h2>{reports_h}</h2>
{reports}<h2 id="questions">Questions about save editing</h2>
{questions_html}<p>{more_q}</p>
{newest}{engine_guides}<h2>Browse by genre</h2>
<ul class="grid genres">{genre_links}</ul>
{series_links}<h2 id="games">Games</h2>
<p>{full} games have a dedicated editor; the rest can be edited value by value. Type to find yours, or open the full list:</p>
<div class="find"><input id="q" type="search" placeholder="Find a game" aria-label="Find a game"><select id="only" aria-label="Genre or console">{only}</select></div>
<p id="note" role="status"></p>
<ul class="grid" id="found"></ul>
<details id="all"><summary>Show all {n}</summary>
<div id="list">{cards}</div>
</details>
<p class="empty" id="none">No game matches. The editor can still open saves of games that aren't listed: try it, or <a href="{REPO}/issues">ask for the game</a>.</p>
<script>{search_js}</script>
"#,
        n = crate::games::count_label(),
        only = only_options(&console_cards.keys().copied().collect::<Vec<_>>()),
        search_js = search_js(),
        lead = format!("{HOME_LEAD} {FREE_LINE}"),
        online = BROWSER_TEXT.replace("{0}", WEB_APP),
        how4 = HOW_SAVE,
        features = features_html(&FEATURES.iter().map(|f| f.to_string()).collect::<Vec<_>>()),
        reports_h = REPORTS[0],
        reports = reports_html(&|t: &str| t.to_string()),
        more_q = MORE_QUESTIONS.replace("{0}", "faq/"),
        newest = newest_html(&newest_games(&skip, 10)),
        engine_guides = engine_guides_html(&skip),
        hero_shots = hero_shots_html(),
        series_links = series_links_html(&skip),
        genre_links = GENRES.iter().filter(|g| genre_items.contains_key(g.0)).map(|g| format!(r#"<li><a href="{}/"><span>{}</span><small>{} games</small></a></li>"#, g.1, g.2, genre_items[g.0].len())).collect::<String>(),
    );
    std::fs::write(out.join("index.html"), page_in(&Chrome::english(""), &format!("Free Save Editor, Offline or Online: {pc}+ PC and {console}+ Console Games | Universal Save Editor"), &desc, "", &body, &home_schema(&desc), &lang::alternates(&skip, None))).unwrap();

    // Pages about one feature or one series rather than one game; engine guides join them once
    // they are out of the page queue.
    let mut feature_pages = vec![
        ("save-manager/".to_string(), "Save Manager for PC Game Saves | Universal Save Editor".to_string(), SAVE_MANAGER_DESC.to_string(), save_manager_body(), "Save manager".to_string()),
        ("pokemon-save-editor/".to_string(), "Pokémon Save Editor (Gen 1-9) | Universal Save Editor".to_string(), POKEMON_DESC.to_string(), pokemon_body(&rows, &pages), "Pokémon save editor".to_string()),
        ("whats-new/".to_string(), "What's New in Universal Save Editor".to_string(), WHATS_NEW_DESC.to_string(), whats_new_body(include_str!("../../../CHANGELOG.md")), "What's new".to_string()),
    ];
    for g in guides::own_pages().filter(|g| !skip.contains(&guide_queue_name(g))) {
        feature_pages.push((format!("{}/", g.slug), g.title.to_string(), g.desc.to_string(), guide_page_body(g, &skip), format!("{} save editor", g.engine)));
    }
    for (path, title, desc, body, crumb) in feature_pages {
        let (path, title, crumb) = (path.as_str(), title.as_str(), crumb.as_str());
        let dir = out.join(path.trim_end_matches('/'));
        std::fs::create_dir_all(&dir).unwrap();
        let url = format!("{SITE}/{path}");
        std::fs::write(dir.join("index.html"), page(title, &desc, path, &body, &website_schema(&schema(&format!("Universal Save Editor ({crumb})"), &desc, &url), Some((crumb, &url))))).unwrap();
        urls.push(url);
    }

    for (key, slug, name, about) in GENRES {
        let Some(items) = genre_items.get_mut(key) else { continue };
        items.sort();
        let list: String = items.iter().map(|i| i.1.as_str()).collect();
        let others: String = GENRES.iter().filter(|g| g.0 != *key).map(|g| format!(r#"<a href="../{}/">{}</a>"#, g.1, g.2)).collect::<Vec<_>>().join(" · ");
        let path = format!("{slug}/");
        let title = format!("{name} Save Editors: {} games | Universal Save Editor", items.len());
        let desc = format!("Free, offline save editor for {} {about}. Edit money, items, stats and more, with a backup before every save.", items.len());
        let body = format!(
            r#"<section class="hero game"><div><h1>{name} save editors</h1>
<p class="lead">Universal Save Editor opens the saves of {n} {about}. Games with a link have their own page showing what can be changed and where the saves are. It's free, works offline and backs up every save before changing it.</p>
<a class="btn" href="{DOWNLOAD}">Download for free</a><a class="btn alt" href="../{WEB_APP}">Use it in your browser</a></div></section>
<ul class="grid">{list}</ul>
<h2>Other genres</h2>
<p>{others}</p>
<p><a href="../#games">See all {total}</a></p>
"#,
            n = items.len(),
            total = crate::games::count_label(),
        );
        let dir = out.join(slug);
        std::fs::create_dir_all(&dir).unwrap();
        let url = format!("{SITE}/{path}");
        let crumb = format!("{name} save editors");
        std::fs::write(dir.join("index.html"), page(&title, &desc, &path, &body, &website_schema(&schema(&format!("Universal Save Editor ({crumb})"), &desc, &url), Some((&crumb, &url))))).unwrap();
        urls.push(url);
    }

    for i in series_pages(&skip) {
        let (title, desc, body) = series_page(i, &skip, &rows);
        let path = format!("{}/", series_slug(i));
        let url = format!("{SITE}/{path}");
        let crumb = format!("{} save editors", crate::series::SERIES[i].name);
        let dir = out.join(series_slug(i));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), page(&title, &desc, &path, &body, &website_schema(&schema(&format!("Universal Save Editor ({crumb})"), &desc, &url), Some((&crumb, &url))))).unwrap();
        urls.push(url);
    }

    // The home page and the most popular games' pages in the app's other languages.
    for (path, html) in lang::pages(&skip, &rows) {
        let dir = out.join(path.trim_end_matches('/'));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), html).unwrap();
        urls.push(format!("{SITE}/{path}"));
    }

    // The questions every game shares, in one place.
    {
        let qa: Vec<(String, String)> = FAQ.iter().map(|(q, a)| (q.to_string(), faq_answer(a, "../"))).collect();
        let url = format!("{SITE}/faq/");
        let body = format!(
            r#"<section class="hero game"><div><h1>{FAQ_H1}</h1>
<p class="lead">{FAQ_LEAD}</p>
<a class="btn" href="{DOWNLOAD}">Download for free</a><a class="btn alt" href="../{WEB_APP}">Use it in your browser</a></div></section>
{}<p><a href="../#games">See all {}</a></p>
"#,
            qa_html(&qa),
            crate::games::count_label(),
        );
        let mut sch: serde_json::Value = serde_json::from_str(&website_schema(&schema("Universal Save Editor (FAQ)", FAQ_DESC, &url), Some(("FAQ", &url)))).unwrap();
        sch["@graph"].as_array_mut().unwrap().push(faq_schema(&url, &qa));
        let dir = out.join("faq");
        std::fs::create_dir_all(&dir).unwrap();
        let sch = sch.to_string().replace("</", "<\\/");
        std::fs::write(dir.join("index.html"), page_in(&Chrome::english("faq/"), FAQ_TITLE, FAQ_DESC, "faq/", &body, &sch, &lang::alternates_of("faq/"))).unwrap();
        urls.push(url);
    }

    // GitHub Pages serves this for unknown addresses.
    let nf = page("Page not found | Universal Save Editor", "That page doesn't exist. Find your game on the Universal Save Editor home page.", "", "<section class=\"hero game\"><div><h1>Page not found</h1>\n<p class=\"lead\">That address doesn't exist. Every supported game is listed on the <a href=\"/#games\">home page</a>.</p></div></section>", &schema("Universal Save Editor", "Free, offline save editor and manager for PC games.", &format!("{SITE}/")))
        .replace("<meta charset=\"utf-8\">", "<meta charset=\"utf-8\">\n<meta name=\"robots\" content=\"noindex\">")
        .replace("href=\"./", "href=\"/");
    std::fs::write(out.join("404.html"), nf).unwrap();
    let signing = r#"<section class="hero game"><div><h1>Code signing policy</h1>
<p class="lead">How the Windows downloads of Universal Save Editor are built and signed.</p></div></section>
<p>Every download on the <a href="https://github.com/Lucasifium/universal-save-editor/releases">Releases page</a> is built by GitHub Actions from the source code in the <a href="https://github.com/Lucasifium/universal-save-editor">public repository</a>, by the release workflow kept in that repository. Nothing is built or uploaded by hand. Each release lists a <code>SHA256SUMS.txt</code> so a download can be checked against what the workflow produced.</p>
<p>The Windows downloads are not code-signed yet, so Windows may warn about them the first time they run; the checksums above are the way to check a download. Signing will be added once the project qualifies for a free open-source signing program.</p>
<h2>Team roles</h2>
<ul>
<li>Committers and reviewers: <a href="https://github.com/Lucasifium">Lucasifium</a></li>
<li>Approvers: <a href="https://github.com/Lucasifium">Lucasifium</a></li>
</ul>
<h2>Privacy</h2>
<p>This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. It edits save files on your own computer. Its only connection is the optional update check, which stays off until you say yes. The Help menu opens web pages in your browser when you pick them.</p>"#;
    let dir = out.join("code-signing");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), page("Code signing policy | Universal Save Editor", "How the Universal Save Editor downloads are built and signed.", "code-signing/", signing, &schema("Universal Save Editor", "Free, offline save editor and manager for PC games.", &format!("{SITE}/")))).unwrap();
    urls.push(format!("{SITE}/code-signing/"));

    // Every indexable page; the 404 page is the only one left out.
    let mut sm = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    let today = today_utc();
    for u in &urls {
        let now = std::fs::read_to_string(page_file(&out, u)).unwrap_or_default();
        let date = before.last_changed(u, &now, &today, &|| committed_on(u));
        let _ = writeln!(sm, "<url><loc>{u}</loc><lastmod>{date}</lastmod></url>");
    }
    sm.push_str("</urlset>\n");
    std::fs::write(out.join("sitemap.xml"), sm).unwrap();
    std::fs::write(out.join("robots.txt"), format!("User-agent: *\nAllow: /\nSitemap: {SITE}/sitemap.xml\n")).unwrap();
    println!("{} pages; full-editor games without a README row: {unmatched:?}", urls.len());
}

/// Every game gets a page of its own: no two catalog entries may share a page name.
#[test]
fn every_game_has_its_own_page_name() {
    let mut seen: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
    for g in GAMES {
        let s = slug(&search_name(g.name));
        if let Some(other) = seen.insert(s.clone(), g.name) {
            panic!("{other:?} and {:?} share the page name {s:?}: give one a distinct name in search_name", g.name);
        }
    }
}

/// Every name in the confirmed-in-game list is a game in the catalog.
#[test]
fn confirmed_in_game_names_are_games() {
    for l in CONFIRMED_IN_GAME.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        assert!(GAMES.iter().any(|g| g.name == l), "{l} is not a supported game");
    }
}

/// The README and Cargo.toml say "N+ PC games and M+ console games"; keep both equal to the registry.
#[test]
fn readme_game_count_matches_registry() {
    let root = std::path::Path::new(ROOT);
    for f in ["README.md", "GAMES.md", "Cargo.toml"] {
        let text = std::fs::read_to_string(root.join(f)).unwrap();
        assert!(with_game_count(&text) == text, "{f} has a stale game count: run `cargo test --profile tests -p site build_site -- --ignored`");
    }
}

/// Every row of the README's game-screens list sits in its own letter's collapsible table (a row
/// outside one renders as a run-on paragraph on GitHub).
#[test]
fn readme_screens_are_grouped() {
    let text = std::fs::read_to_string(std::path::Path::new(ROOT).join("GAMES.md")).unwrap();
    assert!(group_readme_screens(&text) == text, "GAMES.md's game screens are not grouped by letter: run `cargo test --profile tests -p site build_site -- --ignored`");
}

/// The game pictures stay small: 40 / 90 / 140 KB at most per size, and 36 MB in all; every one has
/// all three sizes and a height in the index.
#[test]
fn game_pictures_stay_small() {
    let mut total = 0u64;
    let mut names = std::collections::BTreeSet::new();
    for f in std::fs::read_dir(shots_dir()).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().to_string();
        if n == "index.txt" {
            continue;
        }
        let size = f.metadata().unwrap().len();
        total += size;
        let limit = if n.ends_with("-640.webp") { 40_000 } else if n.ends_with("-1200.webp") { 90_000 } else { 140_000 };
        assert!(n.ends_with(".webp") && size <= limit, "{n} is {size} bytes");
        names.insert(n);
    }
    let heights = shot_heights();
    for n in &names {
        let stem = n.rsplit_once('-').map_or(n.as_str(), |(a, _)| a);
        assert!(heights.contains_key(stem), "{n} is not in index.txt");
    }
    for key in heights.keys() {
        for size in ["640", "1200", "2000"] {
            assert!(names.contains(&format!("{key}-{size}.webp")), "{key} is in index.txt but {key}-{size}.webp is missing");
        }
    }
    assert!(total <= 36_000_000, "pictures weigh {total} bytes");
}

#[test]
fn newest_games_come_from_added_registry_lines() {
    let log = "@@commit\n+    game!(\"B\", \"x\"),\n+    game!(\"A\", \"y\"),\n-    game!(\"C\", \"old\"),\n+    game!(\"C\", \"new\"),\n@@commit\n+    game!(\"A\", \"y\"),\n+    game!(\"D\", \"z\"),\n";
    assert_eq!(added_names(log), ["A", "B", "D"]);
}

/// Tags in `html` open and close in order (only the inline ones the README text produces).
#[cfg(test)]
fn tags_balanced(html: &str) -> bool {
    let mut stack: Vec<&str> = vec![];
    for part in html.split('<').skip(1) {
        const TRACKED: [&str; 6] = ["em", "strong", "code", "p", "ul", "li"];
        let tag = part.split(['>', ' ']).next().unwrap_or("");
        if let Some(close) = tag.strip_prefix('/').filter(|c| TRACKED.contains(c)) {
            if stack.pop() != Some(close) {
                return false;
            }
        } else if TRACKED.contains(&tag) {
            stack.push(tag);
        }
    }
    stack.is_empty()
}

/// Every game page's "What you can edit" comes out whole: each list item has text, closes its
/// brackets and tags, and a text with one part stays a paragraph.
#[test]
fn what_lists_are_well_formed() {
    let rows = readme_rows();
    let mut lists = 0;
    for g in GAMES.iter().filter(|g| crate::games::consoles_of(g.name).is_empty()) {
        let Some(what) = description(g, &rows) else { continue };
        let html = what_html(&what);
        assert!(tags_balanced(&html), "{}: tags don't close in {html}", g.name);
        if html.contains("<ul>") {
            lists += 1;
            let items: Vec<&str> = html.split("<li>").skip(1).map(|i| i.split("</li>").next().unwrap_or("")).collect();
            assert!(items.len() >= 2, "{}: a list of one item", g.name);
            for i in items {
                let text: String = i.split('<').enumerate().map(|(k, p)| if k == 0 { p } else { p.split_once('>').map_or("", |x| x.1) }).collect();
                assert!(text.chars().any(char::is_alphanumeric), "{}: empty list item in {html}", g.name);
                assert_eq!(text.matches('(').count(), text.matches(')').count(), "{}: brackets don't close in {i:?}", g.name);
                assert!(tags_balanced(i), "{}: tags don't close in {i:?}", g.name);
                assert!(!i.starts_with([' ', ';', ',', '.']) && !i.ends_with([';', ',']), "{}: item {i:?}", g.name);
            }
        } else {
            let first = split_top(&what, true);
            assert!(first.first().is_none_or(|f| split_top(f, false).len() < 2), "{}: semicolons but no list", g.name);
        }
    }
    assert!(lists > 5, "only {lists} pages have a list");
}

#[test]
fn what_text_splits_at_top_level_only() {
    let html = what_html("*Party*: gold (and gems; rubies); *Bag*: *level* and `a;b` codes; vs. mode. The save is packed again (checked)");
    // Each part keeps its own label when there are several.
    assert_eq!(html, "<ul>\n<li><em>Party</em>: gold (and gems; rubies)</li>\n<li><em>Bag</em>: <em>level</em> and <code>a;b</code> codes</li>\n<li>vs. mode</li>\n</ul><p>The save is packed again (checked).</p>");
    // A label every item falls under is shown once, above the list.
    assert_eq!(what_html("*Party*: gold; levels"), "<p><em>Party</em>:</p>\n<ul>\n<li>Gold</li>\n<li>Levels</li>\n</ul>");
    assert_eq!(what_html("Gold and levels (all of them)"), "<p>Gold and levels (all of them).</p>");
    assert_eq!(what_html("gold; a key"), "<ul>\n<li>Gold</li>\n<li>A key</li>\n</ul>");
    assert_eq!(md("a **Max** button and *this*"), "a <strong>Max</strong> button and <em>this</em>");
}

#[test]
fn whats_new_has_each_version() {
    let log = "# Changelog\n\nIntro.\n\n## 1.1.0\n\n> Faster *saving*\n\n- One\n- Two `x`\n\n- Three\n\n### Fixed\n- Four\n\n## 1.0.0\nEarlier release.\n";
    let html = whats_new_body(log);
    assert!(html.contains(r#"<h2 id="v1-1-0"><span class="ver">Version 1.1.0</span>Faster <em>saving</em></h2>"#), "{html}");
    assert!(html.contains("<ul>\n<li>One</li>\n<li>Two <code>x</code></li>\n<li>Three</li>\n</ul>\n<h3>Fixed</h3>\n<ul>\n<li>Four</li>\n</ul>"), "{html}");
    assert!(html.contains("<h2 id=\"v1-0-0\">Version 1.0.0</h2>\n<p>Earlier release.</p>"), "{html}");
    assert!(!html.contains("Intro."));
    let pending = whats_new_body("# Changelog\n\n## Unreleased\n\n- Pending\n\n## 1.0.0\n\n- Out\n");
    assert!(!pending.contains("Pending") && !pending.contains("Unreleased") && pending.contains("Version 1.0.0"), "{pending}");
    let real = whats_new_body(include_str!("../../../CHANGELOG.md"));
    for l in real.lines() {
        assert!(tags_balanced(l) || !(l.starts_with("<li>") || l.starts_with("<p>") || l.starts_with("<h")), "{l}");
    }
    assert!(tags_balanced(&real));
    assert!(real.contains(&format!("Version {}", version())), "CHANGELOG.md has no section for this version");
}

#[test]
fn home_search_keys_are_the_apps_short_names() {
    assert_eq!(search_keys("Grand Theft Auto V"), "gta5 gtav|侠盗猎车手,гта|gta");
    let known = search_keys("Baldur's Gate 3");
    assert!(known.starts_with("bg3|") && known.ends_with("|1"), "{known}");
    for (shot, game, page) in HERO_SHOTS {
        assert!(shot_heights().contains_key(*shot), "no picture for {shot}");
        assert!(GAMES.iter().any(|g| format!("{}-save-editor", slug(&search_name(g.name))) == *page && g.name.starts_with(game)), "no page {page} for {game}");
    }
}

/// Writes the English texts the translated pages use, one per line, to the file named by
/// `SITE_KEYS_OUT` (to start a new language's catalog):
///
///     SITE_KEYS_OUT=keys.txt cargo test -p site dump_site_keys -- --ignored
#[test]
#[ignore]
fn dump_site_keys() {
    let rows = readme_rows();
    let _ = lang::take_used();
    let _ = lang::pages(&[], &rows);
    let mut seen = std::collections::HashSet::new();
    let keys: Vec<String> = lang::take_used().into_iter().filter(|k| seen.insert(k.clone())).collect();
    std::fs::write(std::env::var("SITE_KEYS_OUT").expect("SITE_KEYS_OUT"), keys.join("\n") + "\n").unwrap();
    let mut queue: Vec<String> = guides::own_pages().map(guide_queue_name).collect();
    queue.extend(lang::all_queue_names());
    std::fs::write(std::env::var("SITE_KEYS_OUT").unwrap() + ".queue", queue.join("\n") + "\n").unwrap();
}

#[test]
fn translated_pages_have_every_text_translated() {
    let rows = readme_rows();
    let _ = lang::take_missing();
    let _ = lang::take_used();
    let pages = lang::pages(&[], &rows);
    assert_eq!(lang::take_missing(), Vec::<String>::new(), "texts without a translation");
    // Their descriptions say the browser version opens the game.
    assert!(lang::TOP.iter().all(|n| !NEEDS_APP.contains(n)));
    // The home page, the FAQ page and the top games' pages.
    assert_eq!(pages.len(), lang::LANGS.len() * (2 + lang::TOP.len()));
    let used: std::collections::HashSet<String> = lang::take_used().into_iter().collect();
    // Shown only for a game that was reported to work in the game.
    // Shown only for some games, or once players have confirmed a game.
    let mut conditional = vec!["Confirmed in game", "Edited saves of this game have been reported to load and work in the game.", REPORTS[2]];
    for g in GAMES {
        for (q, a) in game_questions(g) {
            conditional.extend([q, a]);
        }
    }
    conditional.sort();
    conditional.dedup();
    for l in lang::LANGS {
        let cat = lang::catalog_of(l);
        for en in &conditional {
            assert!(cat.contains_key(*en), "{}: no translation of {en:?}", l.dir);
        }
        let stale: Vec<&String> = cat.keys().filter(|k| !used.contains(*k) && !conditional.contains(&k.as_str())).collect();
        assert!(stale.is_empty(), "{}: translations of texts the pages no longer use: {stale:?}", l.dir);
        let parsed = lang::parse(match l.dir { "de" => include_str!("site/i18n/de.txt"), "es" => include_str!("site/i18n/es.txt"), "fr" => include_str!("site/i18n/fr.txt"), "pt-br" => include_str!("site/i18n/pt-BR.txt"), "ja" => include_str!("site/i18n/ja.txt"), _ => include_str!("site/i18n/zh-CN.txt") });
        assert_eq!(parsed.len(), cat.len(), "{}: a text is in the catalog twice", l.dir);
    }
}

#[test]
fn translations_keep_the_tags_and_placeholders_of_the_english_text() {
    fn shape(s: &str) -> (Vec<String>, Vec<String>) {
        let (mut tags, mut holes) = (vec![], vec![]);
        let mut rest = s;
        while let Some(i) = rest.find(['<', '{']) {
            let close = if rest[i..].starts_with('<') { '>' } else { '}' };
            let Some(j) = rest[i..].find(close) else { break };
            let piece = rest[i..i + j + 1].to_string();
            if close == '>' { tags.push(piece) } else { holes.push(piece) }
            rest = &rest[i + j + 1..];
        }
        holes.sort();
        (tags, holes)
    }
    for l in lang::LANGS {
        for (en, tr) in lang::catalog_of(l) {
            assert!(!tr.trim().is_empty(), "{}: empty translation of {en:?}", l.dir);
            assert_eq!(shape(en), shape(tr), "{}: tags or placeholders differ in the translation of {en:?}", l.dir);
        }
    }
}

#[test]
fn translated_pages_are_well_formed_and_linked_inside_the_site() {
    let rows = readme_rows();
    let pages = lang::pages(&[], &rows);
    let known: std::collections::HashSet<String> = pages.iter().map(|p| p.0.clone()).collect();
    for (path, html) in &pages {
        assert!(tags_balanced(html), "{path}: unbalanced tags");
        assert!(html.contains("hreflang=\"x-default\""), "{path}: no language alternates");
        assert!(!html.contains("{0}") && !html.contains("{1}"), "{path}: a placeholder was left in");
        // Links to other pages of the languages (not the English ones) point at pages that exist.
        let depth = path.trim_end_matches('/').matches('/').count() + 1;
        for part in html.split("href=\"").skip(1) {
            let href = part.split('"').next().unwrap_or("");
            if href.starts_with('#') || href.starts_with('/') || href.contains(':') {
                continue;
            }
            // Resolve relative to the page's folder.
            let mut dirs: Vec<&str> = path.trim_end_matches('/').split('/').collect();
            let mut rel = href.split('#').next().unwrap_or("");
            while let Some(r) = rel.strip_prefix("../") {
                dirs.pop();
                rel = r;
            }
            let rel = rel.trim_start_matches("./");
            if dirs.first().is_some_and(|d| lang::LANGS.iter().any(|l| l.dir == *d)) && !rel.starts_with("shots") && !rel.ends_with(".css") && !rel.ends_with(".png") && !rel.ends_with(".webmanifest") {
                let target = format!("{}/{}", dirs.join("/"), rel);
                assert!(known.contains(&target), "{path}: links to {target}, which is not a translated page ({depth})");
            }
        }
    }
}

#[test]
fn pages_have_a_skip_link_to_their_content() {
    let rows = readme_rows();
    let mut pages = lang::pages(&[], &rows);
    pages.push(("whats-new/".into(), page("t", "d", "whats-new/", "<h1>x</h1>", "{}")));
    for (path, html) in &pages {
        let skip = html.find("<a class=\"skip\" href=\"#main\">").unwrap_or_else(|| panic!("{path}: no skip link"));
        assert!(skip < html.find("<header>").unwrap_or(0), "{path}: the skip link comes after the menu");
        assert_eq!(html.matches("<main id=\"main\"").count(), 1, "{path}: no target for the skip link");
        assert!(!html.contains("href=\"#main\">Skip to content") || path.split('/').next().is_some_and(|d| !lang::LANGS.iter().any(|l| l.dir == d)), "{path}: skip link not translated");
    }
}

/// Every "N+ (M)" in a text, as (N, M).
fn bracketed_counts(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut found = Vec::new();
    for (i, _) in text.match_indices("+ (") {
        let start = b[..i].iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |k| k + 1);
        let end = text[i + 3..].find(')').map(|k| i + 3 + k);
        if let (Ok(n), Some(Ok(m))) = (text[start..i].parse(), end.map(|e| text[i + 3..e].parse())) {
            found.push((n, m));
        }
    }
    found
}

#[test]
fn readme_games_and_cargo_state_the_same_game_count() {
    let root = std::path::Path::new(ROOT);
    let count = crate::games::count_label();
    for f in ["README.md", "GAMES.md", "Cargo.toml"] {
        let text = std::fs::read_to_string(root.join(f)).unwrap();
        assert!(bracketed_counts(&text).is_empty(), "{f} states an exact game count next to the rounded one");
        if f != "GAMES.md" {
            assert!(text.contains(&count), "{f} does not say \"{count}\": run `cargo test --profile tests -p site build_site -- --ignored`");
        }
    }
}

#[test]
fn pages_bracketed_counts_match_the_catalog() {
    let rows = readme_rows();
    let mut pages = lang::pages(&[], &rows);
    pages.push(("save-manager/".into(), page("t", "d", "save-manager/", &save_manager_body(), "{}")));
    for (path, html) in &pages {
        assert!(bracketed_counts(html).is_empty(), "{path}: states an exact game count next to the rounded one");
    }
}

#[test]
fn pages_state_the_current_game_count() {
    let rows = readme_rows();
    let mut pages = lang::pages(&[], &rows);
    pages.push(("save-manager/".into(), page("t", "d", "save-manager/", &save_manager_body(), "{}")));
    let (pc, console) = crate::games::shown_counts();
    for (path, html) in &pages {
        // Every "N+" big enough to be a game count is a rounded count of the catalog ("590+").
        let b = html.as_bytes();
        for (i, _) in html.match_indices('+') {
            let start = b[..i].iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |k| k + 1);
            let n: usize = html[start..i].parse().unwrap_or(0);
            if n >= 300 {
                assert!(n == pc || n == console, "{path}: states an old game count near {:?}", &html[start.saturating_sub(40)..i + 1]);
            }
        }
        let alt = html.split("og:image:alt\" content=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
        assert!(alt.contains(&pc.to_string()) && alt.contains(&console.to_string()), "{path}: the preview picture's text has no game count: {alt:?}");
    }
    // A translated home page's description has the count too.
    let de = &pages.iter().find(|p| p.0 == "de/").unwrap().1;
    let desc = de.split("name=\"description\" content=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
    assert!(desc.contains(&format!("{pc}+")) && desc.contains(&format!("{console}+")), "{desc}");
}

#[test]
fn translated_pages_wait_in_the_queue_under_unique_names() {
    let names = lang::all_queue_names();
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len());
    assert_eq!(names.len(), lang::LANGS.len() * (1 + lang::TOP.len()));
    assert_eq!(lang::top_games().len(), lang::TOP.len(), "a top game is missing from the catalog");
    for g in lang::top_games() {
        assert!(has_screen(g), "{} has no game screen", g.name);
    }
    // A queued page is left out, and pages about it do not point at it.
    let rows = readme_rows();
    let skip = vec![lang::queue_name(&lang::LANGS[0], None), lang::queue_name(&lang::LANGS[0], Some(lang::top_games()[0]))];
    let pages = lang::pages(&skip, &rows);
    assert_eq!(pages.len(), lang::LANGS.len() * (2 + lang::TOP.len()) - 2);
    assert!(!pages.iter().any(|p| p.0 == "de/" || p.0 == "de/elden-ring-save-editor/"));
    let de = pages.iter().find(|p| p.0 == "de/the-witcher-3-save-editor/").map(|p| &p.1).unwrap();
    assert!(!de.contains("href=\"../elden-ring-save-editor/\"") || de.contains("../../elden-ring-save-editor/"));
}

#[test]
fn engine_guides_have_short_titles_and_belong_to_pages() {
    for g in guides::GUIDES {
        match g.game {
            Some(name) => assert!(GAMES.iter().any(|x| x.name == name), "{name} is not in the catalog"),
            None => {
                assert!(g.title.chars().count() <= 62, "{}: title too long", g.slug);
                assert!(g.desc.chars().count() <= 160, "{}: description too long", g.slug);
                assert!(tags_balanced(&guide_page_body(g, &[])), "{}: unbalanced tags", g.slug);
                assert!(!GAMES.iter().any(|x| slug(&search_name(x.name)) == g.slug.trim_end_matches("-save-editor")), "{}: a game has this page name", g.slug);
            }
        }
        assert!(tags_balanced(&guide_block(g)), "{}: unbalanced tags", g.anchor);
    }
}

/// A queued name whose page is already published is never skipped, so a rebuild cannot delete it.
#[test]
fn queued_names_with_a_live_page_are_not_skipped() {
    let game = GAMES.iter().find(|g| g.name == "Terraria (worlds)").unwrap();
    let live_game = format!("{}-save-editor/index.html", slug(&search_name(game.name)));
    let l = &lang::LANGS[0];
    let live_home = format!("{}/index.html", l.dir);
    let queue = vec![game.name.to_string(), lang::queue_name(l, None), "No Such Game".to_string(), GAMES[0].name.to_string()];
    let live = live_queue_names(&queue, &|p| p == live_game || p == live_home);
    assert_eq!(live, vec![game.name.to_string(), lang::queue_name(l, None)]);
    assert!(live_queue_names(&queue, &|_| false).is_empty());
}

/// The README, GAMES.md, Cargo.toml and the published pages state the game count only as the
/// catalog count rounded down to ten ("680+"), never with the exact number next to it.
#[test]
fn every_published_game_count_matches_the_catalog() {
    fn counts(text: &str) -> Vec<(usize, usize)> {
        let b = text.as_bytes();
        let mut out = vec![];
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'+' && b.get(i + 1) == Some(&b' ') && b.get(i + 2) == Some(&b'(') && i > 0 && b[i - 1].is_ascii_digit() {
                let digits = |from: usize| text[from..].bytes().take_while(u8::is_ascii_digit).count();
                let n = digits(i + 3);
                if n > 0 && text.as_bytes().get(i + 3 + n) == Some(&b')') {
                    out.push((i, text[i + 3..i + 3 + n].parse().unwrap()));
                }
            }
            i += 1;
        }
        out
    }
    fn walk(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, files);
            } else if p.extension().is_some_and(|x| x == "html" || x == "xml") {
                files.push(p);
            }
        }
    }
    let root = std::path::Path::new(ROOT);
    let mut files: Vec<std::path::PathBuf> = ["README.md", "GAMES.md", "Cargo.toml"].iter().map(|f| root.join(f)).collect();
    walk(&root.join("docs"), &mut files);
    for f in files {
        // The browser version is built separately.
        if f.starts_with(root.join("docs/app")) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let exact = format!("{} supported games", GAMES.len());
        assert!(!text.contains(&exact), "{}: exact game count in a link: run `cargo test --profile tests -p site build_site -- --ignored`", f.display());
        for (at, n) in counts(&text) {
            panic!("{}: exact game count {n} at byte {at}: run `cargo test --profile tests -p site build_site -- --ignored`", f.display());
        }
    }
}

/// Every game with a screen has a row of its own in GAMES.md, or shares one that names it.
#[test]
fn games_list_has_every_screen() {
    let rows = readme_rows();
    let names: Vec<String> = rows.iter().map(|r| norm(&r.0)).collect();
    let missing: Vec<&str> = GAMES
        .iter()
        .filter(|g| has_screen(g))
        .filter(|g| {
            let short = norm(g.name.split(" (").next().unwrap_or(g.name));
            let shared = match g.name {
                "Dishonored 2 / Death of the Outsider" => "dishonored 2",
                "Like a Dragon Gaiden: The Man Who Erased His Name" => "like a dragon gaiden",
                "The Legend of Zelda: Oracle of Seasons (Game Boy Color, emulator saves)" => "oracle of ages and oracle of seasons",
                "The Sims 2 / The Sims 2 Legacy Collection" => "the sims 2",
                "S.T.A.L.K.E.R.: Call of Pripyat" => "call of pripyat",
                "S.T.A.L.K.E.R.: Clear Sky" => "clear sky",
                "S.T.A.L.K.E.R.: Lost Alpha" => "lost alpha",
                n if n.starts_with("Farming Simulator ") => "farming simulator 15 17 19 22 and 25",
                _ => &short,
            };
            !names.iter().any(|n| n.contains(shared)) && readme_row(g, &rows).is_none_or(|(score, _)| score < 60)
        })
        .map(|g| g.name)
        .collect();
    assert!(missing.is_empty(), "no row in GAMES.md for {missing:#?}");
}

/// The "More save editors" lists must depend only on the catalog: building twice gives the same
/// lists, and adding a game elsewhere in the list does not move a game's neighbours around.
#[test]
fn related_lists_are_stable() {
    let pages: Vec<(&str, String)> = GAMES.iter().take(60).map(|g| (g.name, format!("{}-save-editor", slug(&search_name(g.name))))).collect();
    let g = GAMES.iter().take(60).nth(30).unwrap();
    let first = related_html(g, &pages, &[]);
    assert_eq!(first, related_html(g, &pages, &[]), "same catalog, different list");
    // Shifting every position (a new game sorted first) must not change the picks, except by the new game itself.
    let mut shifted = pages.clone();
    shifted.insert(0, ("Zzz Unrelated Test Game", "zzz-save-editor".to_string()));
    let after = related_html(g, &shifted, &[]);
    let names = |s: &str| s.split("<li><a href").skip(1).map(|x| x.split("</li>").next().unwrap_or(x).to_string()).collect::<std::collections::HashSet<_>>();
    let overlap = names(&first).intersection(&names(&after)).count();
    assert!(overlap >= 5, "adding one game reshuffled the list ({overlap}/6 kept)");
}

#[cfg(test)]
mod single_player_list_tests {
    use super::*;

    /// Every name in the single-player list is a real game, and games with an online mode are not on it.
    #[test]
    fn single_player_list_names_real_games() {
        for name in include_str!("site/single_player_only.txt").lines().filter(|l| !l.is_empty()) {
            assert!(GAMES.iter().any(|g| g.name == name), "{name} is not a game");
        }
        for online in ["Red Dead Redemption 2", "Elden Ring", "Palworld", "Terraria (characters)"] {
            assert!(!single_player_only(online), "{online} has an online mode");
        }
        assert!(single_player_only("Deltarune"));
    }
}

#[cfg(test)]
mod needs_app_tests {
    use super::*;

    #[test]
    fn every_name_is_a_listed_game() {
        for n in NEEDS_APP {
            assert!(crate::games::GAMES.iter().any(|g| g.name == *n), "{n} is not in the games list");
        }
    }
}

#[test]
fn series_pages_are_gated_and_list_every_game_of_the_series() {
    let rows = readme_rows();
    let all = series_pages(&[]);
    assert_eq!(all.len(), SERIES_PAGES.len(), "a name in SERIES_PAGES is not a series");
    for &i in &all {
        assert!(series_games(i).count() >= 4, "{} has too few games for a page", crate::series::SERIES[i].name);
    }
    let mut dirs: Vec<String> = GAMES.iter().map(|g| format!("{}-save-editor", slug(&search_name(g.name)))).chain(GENRES.iter().map(|g| g.1.to_string())).collect();
    let mut texts = std::collections::HashSet::new();
    for &i in &all {
        let name = series_queue_name(i);
        assert!(!GAMES.iter().any(|g| g.name == name), "{name} is also a game");
        assert!(!series_pages(&[name.clone()]).contains(&i));
        assert_eq!(live_queue_names(&[name.clone()], &|p| p == format!("{}/index.html", series_slug(i))), [name.clone()]);
        assert!(live_queue_names(&[name], &|_| false).is_empty());
        assert!(!dirs.contains(&series_slug(i)), "{}", series_slug(i));
        dirs.push(series_slug(i));
        let (title, desc, body) = series_page(i, &[], &rows);
        assert!(title.chars().count() <= 60 && desc.chars().count() <= 160, "{title} / {desc}");
        assert!(texts.insert(title));
        assert!(tags_balanced(&body), "{body}");
        assert!(series_games(i).all(|g| body.contains(&format!("<strong>{}</strong>", esc(g.name)))));
    }
    // A game whose page is still in the queue is listed without a link.
    let re = all.iter().copied().find(|&i| crate::series::SERIES[i].name == "Resident Evil").unwrap();
    let village = "Resident Evil Village";
    assert!(series_page(re, &[], &rows).2.contains("../resident-evil-village-save-editor/"));
    assert!(!series_page(re, &[village.to_string()], &rows).2.contains("../resident-evil-village-save-editor/"));
    assert!(series_links_html(&(0..crate::series::SERIES.len()).map(series_queue_name).collect::<Vec<_>>()).is_empty());
}

/// Every published page can be reached by following links from the home page.
#[test]
fn every_page_is_linked_from_another_page() {
    let docs = std::path::Path::new(ROOT).join("docs");
    let read = |dir: &str| std::fs::read_to_string(docs.join(dir).join("index.html")).ok();
    let mut seen = std::collections::BTreeSet::from([String::new()]);
    let mut open = vec![String::new()];
    while let Some(dir) = open.pop() {
        let Some(html) = read(&dir) else { continue };
        for link in html.split("<a ").skip(1).filter_map(|a| a.split('>').next()?.split_once("href=")?.1.trim_matches('"').split(['"', '#', '?', ' ']).next()) {
            let mut at: Vec<&str> = if link.starts_with(['/', 'h']) { vec![] } else { dir.split('/').filter(|p| !p.is_empty()).collect() };
            let link = link.strip_prefix(SITE).unwrap_or(link);
            if link.contains(':') {
                continue;
            }
            for p in link.split('/').filter(|p| !p.is_empty() && *p != "." && *p != "index.html") {
                if p == ".." {
                    at.pop();
                } else {
                    at.push(p);
                }
            }
            let to = at.join("/");
            if !seen.contains(&to) && docs.join(&to).join("index.html").exists() {
                seen.insert(to.clone());
                open.push(to);
            }
        }
    }
    let map = std::fs::read_to_string(docs.join("sitemap.xml")).unwrap();
    let alone: Vec<&str> = map.split("<loc>").skip(1).filter_map(|l| l.split("</loc>").next()).map(|u| u.trim_start_matches(SITE).trim_matches('/')).filter(|d| !seen.contains(*d)).collect();
    assert!(alone.is_empty(), "no page links to {alone:?}");
}
