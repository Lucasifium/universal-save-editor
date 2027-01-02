//! Pages for console games. `console_pages.txt` lists the catalog names that have one; the rest
//! appear only under their console on the home page.

use super::*;

/// The console games with a page of their own, in the order they were added.
pub(super) fn published() -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/site/console_pages.txt");
    std::fs::read_to_string(path).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// The names people use for consoles whose catalog heading differs.
fn short_label(console: &str) -> &str {
    match console {
        "PlayStation" => "PS1",
        "PlayStation 2" => "PS2",
        "PlayStation 3" => "PS3",
        "PlayStation 4" => "PS4",
        "PlayStation 5" => "PS5",
        "Nintendo DS" => "DS",
        c => c,
    }
}

/// The game's name without the console in brackets.
fn base(name: &str) -> &str {
    match name.rfind('(') {
        Some(i) if name.ends_with(')') => name[..i].trim_end(),
        _ => name,
    }
}

fn consoles_text(g: &GameInfo) -> String {
    crate::games::consoles_of(g.name).into_iter().map(short_label).collect::<Vec<_>>().join(" and ")
}

/// "Final Fantasy X PS2": what the page is called, so it never shares a name with the PC game's.
fn title_name(g: &GameInfo) -> String {
    let base = base(g.name);
    // The memory card entries already name their console.
    if g.name.starts_with("PlayStation") {
        base.to_string()
    } else {
        format!("{base} {}", consoles_text(g))
    }
}

pub(super) fn page_slug(g: &GameInfo) -> String {
    format!("{}-save-editor", slug(&title_name(g)))
}

/// How a save gets from a real console to a computer and back.
fn transfer(console: &str) -> &'static str {
    match console {
        "PlayStation" => "From a real PlayStation, read the memory card with a card reader such as a PS3 Memory Card Adaptor and MemcardRex, and export the save. Write it back to the card the same way.",
        "PlayStation 2" => "From a real PS2, copy the save to a USB stick as a .psu file with uLaunchELF, and copy the edited file back to the memory card with the same program.",
        "PlayStation 3" => "From a real PS3, copy the save to a USB stick. PS3 saves are encrypted, and the editor opens some of them as they are; for the others, decrypt them first with a tool such as Apollo Save Tool, which can also sign them again.",
        "PlayStation 4" | "PlayStation 5" => "A save from a real console is encrypted and tied to your account. It has to be decrypted with a save tool before the editor can open it, and encrypted again with the same tool before the console will load it.",
        "PSP" => "On a PSP, saves are in PSP/SAVEDATA on the Memory Stick, one folder per save. Keep a copy of the whole folder before you change anything.",
        "PS Vita" => "From a real Vita, the save has to be taken off the console unlocked, for example with VitaShell, and put back the same way.",
        "NES" | "SNES" | "Sega Genesis" | "Master System" => "From a real cartridge, read the battery save with a cartridge dumper, and write the edited save back with the same device.",
        "N64" => "From real hardware, read the save from the cartridge or Controller Pak with a dumper, and write the edited save back with the same device.",
        "Game Boy" | "GBA" => "From a real cartridge, read the save with a cartridge reader such as GBxCart RW, and write the edited save back with the same device.",
        "Nintendo DS" => "From a real DS game card, dump the save with GodMode9i on a DSi or 3DS, and restore the edited save with the same tool.",
        "3DS" => "From a real 3DS, back the save up with Checkpoint or JKSM, edit the copy on your computer, then restore it with the same tool.",
        "GameCube" => "From a real GameCube memory card, export the save as a .gci file with GCMM on a Wii, and import the edited file the same way.",
        "Wii" => "From a real Wii, export the save decrypted with a save manager such as SaveGame Manager GX, and import the edited copy with the same program.",
        "Wii U" => "From a real Wii U, back the save up with a tool such as SaveMii, and restore the edited copy with the same tool.",
        "Switch" | "Switch 2" => "From a real console, the save has to be dumped with a homebrew save manager such as JKSV and restored with the same program. A console without homebrew can't export its saves.",
        "Xbox" | "Xbox 360" => "From a real console, copy the save to a USB drive and take the game's file out of the container with an Xbox save tool, then put the edited file back the same way.",
        "Dreamcast" => "From a real Dreamcast, copy the save off the VMU as a .vms or .dci file, and copy the edited file back.",
        "Sega CD" | "Sega Saturn" => "From real hardware, copy the console's backup memory to a computer with a save transfer device, and write it back the same way.",
        _ => "Copy the save file to your computer, edit it, and copy it back where it came from.",
    }
}

