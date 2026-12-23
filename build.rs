// Build script: packs the translations and name lists, draws the app icon (src/icon.rs) and embeds it, with the
// program's name, into the Windows executable. For Android and macOS builds it also writes the icon as PNGs into
// OUT_DIR/icons, which the packaging scripts pick up.

#[path = "src/icon.rs"]
mod icon;
#[path = "src/i18n/pack.rs"]
mod pack;

/// `data` as an .lzma file.
fn lzma(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let options = lzma_rust2::LzmaOptions::with_preset(9);
    let mut w = lzma_rust2::LzmaWriter::new_use_header(Vec::new(), &options, Some(data.len() as u64)).expect("lzma");
    w.write_all(data).expect("lzma");
    w.finish().expect("lzma")
}

/// Writes `data`, packed, as `name` in OUT_DIR. This script runs again after any change under src, so
/// a file whose data (and this script) didn't change since the last run is left alone.
fn write_packed(out_dir: &std::path::Path, name: &str, data: &[u8]) {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    (include_str!("build.rs"), data).hash(&mut h);
    let stamp = format!("{:016x} {}", h.finish(), data.len());
    let (file, stamp_file) = (out_dir.join(name), out_dir.join(format!("{name}.stamp")));
    if file.is_file() && std::fs::read_to_string(&stamp_file).is_ok_and(|s| s == stamp) {
        return;
    }
    let _ = std::fs::remove_file(&stamp_file);
    std::fs::write(&file, lzma(data)).expect("write packed file");
    std::fs::write(&stamp_file, stamp).expect("write stamp");
}

/// Packs the translations (src/i18n/*.txt) for `src/i18n.rs`: i18n_ids.bin has the id of every
/// English text once, and i18n_<language>.lzma the translations in the same order, one a line,
/// with an empty line for a text that isn't in the catalog.
fn pack_catalogs(out_dir: &std::path::Path) {
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("src").join("i18n");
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
        for (english, translation) in pack::parse(text) {
            let id = pack::text_id(&english);
            let known = ids.entry(id).or_insert_with(|| {
                order.push(english.clone());
                english.clone()
            });
            assert_eq!(*known, english, "two texts with the same id: change pack::text_id");
            table.insert(english, translation.into_owned());
        }
        tables.push((code, table));
    }
    let id_bytes: Vec<u8> = order.iter().flat_map(|k| pack::text_id(k).to_le_bytes()).collect();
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

/// Every file under `dir` with one of these extensions, sorted.
fn files_in(dir: &std::path::Path, extensions: &[&str]) -> Vec<std::path::PathBuf> {
    let (mut dirs, mut out) = (vec![dir.to_path_buf()], vec![]);
    while let Some(d) = dirs.pop() {
        println!("cargo:rerun-if-changed={}", d.display());
        for p in std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| extensions.iter().any(|e| x == *e)) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// Packs the name lists (.tsv, .txt and .json files of 4 KB and more under src) and the game definitions
/// in data/games/*.toml for `src/packed_text.rs`. Adding a game definition is adding a file
/// there, no Rust change.
fn pack_texts(out_dir: &std::path::Path) {
    let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let src = root.join("src");
    let mut texts: Vec<(String, Vec<u8>)> = vec![];
    for f in files_in(&src, &["tsv", "txt", "json"]) {
        let name = f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        // Translations have their own packing; the website and test files aren't in the program.
        if name.starts_with("i18n/") || name.starts_with("site/") || name.starts_with("apollo/") {
            continue;
        }
        println!("cargo:rerun-if-changed={}", f.display());
        let text = std::fs::read(&f).expect("name list");
        if text.len() >= 4096 {
            texts.push((name, text));
        }
    }
    let mut games = vec![];
    for f in files_in(&root.join("data").join("games"), &["toml"]) {
        println!("cargo:rerun-if-changed={}", f.display());
        games.extend(f.file_name().unwrap().to_string_lossy().as_bytes());
        games.push(b'\n');
        games.extend(std::fs::read(&f).expect("game definition"));
        games.push(0);
    }
    write_packed(out_dir, "games.lzma", &games);
    let mut list = String::from("static GAME_DEFINITIONS: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/games.lzma\"));\nconst FILES: &[(&str, &[u8])] = &[\n");
    for (i, (name, _)) in texts.iter().enumerate() {
        list.push_str(&format!("    ({name:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/text{i}.lzma\"))),\n"));
    }
    list.push_str("];\n");
    std::fs::write(out_dir.join("packed_text.rs"), list).expect("write the list of texts");
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some((i, (_, text))) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|i| Some((i, texts.get(i)?))) {
                    write_packed(out_dir, &format!("text{i}.lzma"), text);
                }
            });
        }
    });
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon.rs");
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    pack_texts(&out_dir);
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
