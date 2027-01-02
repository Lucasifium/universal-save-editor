// Build script: packs the translations, the game definitions and the name lists of the dedicated editors, draws the app
// icon (src/icon.rs) and embeds it, with the program's name, into the Windows executable. For Android and macOS builds it
// also writes the icon as PNGs into OUT_DIR/icons, which the packaging scripts pick up.

use pack::{catalog, files_in, write_packed};

#[path = "src/icon.rs"]
mod icon;

/// Packs the translations (src/i18n/*.txt) for `src/i18n.rs`: i18n_ids.bin has the id of every
/// English text once, and i18n_<language>.lzma the translations in the same order, one a line,
/// with an empty line for a text that isn't in the catalog.
fn pack_catalogs(out_dir: &std::path::Path) {
    let dir = pack::crate_dir().join("src").join("i18n");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut catalogs = vec![];
    for e in std::fs::read_dir(&dir).expect("src/i18n").flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "txt") {
            catalogs.push((p.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).expect("catalog")));
        }
    }
    catalogs.sort();
    let mut order: Vec<String> = vec![];
    let mut ids = std::collections::HashMap::new();
    let mut tables = vec![];
    for (code, text) in &catalogs {
        let mut table = std::collections::HashMap::new();
        for (english, translation) in catalog::parse(text) {
            let id = catalog::text_id(&english);
            let known = ids.entry(id).or_insert_with(|| {
                order.push(english.clone());
                english.clone()
            });
            assert_eq!(*known, english, "two texts with the same id: change catalog::text_id");
            table.insert(english, translation.into_owned());
        }
        tables.push((code, table));
    }
    let id_bytes: Vec<u8> = order.iter().flat_map(|k| catalog::text_id(k).to_le_bytes()).collect();
    std::fs::write(out_dir.join("i18n_ids.bin"), id_bytes).expect("write text ids");
    std::thread::scope(|s| {
        for (code, table) in &tables {
            let order = &order;
            s.spawn(move || {
                let lines: Vec<&str> = order.iter().map(|k| table.get(k).map_or("", String::as_str)).collect();
                write_packed(out_dir, &format!("i18n_{code}.lzma"), lines.join("\n").as_bytes());
            });
        }
    });
}

/// Packs the game definitions in data/games/*.toml for `game_ui/simple`. Adding a game definition
/// is adding a file there, no Rust change.
fn pack_games(out_dir: &std::path::Path) {
    let mut games = vec![];
    for f in files_in(&pack::crate_dir().join("data").join("games"), &["toml"]) {
        println!("cargo:rerun-if-changed={}", f.display());
        games.extend(f.file_name().unwrap().to_string_lossy().as_bytes());
        games.push(b'\n');
        games.extend(std::fs::read(&f).expect("game definition"));
        games.push(0);
    }
    write_packed(out_dir, "games.lzma", &games);
}

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    let out_dir = pack::out_dir();
    // The translations have their own packing.
    pack::texts_except(&["i18n/"]);
    pack_games(&out_dir);
    pack_catalogs(&out_dir);
    let ico_path = out_dir.join("app.ico");
    std::fs::write(&ico_path, icon::ico(&[16, 24, 32, 48, 64, 128, 256])).expect("write icon");

    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let png_sizes: &[u32] = match os.as_str() {
        "android" => &[48, 72, 96, 144, 192],
        "macos" => &[16, 32, 64, 128, 256, 512, 1024],
        _ => &[],
    };
    if !png_sizes.is_empty() {
        let dir = out_dir.join("icons");
        std::fs::create_dir_all(&dir).expect("icons dir");
        for &s in png_sizes {
            std::fs::write(dir.join(format!("{s}.png")), icon::png(s)).expect("write png");
        }
    }

    if os == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.set("FileDescription", "Universal Save Editor");
        res.set("ProductName", "Universal Save Editor");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed icon: {e}");
        }
    }
}