/// The catalog's own account of the screen, or else what any game page would say.
fn what(g: &GameInfo, rows: &[(String, String)]) -> Option<String> {
    match g.support.strip_prefix("Dedicated editor:") {
        Some(t) => {
            let t = t.trim().split_once(". Checked on ").map_or(t.trim(), |(t, _)| t);
            let mut c = t.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>().trim_end_matches('.').to_string() + ".")
        }
        None => description(g, rows),
    }
}

/// Writes one console game's page and returns its address below the site's root.
pub(super) fn write_page(out: &std::path::Path, g: &GameInfo, rows: &[(String, String)], published: &[&GameInfo], pc_pages: &[(&str, String)], skip: &[String]) -> String {
    let s = page_slug(g);
    let path = format!("{s}/");
    let name = title_name(g);
    let consoles = crate::games::consoles_of(g.name);
    let on = consoles_text(g);
    let what = what(g, rows);
    let (lvl, lvl_note) = level(g);
    let lead = match lvl {
        "Dedicated editor" => format!("A dedicated editor for {} saves from the {on}, with names for items and values. Open a save from an emulator or one copied off your console, change what you want and load it in the game.", base(g.name)),
        _ => format!("Open a {} save from the {on}, change its values and load it in the game.", base(g.name)),
    };
    let transfers: String = consoles
        .iter()
        .map(|c| (short_label(c), transfer(c)))
        .map(|(c, t)| if consoles.len() > 1 { format!("<p><strong>{c}:</strong> {t}</p>") } else { format!("<p>{t}</p>") })
        .collect();
    // The same game on PC has its own page, with its own save format.
    let pc = pc_pages
        .iter()
        .find(|(n, _)| base(n) == base(g.name))
        .map(|(n, dir)| format!("<p>Playing on PC? See the <a href=\"../{dir}/\">{} save editor</a>.</p>\n", esc(n)))
        .unwrap_or_default();
    // Other games on the same console, picked by name so the list doesn't depend on the order pages were added.
    let rank = |other: &str| -> u64 { g.name.bytes().chain(std::iter::once(0)).chain(other.bytes()).fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) };
    let mut near: Vec<&&GameInfo> = published.iter().filter(|o| o.name != g.name && crate::games::consoles_of(o.name).iter().any(|c| consoles.contains(c))).collect();
    near.sort_by_key(|o| rank(o.name));
    let links: String = near.iter().take(6).map(|o| format!(r#"<li><a href="../{}/">{}</a></li>"#, page_slug(o), esc(&title_name(o)))).collect();
    let related = if links.is_empty() { String::new() } else { format!("<h2>More {on} save editors</h2>\n<ul class=\"grid more\">{links}</ul>\n") };
    let online = consoles.iter().any(|c| matches!(*c, "PlayStation 3" | "PlayStation 4" | "PlayStation 5" | "Switch" | "Switch 2" | "Xbox 360")) && !single_player_only(g.name);
    let online = if online { "<p>Use an edited save offline only. Online modes can treat it as cheating and flag your account.</p>\n" } else { "" };
    let web = !needs_app(g);
    let mut body = String::new();
    let _ = write!(
        body,
        r#"<section class="hero game"><div><h1>{h} save editor</h1>
<p class="lead">{lead}</p>
<div class="badges"><span class="badge free">Free</span><span class="badge">Offline</span><span class="badge">{lvl}</span>{confirmed}</div>
<a class="btn" href="{DOWNLOAD}">Download for free</a>{web_button}</div></section>
<h2>What you can edit</h2>
<div class="card what">{what}</div>
{shot}<h2>Which save file to open</h2>
<div class="card"><p>Where it is: <code>{folder}</code></p><p>File: <code>{files}</code></p></div>
<h2>Getting the save off a {on} and back</h2>
<div class="card">{transfers}<p>With an emulator there is nothing to copy off: open the file the emulator writes, with the game closed.</p></div>
<h2>How to edit the save</h2>
<ol>
<li><a href=#download>Download the editor</a> and run it{or_web}.</li>
<li>Keep a copy of your save somewhere safe.</li>
<li>Open the save file, or drag it onto the window.</li>
<li>Change what you want, then <em>Save</em>. The editor checks the new file and backs up the old one first.</li>
</ol>
{online}{guide}{in_game}{pc}{related}<p>Questions that apply to every game are answered in the <a href="../faq/">FAQ</a>. <a href="../#games">See all {total}</a></p>
"#,
        h = esc(&name),
        lead = esc(&lead),
        confirmed = if confirmed_in_game(g.name) { r#"<span class="badge ok">Confirmed in game</span>"# } else { "" },
        web_button = if web { format!(r#"<a class="btn alt" href="../{WEB_APP}">Use it in your browser</a>"#) } else { String::new() },
        what = what.as_deref().map(what_html).unwrap_or_else(|| format!("<p>{}</p>", esc(lvl_note))),
        shot = shot_html(&s, g.name, what.as_deref()),
        folder = esc(g.folder),
        files = esc(g.files),
        or_web = if web { format!(r#", or use the <a href="../{WEB_APP}">online save editor</a> in your browser"#) } else { String::new() },
        guide = guides::guide_for(g.name).map(guide_block).unwrap_or_default(),
        in_game = in_game_html(g.name),
        total = crate::games::count_label(),
    );
    let title = [format!("{name} Save Editor: free and offline | Universal Save Editor"), format!("{name} Save Editor | Universal Save Editor"), format!("{name} Save Editor: free and offline")]
        .into_iter()
        .find(|t| t.chars().count() <= 62)
        .unwrap_or_else(|| format!("{name} Save Editor"));
    let shows = what.as_deref().map(card_blurb).filter(|b| !b.is_empty());
    let desc = shows
        .map(|b| format!("Free {name} save editor. {}", b.trim_end_matches('.')))
        .map(|d| match d.char_indices().nth(150) {
            Some((cut, _)) => format!("{}\u{2026}", d[..cut].rsplit_once(' ').map_or(&d[..cut], |x| x.0).trim_end_matches([',', ';', ':'])),
            None => format!("{d}."),
        })
        .unwrap_or_else(|| format!("Free {name} save editor for saves from an emulator or your console."));
    let url = format!("{SITE}/{path}");
    let schema_json = website_schema(&schema(&format!("Universal Save Editor ({name} save editor)"), &desc, &url), Some((&format!("{name} Save Editor"), &url)));
    let dir = out.join(&s);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), page_in(&Chrome::english(&path), &title, &desc, &path, &body, &schema_json, &lang::alternates(skip, Some(g)))).unwrap();
    path
}

/// Every name in the list is a console game, listed once.
#[test]
fn console_pages_are_console_games() {
    let mut seen = std::collections::HashSet::new();
    for n in published() {
        assert!(GAMES.iter().any(|g| g.name == n && !crate::games::consoles_of(g.name).is_empty()), "{n} is not a console game");
        assert!(seen.insert(n.clone()), "{n} is listed twice");
    }
}

/// No two console games, and no console and PC game, may share a page name.
#[test]
fn console_games_have_page_names_of_their_own() {
    let mut seen: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
    for g in GAMES {
        let s = if crate::games::consoles_of(g.name).is_empty() { format!("{}-save-editor", slug(&search_name(g.name))) } else { page_slug(g) };
        if let Some(other) = seen.insert(s.clone(), g.name) {
            panic!("{other:?} and {:?} share the page name {s:?}", g.name);
        }
    }
}
