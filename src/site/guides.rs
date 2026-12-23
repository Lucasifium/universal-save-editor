//! How-to guides for the game engines whose saves look alike from game to game (Ren'Py, RPG Maker,
//! Unity, Unreal Engine, Godot and others). A guide is a block of the game's page when the catalog has
//! an entry for the engine, and a page of its own (Unreal Engine, Godot) when it has not.

pub(super) struct Guide {
    /// The catalog entry whose page carries the guide; `None` for a guide page of its own.
    pub game: Option<&'static str>,
    /// The engine's name as the guide titles use it.
    pub engine: &'static str,
    /// The anchor of the guide inside its page, and the name the "queue" and sitemap use.
    pub anchor: &'static str,
    /// Page name and folder for a guide page of its own (`<slug>/`).
    pub slug: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub lead: &'static str,
    /// A short sentence for the home page's list of guides.
    pub blurb: &'static str,
    /// Where a save is kept: (system, folder) rows.
    pub where_rows: &'static [(&'static str, &'static str)],
    /// The guide's sections as HTML (`<h3>` headings, paragraphs and lists).
    pub body: &'static str,
    /// Questions and answers (HTML) for a guide page of its own.
    pub faq: &'static [(&'static str, &'static str)],
}

pub(super) const GUIDES: &[Guide] = &[
    Guide {
        game: Some("Ren'Py visual novels"),
        engine: "Ren'Py",
        anchor: "renpy-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "Visual novels: where the saves live, signed saves and what the variables are.",
        where_rows: &[
            ("Windows", r"%APPDATA%\RenPy\<game>-<number>"),
            ("Linux", "~/.renpy/<game>-<number>"),
            ("macOS", "~/Library/RenPy/<game>-<number>"),
        ],
        body: r#"<p>Ren'Py is the engine behind most visual novels. Its saves look the same in every game, so one guide covers them all. Some games, and older versions of the engine, keep saves in a <code>saves</code> folder next to the game instead.</p>
<h3>The files</h3>
<ul>
<li><code>1-1-LT1.save</code>, <code>1-2-LT1.save</code> and so on: one file per save slot (page, slot). <code>auto-1-LT1.save</code> and <code>quick-1-LT1.save</code> are the automatic and quick saves.</li>
<li><code>persistent</code>: what the game remembers between playthroughs, such as gallery unlocks, endings seen and settings. Its values are edited the same way.</li>
<li>A <code>.save</code> file is a zip archive holding the game's variables, a screenshot and a signature. The editor opens the archive for you, and puts it back together on save.</li>
</ul>
<h3>What the values mean</h3>
<p>The editor lists the story's own variables: numbers (money, affection, stats), true/false flags (a route finished, a scene seen) and text (the player's name). Names come from the game's script, so they differ from game to game: use the filter box, and look for <code>money</code>, <code>gold</code>, <code>love</code>, <code>points</code> and <code>route</code>. The usual ones are shown first. The engine's own internals sit under a separate heading and are best left alone.</p>
<h3>Signed saves (Ren'Py 8.1 and newer)</h3>
<p>Newer versions of Ren'Py sign every save with a key kept on your computer (on Windows, <code>%APPDATA%\RenPy\tokens\security_keys.txt</code>). A save whose data no longer matches its signature makes the game ask whether to trust it, and may refuse it. On Windows, Universal Save Editor signs the edited save again with your own key, which is what the game does itself when it saves, so the game loads it normally. If the key isn't found, it leaves the signature out and the game asks once before loading the save. A <code>persistent</code> file that carries a signature is not saved without the key, because the game would throw it away.</p>
<h3>Rollback</h3>
<p>A Ren'Py save also keeps a short history of earlier values, for rolling back. On load the game steps back to the last choice using that history, which would undo an edit made only to the current value. The editor changes the earlier copies too, so the edit is still there after loading.</p>
<h3>Things to know</h3>
<ul>
<li>Close the game before you edit, and load the edited slot from the game's own load screen.</li>
<li>Changing a number is safe; changing a true/false flag can skip or repeat a scene, so make a backup first (the editor does, automatically) and change one flag at a time.</li>
</ul>"#,
        faq: &[],
    },
    Guide {
        game: Some("RPG Maker MV / MZ games"),
        engine: "RPG Maker MV and MZ",
        anchor: "rpg-maker-mv-mz-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "MV and MZ games: gold, party members, items and the save folder inside the game.",
        where_rows: &[("MV", r"<game folder>\www\save\file1.rpgsave"), ("MZ", r"<game folder>\save\file1.rmmzsave")],
        body: r#"<p>RPG Maker MV and MZ are built on web technology, and their saves are small text files kept inside the game's own folder (for a Steam game, under <code>steamapps\common\&lt;game&gt;</code>). Every MV or MZ game saves the same way, so this guide covers them all.</p>
<h3>The files</h3>
<ul>
<li><code>file1.rpgsave</code>, <code>file2.rpgsave</code> and so on (MV), or <code>file1.rmmzsave</code> (MZ): one per save slot. Slot 0 is the automatic save in some games.</li>
<li><code>global.rpgsave</code> (<code>global.rmmzsave</code>) lists the slots the load screen shows, and <code>config.rpgsave</code> holds the options. Open the numbered files to change your game.</li>
<li>The text inside is packed (LZ-String) JSON; the editor unpacks it and packs it again on save.</li>
<li>A game played in a web browser keeps its saves in the browser's storage instead, not in files, so there is nothing to open.</li>
</ul>
<h3>What can be changed</h3>
<ul>
<li><strong>Gold, steps and play time.</strong> The party's gold is the number most people want.</li>
<li><strong>Each party member.</strong> Name, level, experience, HP, MP and TP, the bonuses added to each stat, what they wear, and the skills they know. Changing a level sets the experience it starts at.</li>
<li><strong>Items, weapons and armor.</strong> Change a count, remove an entry, or add one.</li>
<li><strong>Variables, switches and map events.</strong> The game's own story counters, and what each event remembers (an opened chest, for example).</li>
</ul>
<p>The game's database is what gives a number its name, and it isn't part of the save: item 1 is whatever the game's maker put first. The names are in the game's <code>data</code> folder. When the save sits inside the game's folder the editor finds them by itself. Otherwise point it there with <em>Tools › Locate game data folder</em>.</p>
<h3>Things to know</h3>
<ul>
<li>Only add item numbers that exist in the game's database: an unknown number can stop the game when the item is shown.</li>
<li>Without the game's data the editor can't tell how much experience a level needs. Raise both then, because the game works the level out from the experience when the party next gains any.</li>
<li>Switches and variables drive the game's story. Change them one at a time and keep a backup.</li>
<li>The editor has a ready-made <em>max gold</em> preset for these games, which only ever raises the number.</li>
<li>Close the game first. Plugin-heavy games may add their own data to the save; it opens as part of the same tree.</li>
</ul>"#,
        faq: &[],
    },
    Guide {
        game: Some("RPG Maker XP games"),
        engine: "RPG Maker XP, VX and VX Ace",
        anchor: "rpg-maker-xp-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "XP, VX and VX Ace games: the Ruby save files and the database numbers.",
        where_rows: &[("XP", r"<game folder>\Save1.rxdata"), ("VX", r"<game folder>\Save1.rvdata"), ("VX Ace", r"<game folder>\Save1.rvdata2")],
        body: r#"<p>The older RPG Maker versions (XP, VX and VX Ace) write their saves as Ruby data. Games made with them, including many well-known indie RPGs, usually keep the files in the game's own folder; a few use a folder named after the game under your user folder.</p>
<h3>The files</h3>
<ul>
<li><code>Save1.rxdata</code> (XP), <code>Save1.rvdata</code> (VX) and <code>Save1.rvdata2</code> (VX Ace), numbered for each slot (<code>Save2</code>, <code>Save3</code> and so on).</li>
<li>The data is a Ruby object dump (Marshal). The editor reads it and writes it back as it was, with only the values you changed different.</li>
</ul>
<h3>What can be changed</h3>
<ul>
<li><strong>Gold, steps and play time.</strong></li>
<li><strong>The party and every actor.</strong> Level, experience, HP, SP or MP, stat bonuses, equipment and skills.</li>
<li><strong>Items, weapons and armor you carry.</strong> Change a count, remove an entry, or add one.</li>
<li><strong>Variables, switches and map events.</strong> The game's own story counters. Change few, and keep a backup.</li>
</ul>
<h3>Things to know</h3>
<ul>
<li>Numbers refer to the game's database, which lives in the game's <code>Data</code> folder (<code>Items.rxdata</code> and similar) and is not part of the save. When the save sits inside the game's folder the editor reads the names from there. Otherwise point it there with <em>Tools › Locate game data folder</em>.</li>
<li>Keep the item numbers you add inside the database's range, or the game may stop when it draws the item.</li>
<li>Close the game before you edit, and keep the backup the editor makes until you have tried the edit in the game.</li>
</ul>"#,
        faq: &[],
    },
    Guide {
        game: Some("RPG Maker 2000 / 2003 games"),
        engine: "RPG Maker 2000 and 2003",
        anchor: "rpg-maker-2000-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "RPG Maker 2000 and 2003: the Save01.lsd files, the party, variables and switches.",
        where_rows: &[("Windows", r"<game folder>\Save01.lsd")],
        body: r#"<p>Games made with RPG Maker 2000 or 2003 keep their saves in the game's folder, next to <code>RPG_RT.exe</code>. One guide covers them all, because they save the same way.</p>
<h3>The files</h3>
<ul>
<li><code>Save01.lsd</code>, <code>Save02.lsd</code> and so on, one for each slot.</li>
<li><code>RPG_RT.ldb</code> and <code>RPG_RT.lmt</code> are the game's database and map list. They are not saves, but the editor reads the names from them.</li>
</ul>
<h3>What can be changed</h3>
<ul>
<li><strong>The party.</strong> Gold, steps, battles, victories, defeats and escapes.</li>
<li><strong>Characters.</strong> Name, level, experience, HP, MP, stat bonuses, equipment and skills.</li>
<li><strong>Items.</strong> Change how many you carry, remove an entry or add one.</li>
<li><strong>Variables and switches.</strong> The game's own story counters and flags.</li>
</ul>
<h3>Things to know</h3>
<ul>
<li>Keep the save in the game's folder while you edit, so the editor can show names instead of numbers. If it is somewhere else, use <em>Tools &rsaquo; Locate game data folder</em>.</li>
<li>Switches and variables drive the story. Change one at a time and keep a backup.</li>
<li>Close the game before you edit, then load the slot from the game's load screen.</li>
</ul>"#,
        faq: &[],
    },
    Guide {
        game: Some("Twine games (SugarCube)"),
        engine: "Twine (SugarCube)",
        anchor: "twine-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "Twine games made with SugarCube: exported save files and story variables.",
        where_rows: &[("Any system", "The file you export from the game\'s Saves menu, usually in Downloads")],
        body: r#"<p>Many text games are made with Twine and its SugarCube format. They usually keep saves in the browser, where there is no file to open, so export one first from the game's <em>Saves</em> menu (<em>Save to disk</em>).</p>
<h3>What can be changed</h3>
<ul>
<li>The story's variables as they were at the moment you saved: numbers such as money or stats, true/false flags, text and lists.</li>
<li>Values that look like money and the like are listed first, and a filter finds the rest by name.</li>
</ul>
<h3>Loading the edited save</h3>
<ol>
<li>Edit the exported file and save it.</li>
<li>In the game, open the <em>Saves</em> menu and choose <em>Load from disk</em>.</li>
</ol>
<p>Variable names come from the game's author, so they differ from game to game.</p>"#,
        faq: &[],
    },
    Guide {
        game: Some("TyranoScript and TyranoBuilder games"),
        engine: "TyranoScript and TyranoBuilder",
        anchor: "tyranoscript-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "TyranoScript visual novels: story variables, save slots, gallery and endings.",
        where_rows: &[("Windows", r"<game folder>\<game>_tyrano_data.sav and <game>_sf.sav")],
        body: r#"<p>TyranoScript and TyranoBuilder games keep their saves as <code>.sav</code> files, usually in the game's own folder.</p>
<h3>The files</h3>
<ul>
<li><code>&lt;game&gt;_tyrano_data.sav</code> holds the save slots, and <code>&lt;game&gt;_tyrano_quick_save.sav</code> the quick save.</li>
<li><code>&lt;game&gt;_sf.sav</code> holds what every slot shares, including the gallery and the endings you have seen.</li>
</ul>
<h3>What can be changed</h3>
<ul>
<li>The story variables of each slot: numbers, true/false flags, text and lists.</li>
<li>In the shared file, the variables all slots use, with a button that turns on the flags named after endings or the gallery.</li>
</ul>
<h3>Things to know</h3>
<ul>
<li>Close the game before you edit, and keep the backup the editor makes.</li>
<li>A true/false flag can skip or repeat a scene, so change one at a time.</li>
</ul>"#,
        faq: &[],
    },
    Guide {
        game: Some("Naninovel games"),
        engine: "Naninovel",
        anchor: "naninovel-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "Naninovel visual novels: the Saves folder in LocalLow, variables and unlocks.",
        where_rows: &[("Windows", r"%USERPROFILE%\AppData\LocalLow\<company>\<game>\Saves")],
        body: r#"<p>Naninovel is a visual novel system for Unity. Its saves sit in a <code>Saves</code> folder under <code>LocalLow</code>.</p>
<h3>The files</h3>
<ul>
<li><code>GameSave001.nson</code> (or <code>.json</code>), one for each slot, and quick saves named <code>GameQuickSave001</code>.</li>
<li><code>GlobalSave.nson</code> holds what every slot shares, including unlocked gallery pictures and endings.</li>
</ul>
<h3>What can be changed</h3>
<ul>
<li>The story's variables: numbers, true/false flags and text.</li>
<li>Values the game keeps in its own parts, such as an inventory, when the save holds them.</li>
<li>In the shared file, unlocked items, with a button that unlocks everything listed.</li>
</ul>
<h3>Things to know</h3>
<ul>
<li>Close the game before you edit, and load the slot from the game's load screen.</li>
<li>Variable names come from the game's author, so they differ from game to game.</li>
</ul>"#,
        faq: &[],
    },
    Guide {
        game: None,
        engine: "GameMaker",
        anchor: "gamemaker-guide",
        slug: "gamemaker-save-editor",
        title: "GameMaker Save Editor | Universal Save Editor",
        desc: "Free, offline save editor for GameMaker games: open INI, JSON and ds_map saves, change values by name and back up first.",
        lead: "Games made with GameMaker often keep their progress in INI or JSON text, sometimes with whole lists and maps packed into long rows of letters and numbers. Universal Save Editor unpacks those and shows each value by name.",
        blurb: "GameMaker: where saves live, INI and JSON files and packed ds_map text.",
        where_rows: &[
            ("Windows", r"%LOCALAPPDATA%\<game>"),
            ("Linux", "~/.config/<game>"),
            ("macOS", "~/Library/Application Support/<company and game>"),
        ],
        body: r#"<h2>Finding the folder</h2>
<p>Most GameMaker games save to a folder named after the game under <code>%LOCALAPPDATA%</code>. Sort the files by date and pick the one that changed when you last saved.</p>
<h2>What the editor opens</h2>
<ul>
<li><strong>INI and JSON files</strong>, shown as named values.</li>
<li><strong>Packed lists and maps.</strong> Long strings of hexadecimal from <code>ds_map_write</code>, <code>ds_list_write</code> and <code>ds_grid_write</code> open as ordinary entries, whether they are a whole file, lines of a text file or values in an INI file.</li>
<li><strong>Anything else.</strong> Other text files open as text, and binary files the editor doesn't know open in the hex view, where value search can find a number you know.</li>
</ul>
<h2>Things to know</h2>
<ul>
<li>Close the game before you edit, and keep the backup the editor makes.</li>
<li>Some games add their own encryption or checksum. If the game refuses an edited save, restore the backup.</li>
</ul>"#,
        faq: &[
            ("Which GameMaker games does it work with?", "Any whose save is INI, JSON or one of the packed formats above. Unknown binary formats open in the hex view with value search."),
            ("My save is a long line of letters and numbers. Is that a problem?", "Usually not. That is how GameMaker stores a list or a map, and the editor opens it as named entries."),
        ],
    },
    Guide {
        game: None,
        engine: "KiriKiri",
        anchor: "kirikiri-guide",
        slug: "kirikiri-save-editor",
        title: "KiriKiri Save Editor | Universal Save Editor",
        desc: "Free, offline save editor for KiriKiri and KAG visual novels: open .ksd and .kdt saves, change the values and back up first.",
        lead: "KiriKiri and its KAG script system run many visual novels. Their <code>.ksd</code> and <code>.kdt</code> saves look like noise in a text editor. Universal Save Editor unpacks them and shows the values by name.",
        blurb: "KiriKiri and KAG visual novels: the savedata folder and .ksd and .kdt files.",
        where_rows: &[
            ("Windows", r"<game folder>\savedata"),
            ("Some games", r"Documents\<publisher>\<game>"),
        ],
        body: r#"<h2>The files</h2>
<ul>
<li><code>datasu.ksd</code> and <code>datasc.ksd</code> usually hold what every slot shares, such as settings and unlocks.</li>
<li><code>data0.kdt</code> (or <code>.bmp</code>) and so on are the save slots. Some slot files start with a small picture for the load screen, which the editor keeps as it was.</li>
</ul>
<h2>What can be changed</h2>
<p>The values the game's scripts saved: flags, counters, names and lists. The editor reads plain, scrambled and compressed files and writes each back the same way.</p>
<h2>Things to know</h2>
<ul>
<li>Close the game before you edit, and keep the backup the editor makes.</li>
<li>In one of the two scrambled styles a few characters can't be stored. The editor tells you instead of writing a broken file.</li>
</ul>"#,
        faq: &[
            ("Why does my .ksd file look like nonsense?", "KiriKiri can scramble or compress its saves. The editor undoes that when it opens the file and redoes it when you save."),
            ("Which value unlocks the gallery?", "It depends on the game. Look in the shared .ksd file for names with words like cg, gallery or ending, or compare a save from before and after an unlock."),
        ],
    },
    Guide {
        game: Some("Unity games (PlayerPrefs)"),
        engine: "Unity",
        anchor: "unity-guide",
        slug: "",
        title: "",
        desc: "",
        lead: "",
        blurb: "Unity games: PlayerPrefs in the registry, save files in LocalLow and Easy Save.",
        where_rows: &[
            ("Windows, PlayerPrefs", r"Registry: HKCU\Software\<company>\<game>"),
            ("Windows, save files", r"%USERPROFILE%\AppData\LocalLow\<company>\<game>"),
            ("Linux", "~/.config/unity3d/<company>/<game>/ (prefs and save files)"),
            ("macOS", "~/Library/Preferences/unity.<company>.<game>.plist and ~/Library/Application Support/<company>/<game>"),
        ],
        body: r#"<p>Unity is used for thousands of games, and each one decides for itself how to save. Most use one of a few ways, and the editor handles each.</p>
<h3>PlayerPrefs</h3>
<p>Small games often keep coins, unlocks and settings in PlayerPrefs. On Windows they are in the registry under <code>HKCU\Software\&lt;company&gt;\&lt;game&gt;</code>; on Linux in a <code>prefs</code> file under <code>~/.config/unity3d</code>; on macOS in a <code>unity.*.plist</code> file. Choose <em>Unity games (PlayerPrefs)</em> in <em>Find my game's saves</em>: the registry key opens like a save, every pref by name with its type (whole number, decimal or text) kept, and saving writes it back. <strong>Close the game first</strong>: Unity writes its prefs when the game quits, so an open game would put the old values back.</p>
<h3>Save files in LocalLow</h3>
<p>Larger games write real save files into their data folder: <code>%USERPROFILE%\AppData\LocalLow\&lt;company&gt;\&lt;game&gt;</code> on Windows. What is inside depends on the game:</p>
<ul>
<li><strong>JSON or XML text.</strong> Opens as a list of named values.</li>
<li><strong>.NET BinaryFormatter</strong> (<code>.dat</code>, <code>.sav</code> and similar). Opens as a tree of the game's own objects, with numbers and text editable.</li>
<li><strong>Easy Save 3</strong> (<code>.es3</code>), a very common save plugin. It is JSON, sometimes encrypted with AES and compressed with gzip. The editor tries the plugin's default password by itself; if the game uses its own, enter it in <em>Tools &rsaquo; Decrypt with password</em>.</li>
<li><strong>Odin Serializer, Adventure Creator and Naninovel</strong> saves. Open with their values by name.</li>
<li><strong>Anything else.</strong> A file the editor doesn't recognize opens as raw data, where value search can find a number you know.</li>
</ul>
<h3>Things to know</h3>
<ul>
<li>Several games keep both: options in PlayerPrefs and progress in files. Check both places if one doesn't have what you want.</li>
<li>A save with a checksum or hash next to it stops loading after an edit unless the checksum is made again. The editor looks for one near the start or end of the file and writes it again on every save.</li>
<li>Steam Cloud may copy an older save over an edited one the next time the game starts. Edit with the game closed and, if needed, turn cloud sync off for the game first.</li>
</ul>"#,
        faq: &[],
    },
    Guide {
        game: None,
        engine: "Unreal Engine",
        anchor: "unreal-engine-guide",
        slug: "unreal-engine-save-editor",
        title: "Unreal Engine Save Editor | Universal Save Editor",
        desc: "Free, offline save editor for Unreal Engine 4 and 5 games: open the .sav files of games that use SaveGame, change numbers and text, and back up first.",
        lead: "Many games made with Unreal Engine 4 and 5 write their saves as <code>.sav</code> files in the same layout (GVAS). Universal Save Editor opens them, shows every property by name, and writes your changes back. It works offline, backs up every save first, and some of these games have a screen of their own.",
        blurb: "Unreal Engine 4 and 5: the SaveGames folder, GVAS saves and what the editor can change.",
        where_rows: &[
            ("Windows", r"%LOCALAPPDATA%\<project>\Saved\SaveGames"),
            ("Steam on Linux (Proton)", "…/compatdata/<app id>/pfx/drive_c/users/steamuser/AppData/Local/<project>/Saved/SaveGames"),
            ("Some games", r"Steam\userdata\<account>\<app id>\remote"),
        ],
        body: r#"<h2>What an Unreal Engine save is</h2>
<p>When an Unreal Engine game saves with the engine's standard <em>SaveGame</em> system, it writes a <code>.sav</code> file that starts with the letters <code>GVAS</code>. Inside are the game's own variables, each with a name, a type and a value: whole numbers, decimals, true/false flags, text, lists and structures. The names are the ones the game's developers gave their variables, so a coin counter might be called <code>Coins</code>, <code>Money</code> or <code>Currency</code>, and a level <code>PlayerLevel</code>.</p>
<h2>Finding the folder</h2>
<p>The folder is named after the game's internal project name, which is not always the name on the box. Look in <code>%LOCALAPPDATA%</code> for a folder with a <code>Saved\SaveGames</code> folder inside it. The editor's <em>Find my game's saves</em> does this for the games it knows.</p>
<h2>What can be changed</h2>
<ul>
<li><strong>Numbers and text.</strong> Whole numbers, decimals and names are changed in place. The editor also fixes the size fields the format keeps for each property, so the file stays consistent when text gets longer or shorter.</li>
<li><strong>True/false flags.</strong> They open as ticks.</li>
<li><strong>Lists and maps.</strong> The entries are shown one by one, in old and new saves, and the values inside them can be edited. Entries can't be added or taken out.</li>
<li><strong>Item names and choices.</strong> In a game without a screen of its own, item and row names can be changed too. A choice from a fixed list, such as a difficulty, can become any other one the save already uses.</li>
<li><strong>Whatever the editor doesn't understand</strong> is shown read-only, and left exactly as it was.</li>
</ul>
<h2>How to find the value you want</h2>
<ol>
<li>Use the filter box with words like <code>coin</code>, <code>money</code>, <code>gold</code>, <code>xp</code>, <code>level</code>, <code>health</code> or <code>stamina</code>.</li>
<li>Not sure which value it is? Save in the game, note the number you want to change, spend or gain some of it, save again, and use <em>Tools &rsaquo; Compare with another save</em>. It lists exactly what changed.</li>
<li>Many games keep the character in one file and the world in another; the one with the number you saw in the game is the one to open.</li>
</ol>
<h2>Games that wrap the file</h2>
<p>Some games compress or encrypt the file around the GVAS data, or add a checksum (Palworld, Ace Combat 8, Stellar Blade and others). For those the editor removes the wrapper, and puts it back and writes the checksum again on save. For an unknown wrapper, the file opens as raw data with value search instead.</p>
<h2>Things to know</h2>
<ul>
<li>Close the game first, and keep the automatic backup until you've tried the edit in the game.</li>
<li>Games sometimes keep a second copy of a value (a number for the menu, a number for the world). If one doesn't stick, look for another with a similar name.</li>
<li>Don't edit saves of online or multiplayer modes.</li>
</ul>"#,
        faq: &[
            ("Which Unreal Engine games does it work with?", "Any game that saves with the engine's SaveGame system opens as a list of named values. Games with a screen of their own are marked in the game list; the others open in the values editor with a filter and value search."),
            ("How do I know a save is an Unreal Engine save?", "The first four letters of the file are <code>GVAS</code>, and the file ends in <code>.sav</code> inside a <code>Saved\\SaveGames</code> folder. The editor recognizes it by itself when you open it."),
            ("Why doesn't my edit show up in the game?", "Some games keep a second copy of the value, or read it from the cloud save. Close the game, check that the file you edited is the one the game loads, and try a similarly named value."),
        ],
    },
    Guide {
        game: None,
        engine: "Godot",
        anchor: "godot-guide",
        slug: "godot-save-editor",
        title: "Godot Save Editor | Universal Save Editor",
        desc: "Free, offline save editor for Godot games: open JSON, config, resource and binary saves from the game's user folder, change values, and back up first.",
        lead: "Godot games keep their saves in a <code>user://</code> folder, in whatever format the developer picked. Universal Save Editor opens the common ones (JSON, config files, resource files, binary Variant files and password-protected files), shows each value by name, and backs up every save first. It works offline.",
        blurb: "Godot: the app_userdata folder, JSON, config, resource and binary saves, and encrypted files.",
        where_rows: &[
            ("Windows", r"%APPDATA%\Godot\app_userdata\<project>"),
            ("Linux", "~/.local/share/godot/app_userdata/<project>"),
            ("macOS", "~/Library/Application Support/Godot/app_userdata/<project>"),
        ],
        body: r#"<h2>Finding the folder</h2>
<p>A Godot game saves to the <code>user://</code> folder. On Windows it is <code>%APPDATA%\Godot\app_userdata\&lt;project name&gt;</code>; Linux and macOS are in the list above. Some games choose their own folder name instead, which is then right beside it under <code>%APPDATA%</code>. The folder holds whatever files the game's developer wrote, so look at the names and the dates to find the one that changes when you save.</p>
<h2>The formats</h2>
<ul>
<li><strong>JSON</strong> (<code>.json</code>, and often <code>.save</code> or <code>.dat</code> files that hold text). The most common choice. Opens as a tree of named values.</li>
<li><strong>Config files</strong> (<code>.cfg</code>, <code>.ini</code>), Godot's <code>ConfigFile</code> format with <code>[sections]</code> and <code>key=value</code> lines. Opens as sections of named values, including the lists and dictionaries inside them.</li>
<li><strong>Binary Variant files</strong> written with <code>store_var</code> in Godot 3 or 4. Opens as a typed tree (numbers, text, lists, dictionaries, vectors). The editor only accepts a file if writing it back unchanged would reproduce it byte for byte; a file that uses a type it doesn't know opens as raw data instead of risking a bad save.</li>
<li><strong>Password-protected files</strong> (<code>open_encrypted_with_pass</code>). They need the game's password: use <em>Tools &rsaquo; Decrypt with password</em>, and the file is encrypted again with the same password on save. The editor cannot guess a password; some games publish theirs, or their community does.</li>
<li><strong>Resource files</strong> (<code>.tres</code>, <code>.res</code>), which many games save with <code>ResourceSaver</code>. The values of the main resource and of the ones inside it open by name.</li>
<li><strong>Compressed files</strong> (<code>open_compressed</code> and compressed <code>.res</code> files) are unpacked on opening and packed the same way on saving.</li>
</ul>
<h2>What can be changed</h2>
<p>Numbers, text and true/false values in whatever the file holds: coins, health, experience, unlocked levels, settings. A game with a screen of its own in the editor (for example <em>Luck be a Landlord</em>) shows its values under familiar names.</p>
<h2>Things to know</h2>
<ul>
<li>Close the game before you edit, and keep the backup the editor makes.</li>
<li>Godot stores whole numbers and decimals as different types, and a game that expects a whole number can fail on a decimal. The editor keeps the type the file had.</li>
<li>A game's exported data (<code>.pck</code> files) is not a save and isn't touched. Settings that the game keeps in <code>project.godot</code> are not saves either.</li>
<li>Links from one resource to another file or node are shown but can't be changed.</li>
</ul>"#,
        faq: &[
            ("How do I find a Godot game's save folder?", "Open <code>%APPDATA%\\Godot\\app_userdata</code> (Windows) and look for the folder named after the game. If it isn't there, the game uses its own folder name directly under <code>%APPDATA%</code>. The editor's <em>Find my game's saves</em> lists these for the games it knows."),
            ("My Godot save is unreadable. What now?", "If it looks like random bytes, the game probably encrypts it with a password. Use <em>Tools &rsaquo; Decrypt with password</em> if you have the password; without it the file can't be opened. A text file that starts with <code>{</code> is JSON and opens normally."),
            ("Is it safe for the game's save?", "The editor writes the file back in the same format, checks it by reading it again, and backs up the old one first. A Godot file it cannot reproduce exactly is shown as raw data instead of being rewritten."),
        ],
    },
];

/// The guide carried by a catalog game's page.
pub(super) fn guide_for(game: &str) -> Option<&'static Guide> {
    GUIDES.iter().find(|g| g.game == Some(game))
}

/// The guides that have a page of their own.
pub(super) fn own_pages() -> impl Iterator<Item = &'static Guide> {
    GUIDES.iter().filter(|g| g.game.is_none())
}
