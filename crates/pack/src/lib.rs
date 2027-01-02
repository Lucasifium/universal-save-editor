//! Packs the name lists and the translations while the editor is built. Every crate that has name
//! lists calls `texts` from its build.rs, and reads them through `base::packed_text`.

use std::path::{Path, PathBuf};

#[allow(dead_code)]
#[path = "../../base/src/i18n/pack.rs"]
pub mod catalog;

/// `data` as an .lzma file.
fn lzma(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let options = lzma_rust2::LzmaOptions::with_preset(9);
    let mut w = lzma_rust2::LzmaWriter::new_use_header(Vec::new(), &options, Some(data.len() as u64)).expect("lzma");
    w.write_all(data).expect("lzma");
    w.finish().expect("lzma")
}

/// Writes `data`, packed, as `name` in OUT_DIR. Build scripts run again after any change
/// to the lists, so a file whose data (and this packer) didn't change since the last run is left alone.
pub fn write_packed(out_dir: &Path, name: &str, data: &[u8]) {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    (include_str!("lib.rs"), data).hash(&mut h);
    let stamp = format!("{:016x} {}", h.finish(), data.len());
    let (file, stamp_file) = (out_dir.join(name), out_dir.join(format!("{name}.stamp")));
    if file.is_file() && std::fs::read_to_string(&stamp_file).is_ok_and(|s| s == stamp) {
        return;
    }
    let _ = std::fs::remove_file(&stamp_file);
    std::fs::write(&file, lzma(data)).expect("write packed file");
    std::fs::write(&stamp_file, stamp).expect("write stamp");
}

/// Where the build script being run writes its files.
pub fn out_dir() -> PathBuf {
    PathBuf::from(std::env::var("OUT_DIR").unwrap())
}

/// The folder of the crate being built.
pub fn crate_dir() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
}

/// Every file under `dir` with one of these extensions, sorted.
pub fn files_in(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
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

/// Packs the name lists of the crate being built (.tsv, .txt and .json files of 4 KB and more under
/// its src), for `base::packed_texts!`.
pub fn texts() {
    texts_except(&[]);
}

/// `texts`, leaving out the folders of src named in `skip` ("i18n/").
pub fn texts_except(skip: &[&str]) {
    println!("cargo:rerun-if-changed=build.rs");
    let (out_dir, src) = (out_dir(), crate_dir().join("src"));
    let mut texts: Vec<(String, Vec<u8>)> = vec![];
    for f in files_in(&src, &["tsv", "txt", "json"]) {
        let name = f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        if skip.iter().any(|s| name.starts_with(s)) {
            continue;
        }
        println!("cargo:rerun-if-changed={}", f.display());
        let text = std::fs::read(&f).expect("name list");
        if text.len() >= 4096 {
            texts.push((name, text));
        }
    }
    let mut list = String::from("const FILES: &[(&str, &[u8])] = &[\n");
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
                    write_packed(&out_dir, &format!("text{i}.lzma"), text);
                }
            });
        }
    });
}
