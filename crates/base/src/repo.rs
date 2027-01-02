//! Where the source of the editor is, for tests that read it.

use std::path::{Path, PathBuf};

/// The top folder of the repository.
pub fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The src folder of the program and of every crate.
pub fn sources() -> Vec<PathBuf> {
    let mut out = vec![root().join("src")];
    out.extend(std::fs::read_dir(root().join("crates")).unwrap().flatten().map(|e| e.path().join("src")).filter(|p| p.is_dir()));
    out.sort();
    out
}

/// The src/fmt of every crate that has one: the readers of saves.
pub fn readers() -> Vec<PathBuf> {
    sources().into_iter().map(|p| p.join("fmt")).filter(|p| p.is_dir()).collect()
}

/// A sample save in tests/fixtures.
pub fn fixture(name: &str) -> PathBuf {
    root().join("tests/fixtures").join(name)
}
