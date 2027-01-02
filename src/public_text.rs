//! Public text says what the editor does, not how a game was tried out while it was written.

use std::path::{Path, PathBuf};

/// Phrases that don't belong in anything a player reads, lower case, English first and then the
/// same ideas as they would come out in the interface languages.
const BANNED: &[&str] = &[
    "public save", "public campaign", "public sample", "public test", "checked on", "not tried", "not yet tried",
    "untested", "tried in the game", "tested in the game", "verified against", "round-tripped on",
    "öffentlichen spielst", "öffentliche spielst", "öffentlichen kampagnenspielst", "öffentlichen testdatei",
    "sauvegardes publiques", "sauvegarde publique", "partidas públicas", "saves públicos", "salvataggi pubblici",
    "publicznych zapis", "публичных сохран", "общедоступных сохран", "herkese açık kayıt",
    "公開セーブ", "公開されているセーブ", "공개 세이브", "公开存档", "公開存檔",
    "im spiel getestet", "testé en jeu", "non testé", "probado en el juego", "sin probar", "testado no jogo",
    "não testado", "non testato", "nieprzetestowan", "не проверено в игре", "oyunda denenmedi",
    "ゲーム内で未検証", "未検証", "게임에서 테스트하지", "未经测试", "未經測試",
];

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

#[test]
fn public_text_does_not_say_how_games_were_checked() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = ["GAMES.md", "README.md", "CHANGELOG.md", "crates/games/src/games.rs"].iter().map(|f| root.join(f)).collect();
    walk(&root.join("src/i18n"), "txt", &mut files);
    walk(&root.join("crates/site/src/site/i18n"), "txt", &mut files);
    walk(&root.join("help"), "md", &mut files);
    walk(&root.join("docs"), "html", &mut files);
    let mut found = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (n, line) in text.lines().enumerate() {
            let line = line.to_lowercase();
            // Only at the start of a word: "Old Republic save" is a game's name.
            let at_word = |p: &str| line.match_indices(p).any(|(i, _)| !line[..i].ends_with(|c: char| c.is_ascii_alphabetic()));
            if let Some(p) = BANNED.iter().find(|p| at_word(p)) {
                found.push(format!("{}:{}: {p}", f.strip_prefix(root).unwrap_or(&f).display(), n + 1));
            }
        }
    }
    assert!(found.is_empty(), "say what the player can do instead:\n{}", found.join("\n"));
}

/// How a save is stored is the editor's business. A description says what the player can change.
const INTERNALS: &[&str] = &[
    "checksum", "crc", "md5", "sha-", "sha1", "zlib", "gzip", "xor", "packed", "unpack", "encrypt", "scrambl",
    "cipher", "compressed", "made again", "written again", "redone",
];

/// Places where one of those words is something the player needs: a file to get first, or a folder's name.
const NEEDED: &[&str] = &["keep gamedata.bin encrypted", r"\unpacking"];

#[test]
fn game_descriptions_leave_out_how_saves_are_stored() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut texts: Vec<(String, String)> = crate::games::GAMES.iter().map(|g| (g.name.to_string(), g.support.to_string())).collect();
    let mut files = Vec::new();
    walk(&root.join("data/games"), "toml", &mut files);
    walk(&root.join("src/game_ui/simple"), "rs", &mut files);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for line in text.lines().map(str::trim_start) {
            let said = ["subtitle = ", "place = ", "note = ", concat!("subtitle: t", "x("), concat!("place: t", "x("), concat!("note: t", "x(")];
            if said.iter().any(|s| line.starts_with(s)) {
                texts.push((f.strip_prefix(root).unwrap_or(&f).display().to_string(), line.to_string()));
            }
        }
    }
    let mut found = Vec::new();
    for (place, text) in texts {
        let mut text = text.to_lowercase();
        for need in NEEDED {
            text = text.replace(need, "");
        }
        let at_word = |p: &str| text.match_indices(p).any(|(i, _)| !text[..i].ends_with(|c: char| c.is_ascii_alphabetic()));
        if let Some(p) = INTERNALS.iter().find(|p| at_word(p)) {
            found.push(format!("{place}: {p}"));
        }
    }
    assert!(found.is_empty(), "say what the player can edit instead:\n{}", found.join("\n"));
}
