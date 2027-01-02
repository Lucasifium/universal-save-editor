# Reference

Longer notes on finding saves, file formats, the command line, safety and preferences. Back to the [README](../README.md).

## Paradox ironman and binary saves

Ironman saves of Europa Universalis IV, Crusader Kings II and III, Hearts of Iron IV, Victoria 3,
Imperator: Rome and Europa Universalis V are binary, and so are the ordinary saves that Hearts of
Iron IV, Crusader Kings III, Victoria 3 and Europa Universalis V write by default. The editor opens them and changes values in place: the
number you edit is overwritten where it sits and nothing else in the file moves, so the save stays
binary and stays an ironman save. It isn't converted to a normal one.

- **Achievements.** These games check their ironman saves, and an edited one will most likely stop
  earning achievements for that campaign. The editor doesn't try to get around that.
- **Field names.** A binary save stores each field name as a number, and Paradox has asked that the
  tables of those numbers not be shared, so the editor doesn't include them. It knows only the few
  fields its *Empire* tabs show for Europa Universalis IV, Hearts of Iron IV and Crusader Kings II;
  other fields appear as their number (`0x2d82`). Country tags, names and other text are stored as
  text, so the *Values* tab stays readable: find your country by its tag and its numbers are listed
  under it.
- **Europa Universalis V** keeps nearly all its names in the save itself, so its saves read in full.
- **Your own token file.** If you have a token file for a game, put it in a `tokens` folder next to
  the program (or in the editor's settings folder) as `eu4.txt`, `hoi4.txt`, `ck2.txt`, `ck3.txt`,
  `vic3.txt`, `imperator.txt` or `eu5.txt`, and every name it lists is shown. Each line is an id and
  a name (`0x284d date`); the semicolon-separated tables some older tools use are read as well. The
  variables `EU4_IRONMAN_TOKENS`, `HOI4_IRONMAN_TOKENS` and so on can point to a file instead.
- **Text instead.** Hearts of Iron IV writes text saves when `save_as_binary=no` is set in its
  `settings.txt`, and the newer games write text saves in debug mode. Text saves open with every name.

## Find my game's saves

*Find my game's saves* (the big button on the start page, *Find saves* in the toolbar and the File menu) lists every PC game the editor knows, with where it usually keeps its saves and what the files are called, and finds them on your computer: every Steam library (old and new `libraryfolders.vdf`) and `userdata`, Documents wherever Windows has it (moved to another drive, in OneDrive, or left in the user folder), AppData, LocalLow, Saved Games, Ubisoft Connect, Game Pass, and the install folders of Epic, GOG and other launchers. On Linux, macOS and the Steam Deck it also looks inside Proton, Wine, Heroic, Lutris, Bottles, CrossOver and Whisky prefixes, the native `~/.config`, `~/.local/share` and `Application Support` folders, and the folders of emulators such as DuckStation, PCSX2, Dolphin and Citra. Every search looks at all the usual places again, so a game or profile added since the last search is found without waiting.

The start page lists **Your games**, newest first, each one click away from its newest save. Games found on this computer come first (*Only games found here* hides the rest), then a short *Popular* list of well-known games, then every game under its first letter; a genre drop-down (RPG, Soulslike, Shooter, Strategy and so on) narrows the list, and typing a name opens the letters that hold it. Until a game is picked, the right-hand side says how the window works. A badge marks a game without a dedicated editor: *Values* (every value by name) or *Hex* (hex view and value search). Found folders are remembered and checked first; the whole computer (every fixed drive; USB and network drives only if turned on in Settings) is searched on the first start, about once a week, and whenever you press *Search again*.

Each found save shows who is in it where the file says so cheaply: the characters and levels in
Elden Ring, Dark Souls (Remastered), Dark Souls II and III and Sekiro `.sl2` files, a Diablo II
character's name, class and level, a Pokémon trainer and play time, and what each slot holds in the
multi-slot saves listed under *Copy a slot* below. It is read in the background, only for the saves on
screen.

**Copy a slot** (*Tools › Copy a slot to another slot…*) duplicates a save slot inside the same file,
for example to try something out on the copy: Elden Ring characters (with the title screen's
summary), Final Fantasy VII (PC), and the emulator saves of Super Mario 64, Ocarina of Time, A Link
to the Past, Super Metroid, Chrono Trigger and Final Fantasy VI, where it does what the game's own
copy menu does (the slot, its spare copy where the game keeps one, and its checksum). The copy is
read back first, with every other slot byte for byte as it was, and the file is backed up before it
is written.

<details>
<summary>Other places saves live (Flash, Unity, Xbox app, console memory cards)</summary>

**Flash and AIR games**: `.sol` shared objects (AMF0 and AMF3) open with every value by name and
are written back with each value's own type; anything the editor doesn't show (dates, byte arrays,
class names, references) is kept as it was. *Flash and AIR games (.sol saves)* lists the Flash
Player folders by site. Read and written with Ruffle's parser. A file the parser can't write back exactly opens in the hex
view.

**OpenFL and HaxeFlixel games**: their `.sol` files are Haxe serialization text, not Flash's AMF.
They open with every value by name (objects, lists, maps, enums) and are written back with only the
edited numbers, flags and text changed; dates, bytes and shared references are kept as they were.
*OpenFL and HaxeFlixel games (Haxe saves)* lists the `%APPDATA%\<company>` folders, which covers
Friday Night Funkin' and its engines and mods. An unchanged save is written back byte for byte.

**Koei Tecmo games**: Nioh, Nioh 2 and Nioh 3, Wo Long: Fallen Dynasty, Fatal Frame II: Crimson
Butterfly Remake and Stranger of Paradise: Final Fantasy Origin decrypt on open and encrypt again
on save with the file's own keys, so an unchanged save writes back byte for byte. Wo Long and Fatal
Frame II keep JSON inside, which opens with every value by name, and both of their checksums are
made again. Ported from KatanaSaveDataResigner (MIT).

**Dead Cells**: the save's SHA-1 and zlib packing are handled, so the unpacked data can be changed
in the hex view or found with the value search and saved back with a fresh checksum.

**Console memory cards**: a PlayStation memory card image (`.mcr`, `.mcd`, `.mem`, `.vgs`,
`.gme`, or a RetroArch `.srm` from Beetle PSX) opens one save at a time, listed by product code and
title under *Tools › Open another file in this archive*, and each save is written back into its own
blocks. A PlayStation 2 card from PCSX2 (`.ps2` with error-correction codes, or `.bin` without)
lists every file in every save folder the same way; saving writes the card's codes again. DeSmuME
`.dsv` saves open without their footer, which is put back on save. The editor doesn't know each
game's own checksums inside these saves, so find values with the value search and test the edit in
the emulator.

**Single PlayStation 1 and 2 saves**: the files cheat devices and PC tools export open the same
way, one file of the save folder at a time: `.mcs` and `.psx` (PlayStation), `.psu` (uLaunchELF),
`.max` (Action Replay Max, LZARI-packed), `.cbs` (CodeBreaker, encrypted and zlib-packed),
`.xps`/`.sps` (Xploder and SharkPort) and PS3 `.psv` (PlayStation and PlayStation 2 saves for the
PS3, signed again on save). Each is packed back in its own format.

**Unity PlayerPrefs**: many Unity games keep coins, unlocks and settings in PlayerPrefs instead of
a save file. *Unity games (PlayerPrefs)* lists them: on Windows each Unity game's registry key
(`HKCU\Software\<company>\<game>`) is exported to a `.reg` file that opens like a save, with every
pref by name and its type kept (whole number, decimal, text), and saving imports it back into the
registry. Close the game first: it writes its prefs back when it quits. On Linux the `prefs` files
under `~/.config/unity3d` and on macOS the `unity.*.plist` files are listed too.

**Xbox app / PC Game Pass saves**: the Xbox app hides each game's saves in a container
(`%LOCALAPPDATA%\Packages\<game>\SystemAppData\wgs`) where every file is named by a GUID. The
editor reads the container's index and lists the files under the names the game gave them, both in
the *Xbox app / PC Game Pass saves (any game)* entry and under the game's own entry (Control,
Hades, Palworld, Persona 5 Royal, Final Fantasy XV, Yakuza 0, Clair Obscur: Expedition 33 and
others). The files inside are the same as the Steam ones, so each opens in the game's dedicated editor,
and saving writes the file back in place. To move a save to the Steam version of the same game,
open it and use *Tools › Copy to the Steam version…*: it puts a copy in a folder where the Steam
version keeps its saves, under a file name that version uses, and backs up a Steam save it replaces.
Nothing is written into the Xbox app's container. Let the Xbox app finish syncing before you open a save,
and keep the game closed while you edit: cloud sync can replace an edited file. Pick a game, then a save, to open it; if none are found it says so. *Open…* and dragging
a file onto the window work as before for anything else.

