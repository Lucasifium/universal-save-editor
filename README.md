# Universal Save Editor

A free save editor and save manager that supports 2160+ PC games and 830+ console games, with no ads or tracking. Download it and it works offline, or use the browser version. It is written in Rust, and nothing you open is uploaded.

[![Latest release](https://img.shields.io/github/v/release/Lucasifium/universal-save-editor)](../../releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Lucasifium/universal-save-editor/total)](../../releases)
[![Licence: GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0-blue)](LICENSE)
[![Try it in the browser](https://img.shields.io/badge/try_it-in_your_browser-ffc247)](https://universalsaveeditor.com/app/)

<img src="assets/screenshot.png" width="760" alt="The editor with a save open: named values in groups, with fields you can type in and buttons to raise or lower them">

## Download

Get the latest build from the [Releases](../../releases/latest) page. Builds are there for Windows (x64 and ARM64), Linux (x64 and ARM64), macOS (Apple Silicon and Intel) and Android 8 or later (64-bit). The download works offline.

There is also an [online save editor](https://universalsaveeditor.com/app/) that runs in your browser with nothing to install. It runs on your own computer and never uploads the save. A few things need the download; see [the notes on the browser version](help/browser-version.md).

On Windows you can also install it with Scoop: `scoop install https://raw.githubusercontent.com/Lucasifium/universal-save-editor/main/packaging/scoop/universal-save-editor.json`. On Linux and the Steam Deck there is a Flatpak manifest in `packaging/flatpak/`.

On Android, open the APK on the device and allow the install. The app asks for access to all files, so that it can open saves from emulators and shared folders. Android keeps the private folders of other apps closed.

Universal Save Editor is free. If someone charged you for it, you paid for something that costs nothing. The official downloads are on this page's [Releases](../../releases/latest), on [universalsaveeditor.com](https://universalsaveeditor.com/) and through the Scoop command above. A copy from anywhere else is not from this project, so check it against the checksums below.

### Verify your download

Each release has a `SHA256SUMS.txt`. Put it next to the file and run `sha256sum -c --ignore-missing SHA256SUMS.txt` on Linux. On Windows, run `certutil -hashfile <file> SHA256` and compare the result with the matching line.

The builds are not code-signed yet, so Windows SmartScreen may warn about a new file. Choose **More info**, then **Run anyway**. On macOS, right-click the app, choose **Open**, then **Open** again. See the [code signing policy](https://universalsaveeditor.com/code-signing/).

## What it does

- Opens a save and shows its values by name, grouped the way the game does. Games without a dedicated editor open in the value editor.
- Finds your saves for you. *Find my game's saves* looks through Steam, Epic, GOG, Game Pass and the usual Documents and AppData folders. Type a name, or a short one such as bg3 or gta 5, to find a game in the list.
- Backs up the file before every save, and keeps named backups you can restore from the Save manager.
- Lists every change in words before it writes, so you can untick anything you don't want.
- Checks that the new file reads back exactly before it touches your save, and tells you if the game changed the file in the meantime.
- Compares a save with another one, which helps when you are looking for a value.
- Searches saves it doesn't know for a number of any type, and narrows the results with a second save.
- Lets you name the values you find and share those names as a small file. It holds the names, places, types and notes, and nothing from your save.
- Opens several saves in tabs, and copies values from one to another.
- Works with a game controller, and fits the screen of a Steam Deck.
- Runs from the command line for scripts and batch edits.
- Reads saves from common game engines, among them RPG Maker, Ren'Py, Unity, Unreal Engine, Godot, GameMaker, KiriKiri, Twine, TyranoScript and Naninovel.
- Lets you choose its colours, from ready-made looks to your own windows, buttons and titles.
- Comes in 13 languages: English, German, Spanish, French, Italian, Polish, Turkish, Russian, Brazilian Portuguese, Japanese, Korean and Chinese (simplified and traditional).

More detail is in the [reference](help/reference.md).

## Some of the games

- **Cairn:** add items and infusions, and edit the backpack, piton belt and chalk pouch.
- **Terraria:** a character editor and a world map editor. Paint blocks, walls and liquids on the map.
- **Stellaris:** a galaxy map you can click and zoom. Change planets, add or cut hyperlanes, and edit resources and leaders.
- **Oxygen Not Included:** paint elements, temperature and mass on the map, change duplicants' traits, skills and needs, and get the best out of every geyser.
- **RimWorld:** colonists' skills, traits and health, and every resource stack.
- **Stardew Valley:** skills, friendships, backpack, recipes, collections and Community Center bundles.
- **Onimusha: Way of the Sword:** slots, red souls, items, charms, and unlocks for sword looks and outfits.
- **Elden Ring, Dark Souls, Cyberpunk 2077, Persona, Yakuza and Final Fantasy,** along with Ren'Py visual novels and RPG Maker games.

The full list, with what each screen edits, is in **[GAMES.md](GAMES.md)**. Every game also has a page on the [website](https://universalsaveeditor.com/#games).

## Did it work for you?

If an edit worked or didn't work for you in the game, [tell me](https://github.com/Lucasifium/universal-save-editor/issues/new?template=worked-in-game.yml). No save is sent.

Editing is meant for single-player games. Don't use edited saves online or in multiplayer, and back up your saves first.

## Build it yourself

You need Rust. `cargo run --release -- path/to/save` starts the editor, and `cargo test` runs the tests. [BUILDING.md](BUILDING.md) has the rest, including the browser and Android builds. To report a problem or add a game, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

Copyright (C) 2026 Lucasifium. Universal Save Editor is free software under the [GNU General Public License v3.0 or later](LICENSE). You can use, share and change it, and any version you share must stay free and open source under the same licence. It comes with no warranty.

The name "Universal Save Editor" and the project's logo are not licensed for use on modified copies. If you publish a changed version, you must mark it as changed, keep the copyright notices and not present it as the original or as made by the original author, as section 7 of the GPL allows ([ADDITIONAL_TERMS.md](ADDITIONAL_TERMS.md)).

The editor ships no game code or assets. Game names are used only to say which saves it opens, and the project is not affiliated with any game company. Libraries and save layouts from other open-source projects are credited in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
