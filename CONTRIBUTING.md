# Contributing

Thanks for helping. The most useful things are reports of saves that don't work and new games.

## A save that fails

Open an issue with the [save problem form](https://github.com/Lucasifium/universal-save-editor/issues/new?template=save-problem.yml). Say which game and platform it is, what the editor showed, and what you expected. The form fills in the version for you.

A save file helps a lot, but only attach one you are happy to share. Saves can hold names and account ids, so check before you post.

If an edit worked or didn't work in the game, the [worked in game form](https://github.com/Lucasifium/universal-save-editor/issues/new?template=worked-in-game.yml) is the place for that.

## Asking for a game

Use the [request a game form](https://github.com/Lucasifium/universal-save-editor/issues/new?template=request-a-game.yml). A sample save makes it much faster.

## Adding a game

- A game whose save is a plain tree (JSON, XML, INI and similar) can be added with one file in `data/games/`, with no Rust. The format is in `data/games/README.md`.
- A game with its own screen needs an entry in `crates/games/src/games.rs` and a screen under `src/game_ui/`. Look at a game with a similar save for a pattern.
- Add a row to `tests/screen-samples.tsv` for the screen, and use a small public save as a test fixture only if its licence allows it.
- Add the game to [GAMES.md](GAMES.md), then rebuild the website pages with `cargo test --profile tests -p site build_site -- --ignored`.
- A new format goes in the `src/fmt/` of the `crates/formats_*` crate for its first letter, and is called from `crates/reader/src/fmt/mod.rs`. Shared code for one is in `crates/base/src/fmt/`: `bytes.rs` reads and writes numbers, `sums.rs` has the common checksums, `zlib.rs` packs and unpacks zlib and gzip data, and `fields.rs` builds the tree of values.
- Read name lists of 4 KB and more with `packed_text!("fmt/data/<file>.tsv")` instead of `include_str!`: they are stored compressed and unpacked when first used.
- Every piece of text in the interface goes through `tr()` and needs a translation in each language file in `src/i18n/`. The tests check this.

## Before you open a pull request

    cargo test --profile tests

While you work, test only the crate you change, such as `cargo test -p formats_a_c` ([how the code is laid out](BUILDING.md#how-the-code-is-laid-out)).

The tests include checks on the text in every language and on the layout of each screen. Run `.github/scripts/check-tracked-files.sh` too, which catches personal paths and stray working files.

[BUILDING.md](BUILDING.md) explains how to build on each platform. Please describe in the pull request what changed and why, in plain words.