Capcom RE Engine saves need the Steam account they belong to; away from Steam's folders (on a
phone, or a copied save) enter your 17-digit Steam ID in *Tools › Decrypt with password*.
</details>

<details>
<summary>Formats with their own packing or encryption</summary>

Games whose format isn't documented open in the hex view with Value search; for packed formats
the data is unpacked first and packed again on save: Cyberpunk 2077 and The Witcher 3 (LZ4
chunks), XCOM 2 / War of the Chosen (LZO chunks, both checksums updated), Mass Effect 1
Legendary Edition (zlib, checksum updated), Civilization V (zlib, in 64 KiB chunks), Dying Light (gzip), Ubisoft `.save.z` (zlib), BioShock Infinite (Unreal Engine 3 zlib chunks, MD5 updated), BioShock Remastered (zlib blocks, each packed back into its own space), Control (CRC-32 updated), Tomb Raider (2013), Rise of the Tomb Raider and Shadow of the Tomb Raider (one zlib stream) and Cairn (the files inside each slot pack; the newest save, the one the game continues from, opens first; the pack's size fields are kept right when a save grows). Other RE Engine
games (Resident Evil 4 from 2023, with its older "Lime" encryption; Monster Hunter Rise on Steam, with its "Citrus" encryption; Resident Evil Requiem, Dragon's Dogma 2, Monster Hunter Wilds and Stories 3, Pragmata,
Dead Rising Deluxe Remaster, Kunitsu-Gami) decrypt and open with their values, and so do the
older ones with the game's own key ("Autostrong": Resident Evil 2 and 3 from 2019 and 2020, Resident Evil 7 and Village, Devil May Cry 5), whose checksum is made again on save.

**JSON saves with a key built into the game**: Megabonk (AES), Eiyuden Chronicle: Hundred Heroes
(Triple-DES), Bounty of One, Idle Slayer
and CloverPit (XOR) open already decrypted, show every value by name, and are encrypted again on save.
A key is only used when it gives back JSON.

**The Long Dark**: the slot file is LZF-packed JSON that holds more LZF/base64 entries (`boot`,
`global`) and JSON inside strings. All of it opens as one tree, and every level is packed again on
save. Built from the published layout.

**Compressed containers opened for Value search**: Remnant 2 (`profile.sav`, `save_N.sav`; the unpacked data is
searched and its CRC-32 is made again on save), Astroneer (`.savegame`, written back as zlib with the
4 KiB window header the game wants), Kingdom Come: Deliverance (`.whs`,
32 KiB zlib pieces; the MD5 in the trailer is made again on save) and
Civilization VII (`.Civ7Save`, chunked zlib between a header and a footer; each player's gold and influence
are on the Tree where the save keeps them in the known place). Craftopia's `.ocs` is gzip over JSON and opens
by name. Avatar: Frontiers of Pandora and Okami HD are listed with their save
folders and open in the Hex view for Value search.

**S.T.A.L.K.E.R. (Shadow of Chernobyl, Clear Sky, Call of Pripyat)**: the `.sav`/`.scop` LZO container is unpacked
and packed again; the player's money, rank and reputation are in the dedicated editor, with name, health and the
carried items; the rounds in each ammo box can be changed and boxes added or taken out, other items
are shown read only.

**FANTASIAN Neo Dimension**: `root.json` holds every save slot, each encrypted on its own. One slot
opens at a time (Tools › Open another file in this archive lists the rest), decrypted and shown as one
object whose values (`GameSystemInfo` and the rest) open as JSON by name. Only that slot is encrypted
again on save; the rest of the file stays byte for byte. Built from the published format.

**Encrypted console saves**: about 80 PlayStation 3, PlayStation 4, PSP and Vita games (189 title
IDs) whose saves are encrypted, compressed or checksummed (Grand Theft Auto V, Red Dead Redemption 2,
Shin Megami Tensei V, Dynasty Warriors 8, Metal Gear Solid, Resident Evil, Silent Hill and Like a
Dragon: Ishin! among them) open already
unpacked when the save's folder name carries the title ID, as a save exported from a console or an
emulator does (`BLUS31156-SAVE`, `CUSA12345`). The game's own patch file does the work: its decrypt
and decompress codes run when the save opens, and its checksum, compress and encrypt codes run again
on save. A save is only opened this way when packing it again gives back exactly what it read, and
checksums stored inside the data show as zeros and are filled in on save.

**Dreamcast saves**: VMU save files (`.vms`, with or without their `.vmi`) open with the header's
CRC kept right: it shows as zeros and is worked out again on save. Nexus memory card `.dci` files
open the same way, with their swapped byte order undone and put back. Saves whose header CRC is
unused open as plain data.

**Sega Saturn saves**: single saves from PC and flash-cart tools open without their header: `.bup`
(Pseudo Saturn Kai), `.sro` (SAROO, CRC-32 worked out again on save), `.xml` (SS Backup RAM Parser),
`.b64` (Save Game Manager) and `.cms` (PC Comms Link). Whole backup memory images open one save at a
time (Tools › Open another file in this archive lists the rest): the console's backup RAM as
emulators store it (Mednafen and Beetle `.bkr`, Yabause and Kronos `bkram.bin`) and SAROO's
`SS_SAVE.BIN` and `SS_MEMS.BIN`. A save in an image keeps its size and its bytes go back where they
came from.
</details>

<details>
<summary>Tools for saves the editor doesn't know</summary>

**Find checksum** (*Tools*, or `checksum` on the command line): for a save the editor doesn't know,
it tries CRC-32, CRC-32C, Adler-32, Fletcher-32, FNV-1a, CRC-16, additive sums, MD5, SHA-1 and
SHA-256 stored at the start or end of the file, over the bytes after it, before it, or the whole
file. Earlier copies of the file (from *Backups › Quick restore*) weed out chance matches.
Pick one and it is written again every time you save that file; it shows as zeros while editing.
CRC-32, MD5 and SHA checksums at the start or end of a file are found when it opens.

**Your own templates** (*Tools › Templates folder*, desktop only): for a game the editor doesn't
know, write a small JSON file that says how to recognise its saves (size, magic bytes, extension)
and where each value is (offset, type, limits, drop-down names, copies kept in step, optional
checksum). A save that matches opens as a list of those values, changed in place. The folder has a
guide with an example; templates are easy to share with other players. You don't have to write one
by hand: name values in the hex view and press *Use for every save…*.

**Change Steam account in this save** (*Tools*, or `steamid` on the command line): finds the 64-bit
Steam IDs stored in the save's data (as bytes, numbers or text) and changes every copy to another
account, picked from the accounts on this computer or typed in, so a save copied from another
account or a co-op host loads. The save's packing and checksums are redone on save as for any edit.

**Cheat patches** (*Tools*, or `patch` on the command line): ready-made cheats for console saves
from the [Apollo Save Tool](https://github.com/bucanero/apollo-ps3)'s patch collection, about 2,400
games across PlayStation 1 to 4, PSP, Vita and Dreamcast, built in. The game is found from the
title ID in the save's file or folder name (`BLUS30490`, `BESCES-50003`, `CUSA01615`), or by
searching its name, and a `.savepatch` file can be opened too. Tick the codes (pick a value where a
code offers several) and apply: Save Wizard and BSD script codes run as Apollo runs them, including
their searches, checksum and hash fixes, ciphers and zlib streams. Codes written as Python scripts
aren't supported. A patch meant for another region or version of the game can damage a save, so
keep the backup.
</details>

Big files open on a worker thread, and unpacking and decryption use every core. A save too big for the memory free on the computer opens in the hex view instead, where value search still works.

## File formats it opens

Wrappers are peeled off automatically and re-applied in the same order when you save. Wherever
possible only the values you edit are rewritten, and everything else stays byte-for-byte identical.
The games with a dedicated editor are listed in [GAMES.md](../GAMES.md).

**Game engines**

| Format | Typical files |
|---|---|
| Ren'Py saves + persistent | `1-1-LT1.save`, `persistent` |
| RPG Maker MV / MZ | `.rpgsave`, `.rmmzsave` |
| RPG Maker XP / VX / VX Ace | `.rxdata`, `.rvdata`, `.rvdata2` (Ruby Marshal) |
| RPG Maker 2000 / 2003 | `.lsd` |
| Unreal Engine 4/5 | `.sav` (GVAS) |
| Unity — .NET BinaryFormatter | `.dat`, `.sav`, … |
| Unity — Easy Save 3 | `.es3` (JSON, optionally AES + gzip) |
| Godot | `store_var` binary saves of Godot 3 and 4; `ConfigFile` and `.tres` text; binary `.res`; `open_compressed` and `open_encrypted_with_pass` files |
| GameMaker | text of `ds_map_write`, `ds_list_write` and `ds_grid_write`, as a whole file, as lines or as values of an INI file |
| KiriKiri / KAG | `.ksd`, `.kdt` (`saveStruct` text: plain, scrambled, packed or after a load-screen picture) |
| Adventure Creator (Unity) | save files in JSON, XML or binary form; global and scene variables one by one |
| Unity (Odin Serializer) | binary data of any game; dictionaries by key |
| WOLF RPG Editor | `SaveData<nn>.sav` (scrambled or plain, with its byte-sum check; the game's own database and its plain variables, up to version 3.279) |
| Kagero: Deception II (PlayStation) | *Traps* (PlayStation memory card, `.mcs`, `.psx` or `.psv` save, USA and Europe): the Ark you hold and the total earned, clear count, slain enemies, endings seen, every trap unlocked and how often each was used, and the options; the check bytes are written again |
| LÖVE / Lua games | `return { ... }` table saves (plain or deflated) |
| TyranoScript / TyranoBuilder | *Story* (`.sav`, URL-escaped JSON): the variables of every save slot, and those all slots share |
| Twine / SugarCube | *Story* (exported saves, LZString): the variables of the moment you saved at |
| Naninovel (Unity) | *Story* (`GameSave001.nson` or `.json`, `GlobalSave`): variables, unlocked items and the state of the game's own services |
| BALL x PIT | `meta1.yankai` (Odin Serializer binary; numbers patched in place) |
| Barotrauma | `.save` (gzip file bundle) |
| Big Ambitions | `.hsg` (gzip around Odin Serializer binary; numbers patched in place) |
| Spiritfarer | `SF_SAVE_GAME<n>.sav` (Odin Serializer binary; numbers and text patched in place) |
| TUNIC | `.tunic` (plain text lines, a name and a value each) |
| 7 Days to Die | `Player/<id>.ttp` (the progression block, found by structure and patched in place) |
| Monster Hunter: World | `SAVEDATA1000` last written before the Iceborne update (Blowfish with SHA-1 signature; every save written since, with or without the expansion, is not supported yet) |
| Nine Sols | `flags.sav` (raw deflate over MessagePack with a JSON slot summary) |
| Gears Tactics | `geargamesavegame_slot_<n>` (old-layout Unreal GVAS) |
| Euro Truck Simulator 2, American Truck Simulator | `game.sii`, `info.sii`, `profile.sii` (`SiiNunit` text or the binary form, plain or in the encrypted `ScsC` wrapper; edits written in place) |
| Marvel's Spider-Man Remastered, Miles Morales | `slot<n>-s.save`, `-userprefs.save` (DAT1 sections with named fields; numbers patched in place, text read-only; items by id) |
| Split Fiction | `SaveData.Split` (tab-indented text flags and counters) |
| Marvel's Midnight Suns | `.sav` (`ADOC` header, zlib chunks inside zlib chunks, a game-state history of Unreal properties, FNV-1a checksums) |
| Axiom Verge | `Save<n>.sav` (AES-128-CBC XML, fixed key) |
| Geometry Dash | `CCGameManager.dat` (XOR 11, base64, gzip, short-tag plist) |
| CrossCode | `cc.save` (JSON with AES-256-CBC slots, OpenSSL passphrase key) |
| Rain World | `sav` (DataContract XML, MD5 with a salt; the 2018 plain-text `sav.txt` is not read) |
| Madden NFL 25 and 26 | `CAREER-<name>` franchise files (`FBCHUNKS` header, zlib, `FrTk` tables with bit-packed records) |
| Don't Starve Together | world session files (plain Lua `savedata` statements); player files (a 3-byte head holding the Lua text's length in 15 bits, `return { ... }`, then a binary tail kept as it is) |
| Xenonauts | `.sav` (`onex` binary stream; funds and soldier stats patched in place) |
| Atelier Ryza and Ryza 2 | `GameData<n>\data.dat`, `AutoSave\data.dat` (shuffled, keyed and compressed tagged tree; Cole patched in place) |
| Dragon Ball Xenoverse 2 | `DBXV2.sav` (AES-256-CTR with a second key inside, MD5 and header sums; zeni, TP medals and custom characters patched in place) |
| Disgaea PC | `SAVE<n>.DAT` (XOR with a per-file key, `YKCMP_V1` byte compression; characters patched, then packed again) |
| Hyperdimension Neptunia Re;Birth1 | `dataNNNN.sav` (plain data; credits and party stats patched, the MD5 in `dataNNNN.savslot` redone) |
| Trials of Mana | `SDAT<nn>.sav` (Unreal GVAS; Lucre, level and total experience patched; the bag has a fixed place for every item, and an added one gets its type and its ring menu number) |
| Triangle Strategy | `TRIANGLE_STRATEGY-SaveData_N.sav` (Unreal GVAS around one block, scrambled with a byte table made from its own SHA-1; read in order up to the edited values, and the SHA-1 is made again) |
| Kingdom Hearts: Chain of Memories | `.sav` (GBA, four slots with a word-sum check; the checks are made again for each edited slot) |
| Fire Emblem: The Blazing Blade | `.sav` (GBA, three slots with a 32-bit sum-and-xor check; the check is made again for each edited slot) |
| Kingdom Come: Deliverance II | `.whs` (description XML, 32 KiB zlib pieces, an MD5 trailer; a tree of `[u16 id][u32 length]` records holding each soul and its inventory; the player's groschen and the counts of his item stacks patched in place; item names from the community item-id list) |
| Advance Wars | `.sav` (GBA flash, 0x1000-byte sectors; the sector with the highest save count is edited and its check made again) |
| Castlevania: Aria of Sorrow | `.sav` (GBA, three slots; plain values, no checksum known; the Castlevania Collection's packed saves are not read) |
| Paper Mario: The Thousand-Year Door | `.gci` (GameCube, four slots with a byte-sum check and its complement; both are made again for each edited slot) |
| Super Mario RPG: Legend of the Seven Stars | `.srm` / `.sav` (SNES, four slots with a byte-sum check; the sum is made again for each edited slot) |
| Grand Theft Auto IV | `SGTA400` … `SGTA414` (32 `BLOCK` sections and a byte sum; money, health, armor, ammo and statistics patched in place, the sum moved by the change) |
| Dragon Quest Builders 2 | `CMNDAT.BIN` (`aerC` header, zlib; numbers patched in place, new items go to free bag slots, the file keeps its size) |
| Trails through Daybreak I and II, Trails beyond the Horizon, Trails in the Sky 1st and 2nd Chapter | `user.dat` (one zstd frame with its length in the header, or plain) or `savedata` of the 2nd Chapter (that frame with the picture and text of the slot); numbers patched in place, the CRC-32 at 0x08 rewritten |
| Suikoden I & II HD Remaster | `DataN` in `gsd1` and `gsd2` (AES-256-CBC JSON; the salt is kept, and only the numbers that changed are written into the text) |
| Trails into Reverie | `saveNNN.dat` (plain or one zstd frame; five bags of 16-byte records, the first is the one in use; the CRC-32 at 0x0C rewritten). Files of the Clouded Leopard release add a signature and aren't opened |
| Tokyo Xanadu eX+ | `saveNNN.dat` (1,408,880 bytes, no checksum; two copies of the game, of which the first is edited; bags of 16-byte records as in Trails into Reverie, the first is the one in use) |
| Trails of Cold Steel (PC) | `saveNNN.dat` (460,992 bytes, no checksum; a bag of 36-byte records ended by item number 9999) |
| Trails in the Sky, SC and the 3rd (original releases) | `SVDATnnn.SAV` (212,160, 177,184 and 184,176 bytes, no checksum; a bag of item and count pairs ended by zeros; in SC and the 3rd the experience follows a changed level) |
| Trails of Cold Steel II, III and IV (PC) | `saveNNN.dat`, `autosaveNN.dat` (493,976, 1,311,424 and 1,463,976 bytes; three bags of 32-byte records, the first is the one in use; the experience follows a changed level; the CRC-32 at 0x0C of IV rewritten) |
| Trails from Zero, Zero no Kiseki KAI | the containers of Trails to Azure; in the KAI release the party is 4 bytes earlier and the rest 0x1008 later |
| Trails to Azure, Ao no Kiseki KAI | `savedata.dat` (one zstd frame, or plain) and `NNN_save.bin` (AES-128-CBC); the bag is one list of item numbers and counts, rewritten when an item is added or removed; both checksums at the end rewritten |
| Stranger of Paradise: Final Fantasy Origin | `SAVEDATA.BIN` (AES-128-CBC over the whole file; fixed offsets, numbers patched in place) |
| Secret of Mana (2018) | `slot_NN.sav`, `slot_auto.sav` (`MRDA`, named records without a checksum; numbers patched in place) |
| Final Fantasy III (3D Remake) | `SAVE.BIN` (three slots 0x3B40 bytes apart and the quicksave at 0xB1C0; gil, character records and bag entries patched in place, new items put in the first free bag entry, each slot's word sum made again) |
| Final Fantasy IV: The After Years | `SAVE.BIN` (33 slots of 0x42F0 bytes; gil, character records and bag entries patched in place, new items put behind the last bag entry, each slot's word sum made again) |
| The Last Remnant | plain `savegame00`… (1,719,936 bytes, `SAVE`; gold, Battle Rank, play time, kills and the 12-byte item records at 0x209EC patched in place, the SHA-1 at 0x0C rewritten) |
| Mount & Blade: Warband | `sg00.sav` … `sg08.sav` (`WRDR` record stream, read to its end; numbers patched in place) |
| Palworld (older) | `.sav` with `PlZ` header |

**Data formats**: JSON, XML (span-patched, keeps formatting), INI/CFG, TOML (keeps comments),
YAML (`.yml`/`.yaml`), Apple plist (binary and XML), MessagePack (also in a file filled up with zeros), CBOR, BSON, SQLite (real `UPDATE`s;
IDs and keys read-only, 0/1 check-constrained columns shown as switches), Python pickle.

**Wrappers**: gzip, zlib, raw deflate, zstd, LZ4, Snappy (framed), xz, bzip2, zip (pick any entry), Base64 (plain or
line-wrapped), UTF-8 BOM, UTF-16, older code pages (Shift JIS, GBK, Big5, EUC-KR, Windows-1251 and 1252), XOR, Godot compression (FastLZ, zlib, zstd, gzip), Easy Save 3 AES, Godot AES, Terraria AES, Hollow Knight AES,
FromSoftware BND4 (MD5 + AES), Minecraft region chunks, mGBA PNG save states, Final Fantasy XVI slot pictures (XOR and zlib with the game's own dictionary, read from your installed copy of the game), Supergiant (Adler-32 + LZ4), Stellar Blade's EVAS envelope (CRC-32 written again), Ace Combat 8's packed save data (checksum written again), Prey (2017) (RC4 and zlib chunks, MD5 written again).

**Unknown wrappers** are worked out from the file itself when nothing above fits: compressed data after a
game's own header (the sizes in the header are updated when the data grows), JSON or XML hidden behind a
short repeating XOR key, Base64 text after a prefix, and CRC-32, MD5 or SHA checksums at the start or end
of the file. If the header holds a value the editor can't recalculate, the save opens for reading only.

**Text saves**: JSON, XML, INI, JSON lines, JSON with loose syntax (comments, trailing commas, unquoted
names), Valve KeyValues, and settings files with one value per line.

**Emulator save states** (mGBA `.ss0`–`.ss9`) open as emulator memory in the hex view with value search; GB and GBA `.sav`/`.srm` files of games without a dedicated editor open the same way.

**Anything else** opens in the hex editor with value search and named offsets.

Encrypted saves: *Tools › Decrypt with password* (Easy Save 3, Godot). Archives with several files:
*Tools › Open another file in this archive*.

## Finding values

*Tools › Compare with another save* lists every value that differs between the open save and
another one (e.g. before and after you earned gold), with how much each number changed, a filter box,
**Copy as text**, and a one-click **Use theirs**. It can show only the numbers that are higher or
lower in the other save. Saves in the hex view are compared too, with the bytes that differ shown as numbers.

In the *Values* tab, the search box also takes numbers: `=250` lists every value that is 250, `>100`,
`<5` and `10..20` list a range, and `gold >100` looks only at values with *gold* in the name.

## Languages

Menus, buttons and messages are in English, German, Spanish, French, Italian, Polish, Turkish,
Russian, Brazilian Portuguese, Japanese, Korean, Simplified Chinese and Traditional Chinese. The app
follows the system language; *Edit › Preferences › Language* changes it. Value
names stay as the game has them. Japanese, Korean and Chinese need a system font with those
characters (Windows, macOS and most Linux desktops have one), so the browser version offers the
other languages only.

## Several saves at once

Opening another save while one is open puts it in a new tab (Ctrl+T also opens one; Ctrl+W closes
the tab, Ctrl+Tab moves between tabs). Each tab keeps its own changes, undo history and view. In
the Values view, right-click a value's name and choose *Copy for another save*, or right-click a group heading
and choose *Copy all of … for another save*; then, in another tab, *Paste into this save* writes those values to the
same places (for moving a character or an inventory between slots of the same game), or
right-click any value › *Paste here* for a single value. A paste is one Undo step.

## Editing

- **Values** (default view): every editable value in one aligned list, grouped into collapsible
  sections, with search (Ctrl+F) across names *and* current values.
  - Numbers use a checked text box: invalid input turns red and is never written. Whole numbers
    stay whole, and numbers are read the way the interface language writes them: `2,500` and
    `2.5` in English, `2.500` and `2,5` in German, `2 500` and `2,5` in French. Anything that
    could mean two things (a group that isn't three digits, separators in the wrong order) is
    refused rather than guessed. Use −/+ for quick tweaks.
  - Quick maths: type `+500`, `*2`, `/2`, `250k`, `1.5m`, `max` or `min` and press Enter; the
    result is kept inside what the field accepts. A leading `-` is always a plain negative number.
  - On/off values use a switch.
  - **Rarely needed** (the switch above the list; *Show rarely needed values* in the View menu and
    Preferences) shows engine internals (Ren'Py internals; RPG Maker system/map/player…) and
    read-only values.
  - Where a field has a real limit (a level up to 99), it shows faintly after the box (`/ 99`;
    click it to set the value to it) and on hover; the bare range of the number's storage type is
    not shown. Right-click any value to copy its value, name or path, set it to the minimum or
    maximum, revert it or show it in the Tree.
  - Risky values (very large amounts, levels, story progress, account ids, online-banned stats) show
    a short note on hover, repeated in the save confirmation.
  - Read-only values say why, where the format knows.
- **Tree**: the full nested structure, with a filter box (Ctrl+F) that keeps the matching branches.
  **Raw JSON**: edit JSON text directly.
- **Dedicated editors**: each section of a dedicated editor (Character, Inventory, Materials…) is its own tab above
  the editor, marked with a dot when it holds a change; the *Advanced* tab at the end has the
  Values, Tree and Raw views (Ctrl+PageDown / Ctrl+PageUp step through the tabs). Tabs that don't
  fit on one line are in the *More tabs* menu before it. Save-wide actions (Max crafting materials, Max upgrade materials, fill, unlock)
  sit in one *Quick actions* strip at the top; Ctrl+F finds and highlights a label on the screen.
  Things a save keeps as a list of ids (Blasphemous's rosary beads, for one) show as an A to Z list
  of ticks by name: tick to add one, untick to take it out; story and quest items and anything worn
  are shown without a tick to change.
  The header card at the top names the character or game and, beside the title, when the file was
  last saved and the play time where the save holds it; games of one series (Final Fantasy, Yakuza,
  the FromSoftware games and so on) share one colour.
- Changed values are highlighted in orange; hover one to see its original value and click the arrow beside it to reset just that field.
- **Search everything** (Ctrl+K, Cmd+K on a Mac, or *Edit › Search everything*): one box finds a
  menu command, a game (it opens *Find my game's saves* on that game), a recent file or a value on
  the open save, by any words of its name in any order. Up and Down pick a row, Enter runs it or
  shows the value in the Values list, Esc closes; a command the menu greys out is greyed out there too.
- **Undo / Redo** (Ctrl+Z / Ctrl+Y), and a **Changes** panel listing old › new for each edit; the
  save dialog lists the changes the same way, and *Edit › Copy changes as text* writes them as
  `old -> new`.
- A save that opens without a dedicated editor (an Unreal or JSON save) still names its game on the
  toolbar and in the status bar when its folder and file name match a game in the list.

## Command line

The same program runs commands without opening the window, for scripts and batch edits:

    UniversalSaveEditor info   <save> [--json]          what the file is and which screen opens it
    UniversalSaveEditor list   <save> [--json]          every value, by pointer
    UniversalSaveEditor get    <save> /money /party/0/hp
    UniversalSaveEditor set    <save> /money=99999 /name=Ann [-o <out>] [--no-backup]
    UniversalSaveEditor decode <save> [-o <out>]        the unpacked data (JSON, text or bytes)
    UniversalSaveEditor encode <save> <data> [-o <out>] pack edited data the way <save> is packed
    UniversalSaveEditor checksum <save> [<n>|off]       find a checksum in an unknown save, keep one fixed
    UniversalSaveEditor steamid <save> [<old> <new>]    list the Steam IDs in a save, or move it to another account
    UniversalSaveEditor patch  <save> [<game> [<n>...]] console cheat patches: the game's patch files, its codes, or apply codes by number
    UniversalSaveEditor games  [--json]                 the games the editor knows
    UniversalSaveEditor backup  <save> [--name <n>]     keep a copy of the save as it is now (a name keeps it for good)
    UniversalSaveEditor backups <save> [--json]         the kept copies, newest first, numbered
    UniversalSaveEditor restore <save> <n>              put copy <n> back (the save as it is now is backed up first)
    UniversalSaveEditor presets [--json]                the presets you can apply: your own and the ready-made ones
    UniversalSaveEditor apply   <save> <preset> [--dry-run] [-o <out>]   make a preset's changes; <preset> is a name or a .json file
    UniversalSaveEditor export-names <save> <file> [--game <name>]       write the names given to places in a save to a file
    UniversalSaveEditor import-names <save> <file> [--dry-run]           add the names from such a file

`--password <p>` opens encrypted saves, like *Tools › Decrypt with password*; `--entry <name>`
picks one save inside an archive or memory card (`info` lists them). Writing is as careful
as the window: the new file must read back exactly before anything is written, the old file is
backed up first (*Backups › Save manager…* lists the copies) and the write is atomic.
`decode` then `encode` lets any other tool edit the unpacked data while the editor handles the
compression, encryption and checksums.

## Friendly names

- Keys are shown as readable labels (`store.max_hp` → **Max HP**). Turn on **Raw keys** to see
  the original key beside them.
- **RPG Maker**: the game's data files (`data/`, `Data/` or `RPG_RT.ldb`) are found automatically
  and used to name variables, switches, items, weapons, armors, skills and actors. If it isn't found, click the yellow chip or use
  *Tools › Locate game data folder*.
- **Value search** (hex view) works on any file. Search for an exact value or a range, or start with
  *Unknown starting value* when you can't see the number (a health bar, a hidden counter). Then
  change it in-game, save, and *Refine*: keep what is now a given value, what changed, stayed the
  same, increased, decreased, or went up or down by a given amount. *Aligned* tests only offsets
  that are a multiple of the value size, which is how most games store numbers. *Any number* looks for
  whole numbers and decimals of every size at once. *Refine with another save…* narrows the results
  with a second file, such as an older save or another slot, so you don't have to play in between.
- **Find a value, step by step**: the hex view opens with a short guide (search for a number you
  see in the game, change it in the game and refine, name it, change it) that follows where you
  are. *Refine by itself each time the game saves* watches the file and refines as soon as the
  game writes it again, so you can keep playing (desktop).
- **Binary saves**: use *Value search* to find a value, click the result, then give it a name under
  *Named values*. Names are stored in `<save>.labels.json` and come back next time. Another save of
  the same game gets them as well if it has the same size; if not, the editor asks first. *Use for every
  save…* turns your names into a template, so every save of that game opens with those values
  listed by name.
- **Sharing names**: *Export names…* writes a small text file with the game's name, the editor's
  version and, for each named value, its name, position, type and note. Nothing from your save goes
  into it, and you choose who gets the file. *Import names…* reads such a file (or a template), shows
  what it would add and leaves out anything that doesn't fit the open save. The save itself is not
  changed. From the command line it is `export-names` and `import-names`.
- **Bulk edit** (Values tab): tick values, or search and *Tick all shown*, then set them all to one
  value, add to them or multiply them. Set only changes values of the kind typed (a number sets
  numbers, never a name). One *Undo* puts them all back.
- **Pinned values and Common edits** (Values tab): the pin beside any value keeps it in a
  *Pinned* group at the top of the list for every save of that game. Saves without a dedicated editor
  also get a *Common edits* group above the sections, listing the values whose names look like
  money, levels, experience, health, points or item counts.
- **Open as** (*File › Open as*, or click the format chip): when the editor guessed wrong, open the
  file again *without the dedicated editor* (the same data as a list of values), as the *unpacked data*
  in the hex view (packed again the same way on save), as *text*, or as *the file's own bytes*.
- **Presets** (*Tools › Presets*, or *Save as preset…* in the Changes panel): keep a set of changes
  and make them again on another save or slot of the game; preset files can be shared (*Open a preset
  file…* shows what one holds before it is applied). A few ready-made presets come with the program,
  for example *Max gold* and *Carried items to 99* for RPG Maker MV / MZ saves; they only raise numbers
  the save already has, never lower them or add anything.
- **Portable mode**: put an empty file called `portable` next to the program and it keeps its
  settings, templates and presets in a `data` folder beside it instead of the user profile, so it
  can live on a USB stick or a games drive. *Help › About* shows when it is on.
- **Open with** (Windows, off by default; *Edit › Preferences*): lists the program in Explorer's
  *Open with* menu for a few save file types that belong to one game family (`.sl2`, `.rpgsave`,
  `.rmmzsave`, `.rxdata`, `.lsv`, `.ess`, `.fos`, `.d2s`, `.es3`, `.sii`), for your account only. It
  never becomes the default program, and turning it off removes the entries again.
- **Copy changes as text** (*Edit*, or the Changes panel): the list of changes, ready to paste
  when asking for help or sharing a recipe.
- **Save shows the count**: the Save button says how many changes it will write (*Save (3)*), with
  the Changes button next to it. The note about the opened file takes one line (*More* shows all of
  it); once dismissed it stays hidden until *View › Show the note about this file*.
- **One-line toolbar**: in a smaller window *Save manager* and *Close save* move into the **⋯** menu,
  then *Undo* and *Redo* show only their icons. A long file name is cut in the middle; point at it
  for the whole path.
- **Phone-size windows** (the Android app, a narrow browser window): the menus fold into one ☰
  button so the toolbar is a single line, dedicated editor tabs wrap onto extra lines with a mouse and
  slide sideways on a touch screen (a tab is marked when it holds a change), and header tiles sit two to a row with
  their − and + buttons.
- **Touch screens** (always in the Android app, elsewhere after the first tap until the mouse moves
  again): buttons, boxes and switches are big enough for a finger. A number with a known highest value has
  a **Max** button beside it (in a tight table, in the bottom corner while you type), and on a phone that place holds the button that takes your change back once
  you have changed the value. Tap the name of a value to see its limit and other notes, hold a button to
  see what it does, and hold a value for the menu a right click opens. On a phone the tabs of a dedicated
  editor are one line that slides sideways, with the find box behind the magnifying glass.

## Safety

- **Verified saves**: the new file is decoded again *before* anything is written (copying a save slot is checked the same way). If it doesn't
  read back exactly as shown on screen, the save is aborted and your file is left untouched.
- **Changed on disk**: if the save was written by something else after it was opened (the game
  autosaved, a cloud sync ran), saving stops and asks: reload the newer file, save anyway (the newer
  file is backed up first) or cancel. Coming back to the window after the file changed shows a
  notice with *Reload*.
- **Errors stand out**: a failed save or restore shows as a red banner under the toolbar that stays
  until dismissed, not just a line in the status bar.
- **Atomic writes**: the save goes to a temp file and is then swapped in, so a crash can't leave a
  half-written save.
- **Save manager**: the *Backups* menu (next to File, Edit, View and Tools) is built into the editor: *Back up now…*, *Back up and start a new game…*, *Save manager…* and *Quick restore*. Every save first makes an automatic backup of the file as it was (last 30 kept; change the number in *Edit › Preferences*). Those backups sit next to the save in a folder of their own (`Save Editor Backups/<file name>/`) with a `.sebak` extension, so a game never loads or overwrites them as saves. The save manager window lists them with *Restore this backup* (the current file is backed up first, so a restore can be undone), *Compare* (byte by byte or value by value) and *Delete backup*. *Back up this save* makes a named backup that is kept until you delete it (before a boss, say). *Back up and start a new game* makes a named backup and then removes the current save file, so a one-save game starts a new run (the file is closed in the editor so the old data can't be saved back); restore the backup later to go back. The window stays open after that, and *Recent files* offers *Restore a backup…* for a save that is gone, so a backup can be put back even before the game has made a new save. Every backup and every restore is written to a temporary file, flushed to disk, read back and compared before it replaces anything, and nothing is overwritten if the current file can't be read and backed up first (a game holding it locked, say). If the save's folder can't be written to, backups go to the app's own folder instead. Backups can instead go to a folder you choose (a synced folder, another drive); copies from older versions in the app's folder, and in folders chosen before, are still listed. Saves from the Xbox app (PC Game Pass) are backed up in the app's own folder rather than inside the container folder the Xbox app syncs. *Whole save folder* in the save manager backs up every file in the save's folder as one backup (kept in the app's own backups folder, never in the game's folder) for games that keep a save as several files; restoring puts the folder back exactly as it was, after backing up the folder as it is. *Check backups* reads every backup and marks any that are damaged. *Export backups…* and *Import backups…* move all backups of a save as one zip (importing only adds, never replaces). *Backups › Backup space…* shows how much room backups take across saves, deletes automatic backups older than a chosen age, and can keep all backups under a size limit (*Edit › Preferences* too); named backups and the newest automatic backup of each save are always kept. The very first original is also kept as `<name>.bak`
- **Story decisions are experimental**: changing story flags, choices, reputations or quest records can break quests, soft-lock the game or leave a save that can no longer be finished. There is no guarantee the game can still be completed, so use these panels only if you know what you're doing. Each story panel stays locked until you either make a named backup (*Back up this save first…* opens the save manager's backup) or say you accept the risk, and the file is backed up automatically before every save so you can go back.
- **Export and import**: *File › Export decoded data* writes the unpacked data (JSON, text or bytes) for any other tool; *File › Import edited data* brings the edited file back, and saving packs, encrypts and checksums it the way the save was
- **Game running**: if the game that owns the save is running, the app says so when opening and warns before saving (games write their save back when they autosave or quit)
- **Cloud sync**: a save in a folder that Steam Cloud, OneDrive, Dropbox, Google Drive, iCloud Drive or Ubisoft Connect syncs shows a small *Cloud sync* label, and the save list and the message after saving say to choose the local copy if the service asks which to keep
- **Review before saving**: Save lists every change in words first, each with a tick box: untick a change to leave it out of this save (it is put back first, and *Undo* brings it back; values one button changed together stay together). Long lists are grouped by section, and risky values carry their note (the list can be turned off in that dialog)
  (*File › Restore original from backup*).
- You're asked before closing or opening another file with unsaved changes.
- Values are range-checked for their real type (a 16-bit number can't be set to 70000, etc.).
- Lists of known values (Pokémon, moves, items, Terraria items and prefixes…) are drop-downs with
  a filter box, so you can't pick something the game doesn't have.
- Values that depend on each other are kept consistent (a Pokémon's level, experience and stats;
  Elden Ring's level and attributes), and undo restores all of them together.
- Game checksums (Pokémon sections and Pokémon data, FromSoftware MD5s, Hades Adler-32) are
  recalculated on save.
- Ren'Py 8.1+ saves are re-signed with your own Ren'Py key so the game loads them normally.

## Preferences

*Edit › Preferences* has the theme (dark, light, high contrast, or the same as the system), the colours, zoom, *Review changes before saving*, how many
automatic backups to keep per save and where backups go. *Help* has the keyboard shortcuts, the
buttons of a game controller, the
supported games, the website, *Report a problem* and *Request a game* (open a form on GitHub with the
version and system filled in; your save is never sent), *Something wrong with this editor?* while a
game's dedicated editor is open (the same form with the game's name and the version, also in the
status bar), licences and *About* with the version.

**Colours:** the start page shows eight ready-made looks, and *Make your own…* (also *View ›
Colours…*) opens the Colours window. Pick a corner of the small window in it and move the red, green
and blue sliders: every window and card blends between its four corners. The highlight (main buttons,
headings, the selected tab) has a colour too, and titles are either in each game's own colour or in
one colour for every game. Windows stay dark enough for light text, or light enough for dark text in
the light theme, so a colour may be drawn a little darker or lighter than you set it. High contrast
keeps its own colours. *Back to the default* returns to navy and gold.

Until you answer it, the start page asks whether to check for new versions when the program starts.
Nothing is checked unless you say yes, and *Edit › Preferences* changes the answer later.

On the first start the start page also points out three things
with a numbered mark: *Find my game's saves*, the backup taken before every save, and *Backups ›
Save manager*. *Got it* hides the pointers for good; they never show again after that.

## Game controller

Plug in a controller and press a button. A ring shows where you are, and a bar along the bottom
shows what each button does. It goes away when you use the mouse or the keyboard.

| Button | What it does |
|---|---|
| D-pad or left stick | Move from control to control |
| A | Press the marked control, or start typing in a box |
| D-pad left or right | Change the number in a box; hold it to go faster (the left stick moves on instead) |
| B | Close the menu or dialog on top, then the save. It asks first when there are unsaved changes |
| X | Find on the open tab |
| Y | Search everything: commands, games, recent files and values |
| L1 and R1 | Previous and next section of a dedicated editor, or Values, Tree and Raw JSON |
| L2, R2 or right stick | Scroll |
| Start | Save. The list of changes always comes up first |

On a PlayStation controller, A is Cross, B is Circle, X is Square and Y is Triangle. On a Nintendo
controller, A and B are where their letters are.

On a Steam Deck, add the program to Steam (*Games › Add a Non-Steam Game*), start it in Gaming Mode and
choose the *Gamepad* controller layout. To type in a box, press A and then Steam + X for the on-screen
keyboard. While you use a controller, files are picked in the program's own file list, because the
system's file window can't be worked with one.

Controllers work in the downloads for Windows, Linux and macOS, not in the browser or Android versions.

## More about the window

Tried an edit and loaded the save in the game? [Tell us whether it worked](https://github.com/Lucasifium/universal-save-editor/issues/new?template=worked-in-game.yml)
(no save is sent). Every game page on the website has the same link, and games reported to work in the
game itself are marked *Confirmed in game*.

The themes meet contrast guidelines for text and control outlines, everything can be reached with
the keyboard (a focus ring shows where Tab is), and buttons and boxes have names for screen readers.

**New-version alert (optional):** *Edit › Preferences › Tell me when a new version is out* makes the program ask GitHub for the newest release when it starts and show a dismissible banner with a download link when there is one. The first time you start the program it asks once whether to turn this on (Yes is the default); the answer is remembered across versions, and you can change it in Preferences, so the program can stay fully offline. The only thing sent is the request for the project's public "latest release" page (no save, game or personal data); with no connection it does nothing. *Help › Check for a new version* does the same once, on demand. Not in the browser or Android versions.

Japanese, Chinese and Korean names in saves use your system's fonts (Yu Gothic, Microsoft YaHei and
Malgun Gothic on Windows; Noto CJK and similar on Linux; Hiragino and Apple SD Gothic on macOS),
loaded only when a save needs them. The browser version can't reach system fonts, so such names may
show as boxes there.

Theme, zoom (Ctrl +/−), the window size, recent files and view toggles are remembered in
`settings.json` (written to a temporary file and renamed, so a crash never leaves it half written) in `%APPDATA%\UniversalSaveEditor` (Windows), `~/Library/Application Support/UniversalSaveEditor`
(macOS), `~/.config/UniversalSaveEditor` (Linux) or the app's private storage (Android).

## Tests

    cargo test

Manual checks (ignored by default): `cli_edit` edits any file from the command line,
`scan_real_saves` surveys sample saves read-only (detect, re-encode, simulated edit + verification), and
`bug_hunt` (`SAVE_EDITOR_SCAN=list.txt`) stress-tests a list of saves: ~150 edits of every kind per file,
save + re-open comparison, and damaged/truncated copies to make sure nothing crashes.
