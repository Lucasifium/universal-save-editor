//! The lists of item names and the like that the game screens use (the .tsv, .txt and .json files under
//! src, and data/games). build.rs packs them, and each is unpacked the first time it is asked for.

use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/packed_text.rs"));

/// The text of a file under src, packed into the program: `packed_text!("fmt/data/items.tsv")`.
#[macro_export]
macro_rules! packed_text {
    ($file:literal) => {{
        const FILE: usize = $crate::packed_text::index($file);
        $crate::packed_text::get(FILE)
    }};
}

/// Where a file is in `FILES`. Worked out while compiling, so a name that isn't there doesn't build.
pub const fn index(file: &str) -> usize {
    let mut i = 0;
    while i < FILES.len() {
        let (a, b) = (FILES[i].0.as_bytes(), file.as_bytes());
        let mut k = 0;
        while k < a.len() && k < b.len() && a[k] == b[k] {
            k += 1;
        }
        if k == a.len() && k == b.len() {
            return i;
        }
        i += 1;
    }
    panic!("no such file among the packed texts: build.rs packs the .tsv, .txt and .json files of 4 KB and more under src, use include_str! for a smaller one")
}

pub fn get(i: usize) -> &'static str {
    static OPEN: [OnceLock<&'static str>; FILES.len()] = [const { OnceLock::new() }; FILES.len()];
    OPEN[i].get_or_init(|| unpack(FILES[i].1))
}

/// The text of an .lzma file built into the program, kept for as long as it runs.
pub fn unpack(packed: &[u8]) -> &'static str {
    use std::io::Read;
    let mut text = String::new();
    let read = lzma_rust2::LzmaReader::new_mem_limit(packed, u32::MAX, None).map(|mut r| r.read_to_string(&mut text));
    if matches!(read, Ok(Ok(_))) { Box::leak(text.into_boxed_str()) } else { "" }
}

/// The game definitions of data/games: file name and text.
pub fn game_definitions() -> impl Iterator<Item = (&'static str, &'static str)> {
    static TEXT: OnceLock<&'static str> = OnceLock::new();
    let all = *TEXT.get_or_init(|| unpack(GAME_DEFINITIONS));
    all.split_terminator('\0').filter_map(|f| f.split_once('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every packed text is the file it was made from.
    #[test]
    fn packed_texts_match_the_files() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for (i, (file, _)) in FILES.iter().enumerate() {
            assert_eq!(get(i), std::fs::read_to_string(root.join("src").join(file)).unwrap(), "{file}");
        }
        let dir = root.join("data").join("games");
        let mut games = 0;
        for (file, text) in game_definitions() {
            assert_eq!(text, std::fs::read_to_string(dir.join(file)).unwrap(), "{file}");
            games += 1;
        }
        assert_eq!(games, std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "toml")).count());
    }
}
