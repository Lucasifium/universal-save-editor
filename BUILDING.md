# Building from source

You need Rust through `rustup`. It installs the version named in `rust-toolchain.toml` by itself.

The version is fixed because Rust 1.99 to 1.100.1 produce wrong code for some save formats in optimised builds.

    cargo run --release -- path/to/savefile    # run (path is optional)
    cargo build --release                      # build
    cargo test --profile tests                 # tests, optimised like the release

## How the code is laid out

The program is a workspace of crates, so that a change to one game's editor or to the website does not
build the save formats again. Each crate only uses the ones above it:

| Folder | What is in it |
| --- | --- |
| `crates/pack` | Packs the name lists and translations into the program. Used by the build scripts |
| `crates/base` | What all the others use: the tree of values, checksums and compression, translations (`tr()`), folders of the system |
| `crates/engines` | Formats that many games share, such as the saves of game engines and emulators |
| `crates/formats_a_c` to `crates/formats_u_z` | The formats of single games, by the first letter of the file's name. A few sit with a related game's under another letter |
| `crates/reader` | Finds out what a save is, opens it and writes it back |
| `crates/games` | The list of games, their genres and series, and where they keep their saves |
| `crates/site` | Builds the website in `docs/`. Nothing else uses it |
| `src` | The program: the window, the editors for single games (`src/game_ui/`) and the command line |

`cargo build` and `cargo test` cover all of them. To save time, name the one you are working on:

    cargo test -p formats_g_l                  # one crate
    cargo test -p formats_g_l kenshi           # one format
    cargo test -p universal_save_editor        # the window and the editors
    cargo test --profile tests -p site build_site -- --ignored   # the website

A test that opens a made-up save of one crate in another reaches it through that crate's `testing` feature.

## Other platforms

`build_all.ps1` (PowerShell) builds the desktop targets it finds tooling for
(`-Only windows-x64|windows-arm64|linux-x64|linux-arm64|web`). The tools involved are
the Rust targets for each platform, Visual Studio Build Tools (Windows ARM64), `cargo-zigbuild`
(Linux).

**Android**: to build the APK, run `.\build_all.ps1 -Only android`
(Windows) or `packaging/build_android.sh out.apk` (Linux), with the Android SDK/NDK and a JDK installed. The
first build makes a signing key of your own (kept in `packaging/android/`, never committed); Android only
installs updates signed with the same key, so keep it. The release workflow uses the `ANDROID_KEYSTORE_B64` and
`ANDROID_KEYSTORE_PASSWORD` secrets for the same purpose.

The browser version is built with `web/build.sh` (needs the `wasm32-unknown-unknown` target and a
matching `wasm-bindgen-cli`) into `docs/app/`. Its last step, `web/finish.py`, copies the page and
`web/fsa.js` (saving in place in Chrome and Edge) and writes `sw.js`, the service worker that keeps the
app's files for offline use, with a cache named after the version and a hash of the files.

## Adding a simple game

Games whose save is a plain tree can be described in a single file in `data/games/` (no Rust). The format is in `data/games/README.md`.

## Package-manager manifests

After a release is published, run `python3 -I packaging/manifests.py` to refresh the Scoop manifest
(`packaging/scoop/`), the Flatpak manifest (`packaging/flatpak/`) and the winget manifests (`packaging/winget/<version>/`) from that release's
`SHA256SUMS.txt`, and commit them. The winget files go into a pull request to `microsoft/winget-pkgs` under
`manifests/l/Lucasifium/UniversalSaveEditor/<version>/`.

## Checking game screens against real saves

Every game screen has a line in `tests/screen-samples.tsv`: `sample` when a public save of the game was opened on it and checked, `none` when no public save has been found. `cargo test` fails when a screen is added without a line, so a new screen has to be opened on a real save (or marked `none` with the reason).

Saves are never committed. To check yours, list them as `<screen>	<path>` lines and run `scripts/check-samples.sh list.tsv`: each save must open on its own screen, hold editable values and write back unchanged (or read back the same where the container is rebuilt, such as a zip or a compressed save). `which_screen` (`SAVE_EDITOR_SCAN=files.txt cargo test --profile tests which_screen -- --ignored --nocapture`) prints which screen each file in a list opens on.
