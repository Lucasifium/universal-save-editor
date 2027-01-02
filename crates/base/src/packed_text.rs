//! The lists of item names and the like that the readers and the dedicated editors use (the .tsv, .txt and .json files
//! under the src of each crate). The crate's build.rs packs them, and each is unpacked the first time it is asked for.

/// Goes in the `packed_text` module of a crate whose build.rs calls `pack::texts`.
#[macro_export]
macro_rules! packed_texts {
    () => {
        include!(concat!(env!("OUT_DIR"), "/packed_text.rs"));

        /// Where a file is in `FILES`.
        pub const fn index(file: &str) -> usize {
            $crate::packed_text::index(FILES, file)
        }

        pub fn get(i: usize) -> &'static str {
            static OPEN: [std::sync::OnceLock<&'static str>; FILES.len()] = [const { std::sync::OnceLock::new() }; FILES.len()];
            OPEN[i].get_or_init(|| $crate::packed_text::unpack(FILES[i].1))
        }

        /// Every packed text is the file it was made from.
        #[test]
        fn packed_texts_match_the_files() {
            let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
            for (i, (file, _)) in FILES.iter().enumerate() {
                assert_eq!(get(i), std::fs::read_to_string(src.join(file)).unwrap(), "{file}");
            }
        }
    };
}

/// The text of a file under the crate's src, packed into the program: `packed_text!("fmt/data/items.tsv")`.
#[macro_export]
#[allow(clippy::crate_in_macro_def)] // the lists of the crate that asks
macro_rules! packed_text {
    ($file:literal) => {{
        const FILE: usize = crate::packed_text::index($file);
        crate::packed_text::get(FILE)
    }};
}

/// Where a file is in `files`. Worked out while compiling, so a name that isn't there doesn't build.
pub const fn index(files: &[(&str, &[u8])], file: &str) -> usize {
    let mut i = 0;
    while i < files.len() {
        let (a, b) = (files[i].0.as_bytes(), file.as_bytes());
        let mut k = 0;
        while k < a.len() && k < b.len() && a[k] == b[k] {
            k += 1;
        }
        if k == a.len() && k == b.len() {
            return i;
        }
        i += 1;
    }
    panic!("no such file among the packed texts: build.rs packs the .tsv, .txt and .json files of 4 KB and more under the src of its crate, use include_str! for a smaller one")
}

/// The text of an .lzma file built into the program, kept for as long as it runs.
pub fn unpack(packed: &[u8]) -> &'static str {
    use std::io::Read;
    let mut text = String::new();
    let read = lzma_rust2::LzmaReader::new_mem_limit(packed, u32::MAX, None).map(|mut r| r.read_to_string(&mut text));
    if matches!(read, Ok(Ok(_))) { Box::leak(text.into_boxed_str()) } else { "" }
}
