//! The name lists of the dedicated editors (see `base::packed_text`) and the game definitions of data/games.

use std::sync::OnceLock;

base::packed_texts!();

static GAME_DEFINITIONS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/games.lzma"));

/// The game definitions of data/games: file name and text.
pub fn game_definitions() -> impl Iterator<Item = (&'static str, &'static str)> {
    static TEXT: OnceLock<&'static str> = OnceLock::new();
    let all = *TEXT.get_or_init(|| base::packed_text::unpack(GAME_DEFINITIONS));
    all.split_terminator('\0').filter_map(|f| f.split_once('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_game_definitions_match_the_files() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join("games");
        let mut games = 0;
        for (file, text) in game_definitions() {
            assert_eq!(text, std::fs::read_to_string(dir.join(file)).unwrap(), "{file}");
            games += 1;
        }
        assert_eq!(games, std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "toml")).count());
    }
}
