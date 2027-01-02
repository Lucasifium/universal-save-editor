# Changelog

## 1.3.0

> Same icons on every system, a toolbar that fits small windows, a High contrast theme, touch-friendly sizes for Android, and clearer messages and backups

- The question about checking for new versions is now a line on the start page instead of a window on first launch. Nothing is checked unless you say yes.
- Named values can carry a note, and the names file you export holds the game's name and no part of your save. Importing shows what will be added before anything changes.
- New command line commands `export-names` and `import-names`.
- Backups now say what the save after them changed, such as "Gil 1,234 to 99,999", so you can pick the right one. Exported backups keep this.
- The Save manager lists the original save (the .bak file) along with the other backups.
- Times are shown in your computer's time zone.
- The "Save changes?" list uses the same value names as the dedicated editor, and warns about very large amounts only when you enter one. So does the hint of a value.
- Fixed: counts of one no longer read "1 backups" and the like.
- Fixed: saving an Xbox app save no longer leaves a .bak file in the folder the Xbox app syncs.
- Quick action buttons use the same words from screen to screen (Unlock all, Max all, Fill all), and counts in headings are written the same way.
- Game descriptions say what you can change and leave out how the save is stored.
- Fixed: a few translated texts ended in a stray half sentence.
- Dedicated editors are easier to scan: a value at the top of the page is no longer repeated in the lists below, and a list no longer repeats the name of its tab.
- The reminder to close the game now appears once, when you save, instead of at the top of every game.
- Every dedicated editor now starts the same way: the name of the game, one line on what you can edit, and "Where is this file?", which opens to the folder and file name of the save. The character or save name stands at the right, next to the play time.
- On a short editor, the list of your changes appears in the empty space under the values.
- Numbers from 1,000 up have their digits grouped everywhere. Years stay as they are.
- In a list, either every number has − and + buttons or none has, and the filter box appears only on lists of 15 rows or more.
- Play time reads the same in every game, such as 15 h 17 min, and is changed in hours and minutes instead of seconds or frames.
- Values that can't be changed have a small lock next to them. Point at the lock, or tap it, to see why.
- Error messages are now in your language. They say what you can do next, and what the editor found wrong in the file follows under "Details".
- A save packed with a game's own compression library, such as one from Atomic Heart or Palworld, no longer opens as raw bytes when that library isn't found. The editor says which file is missing and where your games keep it, and lets you choose it. Final Fantasy XVI saves without the game, and Animal Crossing: New Horizons saves without their header file, work the same way.
- The buttons have the same icons on Windows, Linux, macOS, Android and in the browser. Before, only Windows had them.
- The toolbar stays on one line in a small window: Save manager and Close save move into a menu, and a long file name is shortened in the middle.
- New High contrast theme, in Preferences and the View menu.
- Works with a game controller, on a Steam Deck or anywhere else: move with the d-pad or the left stick, step a number with left and right, and press Start to review your changes and save. A bar along the bottom shows what each button does.
- Fixed: the scroll bar of a wide table further down could lie across the panel above it.
- "Something wrong with this editor?" at the bottom of a game's editor opens a report form with the game and version filled in.
- The game list marks only the games without a dedicated editor, instead of putting a badge on every row.
- On a Mac, the menus are in the menu bar at the top of the screen, and Cmd+, opens Preferences.
- On a touch screen, and so in the Android app, buttons, boxes and switches are big enough to tap. Numbers with a known limit have a Max button, a tap on a value's name shows its notes, and holding a value opens its menu.
- On a phone the tabs of a dedicated editor are one line that slides sideways and the find box opens from a button, so the values start near the top.
- The tabs of a dedicated editor stay on one line. Those that don't fit are under "More tabs", with a dot when one of them has changes.
- In a narrow window the limit of a number is shown under its box. It used to be left out.
- Fixed: Cmd+Q on a Mac quit without asking about unsaved changes.
- Fixed: the Tab key could not get past the Save button while there was nothing to save.
- Fixed: in a small window some tables and long lists were cut off at the right edge, with a scroll bar over their last row. They now fit.
- The dimmed Save, Undo and Redo buttons and the small line at the bottom are easier to read.
- The top of a game's editor now uses one of 12 clear colours, as a thin line and the title. Before, there were over a thousand, and the browns and olives looked muddy.
- Choose the colours of the editor. Eight ready-made looks are on the start page, some of them quieter than the navy one, and "Make your own" sets a colour for each corner of the windows, the buttons and the titles. Text stays readable whatever you pick.
- Titles can have one colour for every game instead of a different one for each. The switch is in the Colours window, in the View menu.
- Fixed: in a narrow window the limit under a number could be half covered by the next row.
- A message in the status bar that is too long for a small window now takes more lines instead of ending in "...", and the "Names from game data" badge no longer takes a line of its own.
- Fixed: on a small phone screen the Backup space window cut off the number and size of the backups.

## 1.2.2

> Highest values on about 200 game screens, and fixes for saves that opened without their screen

- Fixed: a Jurassic World Evolution 2 sandbox save, which holds no money, opened without its screen.
- Fixed: changing the ID of an item in an Infinity Strash save made the save open without its screen.
- Fixed: about 60 game screens find the save by a name or ID it holds, such as an item name or a title. Changing that value in the full list made the save open without its screen the next time, so it can't be edited any more.
- The highest value a game allows is now known for hundreds more fields on about 200 game screens: hover over a value to see it, or right-click for Max.
- Values the game allows but the editor refused can now be set: gold and SP in Super Smash Bros. Ultimate, food in Subnautica and Below Zero, money in BioShock 2 and SimTower, resources in The Sinking City, items in Secret of Mana (2018), silos and the vacpack in Slime Rancher, trait points in Remnant II, emeralds and Echo Shards in Minecraft Dungeons II, points in Dynasty Warriors 4, Pikmin in Pikmin 3, hero levels in Dungeon Defenders and unit strength in Panzer General (1994).
- Fixed: stacks in Scrap Mechanic went above what the game holds.

## 1.2.1

> The Angler, 15 more game screens and no more guessed limits

- New game: Call of the Wild: The Angler (money, XP, reputation and trophy tokens of every reserve, bait, gear mastery and statistics).

### PC and console versions of the same game

- Resident Evil 4 (2007): how far each weapon is tuned and the treasures you carry, in all 20 slots.
- Resident Evil 0 HD Remaster: Rebecca's and Billy's health.
- Devil May Cry HD Collection: Devil May Cry 1 has the difficulty, mission, health, skills, ranks, secret missions and statistics of each slot.
- Legend of Mana: the level, experience, HP and stats of the hero, the companion and the pet.
- Mega Man X8: the chips of X, Zero and Axl.
- LEGO Star Wars II: finished chapters, minikits, gold bricks and red bricks.
- LEGO Star Wars: The Video Game: the minikits of each chapter can be edited.
- Okami HD: health, food, ink and the Fog Pot. Okami for the PlayStation 2 has the Peace Bell and the Traveler's Charm.
- Tomb Raider: The Angel of Darkness for the PlayStation 2: health items and ammunition.
- Binary Domain: the weapon upgrades of the whole squad.
- Ninja Gaiden Sigma 2: health, magic and healing items of Ryu, Rachel, Ayane and Momiji.
- Yakuza 3 Remastered: casino chips and wooden tags.
- Saints Row: Gat Out of Hell: data clusters.
- Naruto Shippuden: Ultimate Ninja Storm Revolution: tickets and lucky tickets.
- Resident Evil 6: which skills you own.
- The Evil Within: syringes, matches, grenades, ammo and bolts, up to what Sebastian can carry.
- Risen 3: health and dexterity.
- Lost Planet 3: scrap.
- Dragon Ball Xenoverse: a screen for the characters and the bond with each master.
- New: Silent Hill 2 (2001) for PC and Xbox (health, healing items and ammo). The PlayStation 2 screen has the health too.
- New: Onimusha: Warlords (2019) for PC and Switch (enhancement points and items).
- New: Onimusha 3: Demon Siege for PC (souls, items and arrows).
- Ni no Kuni: Wrath of the White Witch, on PC and Switch: guilders, casino coins, and the level, experience, bond and stats of every familiar.
- South Park: The Stick of Truth: money, Canadian money, experience, upgrade points and perk points.
- Darksiders II: skill points, and the Stones of Power, Mystics and Resistance.
- Way of the Samurai 4: the blacksmith's ore, soul, and the maximum of each meter.
- Dead Rising 2: a button for every combo card.
- Batman: Arkham Asylum: character bios and character trophies.
- Batman: Arkham Origins: upgrade points.
- Fixed: some Ni no Kuni: Wrath of the White Witch Remastered saves did not open, and four of the six stats had the wrong names.
- Fixed: Way of the Samurai 4 showed health as vitality, and maximum health as health.
- Fixed: a second checksum in Onimusha: Warlords saves for the PlayStation 2 is now updated.
- Grand Theft Auto: Vice City for the PlayStation 2: health and armor.
- Beyond Good & Evil: K-bups, Starkos, PA-1s, pearls and the parts of the hovercraft, on PC and GameCube. PlayStation 2 saves open too.
- Dynasty Warriors 4 for the PlayStation 2: who can be played, and the level of every item.
- Fixed: Dynasty Warriors 4 for the PlayStation 2 showed the stats and weapon experience of one officer under the name of another.
- Fixed: Bayonetta showed the counts of five items (Magic Flute, Arcade Bullet, Red Hot Shot, Broken Heart and Broken Pearl) under the wrong names.
- Fixed: LEGO Star Wars II showed and wrote the wrong number of studs.

### New screens

- PC: Agent 64: Spies Never Die, Chaos Legion, Konung 2: Blood of Titans, LEGO Racers, Orcs Must Die!, Punch Club, Road Rash (1996) and Sonic CD.
- Nintendo 3DS: Chibi-Robo! Zip Lash and Rhythm Heaven Megamix.
- Switch: Fire Emblem Warriors and Paper Mario: The Origami King.
- Xenoblade Chronicles for the Wii, Demon's Souls for the PlayStation 5, and Sonic CD for the Sega CD.

### Fixes

- Fixed: saves of other Ubisoft Connect games were listed as Avatar: Frontiers of Pandora. Far Cry 3, 5, 6, New Dawn and Primal, and Assassin's Creed Valhalla, Mirage and Shadows are listed by name now, and saves of any other Ubisoft game have an entry of their own.
- Values with no known limit can be set as high as the save can hold, on every game screen, and hovering over one says so. Many of the remaining limits are closer to what the games themselves allow.
- CyberMage: Darklight Awakening: ammunition can be changed, up to the most the save itself allows.
- Fixed: a Tomb Raider II save from the PlayStation didn't open any more after every level and weapon was switched off.
- Fixed: the save folders of The Grinch 2: Saving Christmas and The Grinch: Christmas Adventures.
- Fixed: the items in Laura Bow in The Dagger of Amon Ra were missing, so nothing in the save could be changed.
- Batman: Arkham Asylum and Dead Rising 2: saves from the Games for Windows Live versions open for viewing. Windows locks them to the player's account, so they can't be saved again.
- Fixed: Jurassic World Evolution saves with a lot of island money opened on the screen of the second game. The money of every island can be changed now, the Tacaño Research Facility and Muerta East included.
- Fixed: some screens in other languages showed a title that had been translated twice, such as "In Besitz" for "Held" in German.
- More labels are translated, in all 12 languages.
- Fixed: a Max button is no longer offered for values that are only shown.
- Fixed: tables wider than the window ran past the edge of their panel. They scroll sideways inside it now.
- Wide windows show the values of about 20 more games in columns instead of one long list.
- Large numbers with decimals are written with separators, and the preset list starts with the presets that fit the open save.
- Fixed: Dark Souls III arrows and bolts you carry and also store share one entry in the save. Picking another kind for one of them changed both.
- Fixed: a Cossacks: European Wars save with every store emptied couldn't be opened again.
- Fixed: Kurukuru Kururin showed every value twice. Mario Golf: Advance Tour, Mario Tennis: Power Tour and Dead to Rights say which character or slot a value belongs to.
- Names the save writes as one word are spelled out, such as "Full House" for the hands of a Balatro profile and "First Aid Kit" in Zombotron. Very large numbers, such as those of Tap Tap Infinity, are shortened to fit.
- Long tables and lists scroll and edit smoothly. A Pro Evolution Soccer 6, Madden NFL or NBA 2K roster with thousands of players could take seconds to answer a click, as could the equipment of an Elden Ring character who owns everything.
- The tabs of one save slot are next to each other in about 75 console games. Some had the first tab of every slot, then the second.
- The same value has the same name everywhere, such as "Max health", "Play time" and "Armor".

## 1.2.0

> Over a thousand more games

### More saves open, and fixes

- Deus Ex: Human Revolution has its own screen now (Praxis points and experience).
- Need for Speed: Underground 2 saves from the PlayStation 2 now open too (career money).
- Heroes of Might and Magic II: saves of the original game and its expansion open too (.GM1, .GMC, .GX1, .GXC).
- Terraria: characters saved by version 1.3.0 open on the game screen too.
- Kingdom Hearts III: decrypted PlayStation 4 saves from before version 1.09 open too, with munny, level, experience, HP and MP.
- Resident Evil 2: saves of the Nintendo 64 version open too, one slot at a time.
- Shin Megami Tensei: Lucifer's Call also opens saves of the Japanese Nocturne Maniax.
- Duke Nukem 3D: saves of version 1.3 open, those of Life's a Beach and Duke It Out in D.C. included.
- Redneck Rampage: Rides Again saves open.
- Need for Speed: Underground 2 (career money), Sonic Adventure DX and Worms 3D saves from the GameCube now open too.
- Fixed: Grand Theft Auto 2 showed lives as the multiplier and the multiplier as lives.
- Resident Evil 2, Resident Evil 3: Nemesis, The Simpsons: Hit & Run and SpongeBob SquarePants: Battle for Bikini Bottom also open GameCube saves (.gci).
- Dynasty Warriors 8: Xtreme Legends: saves of another PC release open too.
- Dynasty Warriors 8: Xtreme Legends: decrypted PS Vita saves open too.
- Saints Row: The Third: Switch saves open too.
- Saints Row (2022): decrypted PS4 saves open too.
- Gabriel Knight: Sins of the Fathers: saves of the first 1993 release open too.
- Quake II RTX saves open in the Quake II screen.
- Eye of the Beholder saves open after the party has been put in another order.
- Hexen: saves of the first release open too.
- The Legend of Kyrandia: Book One: the DOS game's own saves open too, with the inventory to edit.
- Jagged Alliance 2: Unfinished Business saves open too.
- .hack: saves with more than 9,999,999 GP open too.
- Resident Evil Code: Veronica X: the Dreamcast version's saves open too.
- In Stars and Time is in the game list, and its weapons and armor show by name even without the game's folder.
- Doom II: saves of The Ultimate Doom, Final Doom and the Master Levels made with Doom Legacy open and edit.
- Borderlands 3 and Tiny Tina's Wonderlands: PlayStation 4 saves open and edit.
- Bug Fables: Switch and Xbox saves open and edit.
- Dragon Age: Inquisition: PlayStation 4 saves open and edit.
- Dragon Ball Xenoverse 2: decrypted PlayStation 4 saves open and edit.
- Red Dead Redemption 2: PlayStation 4 saves open and edit.
- Resident Evil 0 and Resident Evil HD Remaster: Switch saves open and edit.
- Resident Evil 5 and 6: PlayStation 4 saves open and edit.
- SpongeBob: Battle for Bikini Bottom Rehydrated: a save with no socks yet opens on the game's screen.
- Grand Theft Auto V: story saves made after the August 2024 update, and those of the Enhanced version, open.
- The Witcher 3: saves of a new character, with no skill point spent yet, open.
- Kingdom Come: Deliverance II: saves from recent patches show Henry's money and items.
- Cyberpunk 2077: saves from before patch 1.6 open, and those from PlayStation 4.
- Batman: Arkham Knight: saves from the game's first versions open.
- Assassin's Creed IV Black Flag, Rogue, Unity, Syndicate and Liberation HD: saves without the Ubisoft Connect wrapper open. Such saves of the original Assassin's Creed III open on the Remastered screen.
- Terraria: characters and worlds from 1.3.5 open, tModLoader's included, with the items, walls and stack sizes of that version.
- Saints Row IV: saves of the original 2013 release open.
- Pillars of Eternity II: Deadfire: saves from early patches open.
- FTL: Faster Than Light: runs saved by the older format open.
- Borderlands Game of the Year Enhanced: saves open, from PC and PlayStation 4. Borderlands 2: saves from PlayStation Vita open.
- Remnant 2 has its own screens: traits, materials, consumables and gear levels of every character, and what your campaign and adventure rolled.
- Jurassic World Evolution 2: the money of every park and the genomes can be edited.
- Like a Dragon: Infinite Wealth and Pirate Yakuza in Hawaii have their own screen: money, party levels and bonds, Sujimon, the ship and the minigame records.
- Ready or Not: a screen for the officers of commander mode. A file with the game's checksum in it can only be viewed.
- Barotrauma: a screen for the players of a multiplayer campaign and what they carry.
- Don't Starve Together: the world file opens with its season and every chest.
- Medieval Dynasty (co-op versions): season, year and technology points.
- Saves of some games opened on another game's screen: Middle-earth: Shadow of Mordor on Sekiro's, Dragon Ball Z: Budokai Tenkaichi 3 on Budokai Tenkaichi 2's, Call of Duty: Black Ops Cold War on FTL's, and long lists in JSON files on Touhou Luna Nights'. They no longer do.
- DOOM: saves of versions 1.1 and 1.2 open with their screen.
- Mount & Blade: With Fire & Sword: saves with companions in the party open.
- Pokémon Diamond, Pearl, Platinum, HeartGold and SoulSilver: a save file that was written only once opens.
- Hyperdimension Neptunia Re;Birth2: credits go up to 99,999,999.
- Dynasty Warriors 7: saves of the 2012 Japanese PC release open with the same screen.
- Abiotic Factor: saves open again, including ones whose world data carries its own version and size.
- Aliens: Fireteam Elite: saves from the latest version open.
- Dark Souls: Prepare to Die Edition: more saves open, including maxed characters and names with a trailing tab.
- Final Fantasy IX: saves made with the Memoria mod open, with gil, items and each character's stats.
- Kena: Bridge of Spirits: saves from the first release open.
- Mad Max: saves from the first release open.
- Max Payne: saves from the secret finale open.
- Ori and the Blind Forest: saves from the first release open.
- Quarantine Zone: The Last Check: saves from the Miami map open.
- Remnant: From the Ashes: the profile of a new character opens.
- Terminator: Resistance: saves from the Annihilation Line expansion open.
- The Alters: saves from the newer game version open.
- The Witcher 2: saves without the outer container open.
- Tomb Raider (2013): saves from the Mac version open.
- Torchlight: saves with named town portals or shrines open.
- Trails in the Sky, SC and the 3rd: saves from the Chinese releases open, as do early SC saves.
- Xenonauts: Community Edition saves open.
- Jak and Daxter, Jak II, Jak 3 and Sly Cooper and the Thievius Raccoonus: PS Vita saves open too.
- Trails from Zero: Switch saves open too.
- Skies of Arcadia and Skies of Arcadia Legends: unused placeholder entries are no longer listed.
- A few translated labels for slots and ranking places are fixed.

### New games

- New games: 22 more Nancy Drew games, from The Final Scene to Sea of Darkness (solved puzzles; money, tasks and phone where the game has them).
- New game screens: Quake II (2023), The Henry Stickmin Collection (achievements and bios), Risk of Rain and Kingdom Rush's slot.data saves.
- New games: Crash Bandicoot 4: It's About Time (lives, skins, and the gems and relics of every level), Until Dawn (2024) (clues and collectibles), Outcast: A New Beginning (helidium, weapon modules, skills and health) and Troubleshooter: Abandoned Children (money).
- New games: America's 10 Most Wanted, Assassin's Creed II, FlatOut, Little Big Adventure, Mad Trax, Neon Inferno, Prison Simulator, The Journeyman Project and Wizardry: Crusaders of the Dark Savant (with Wizardry Gold).
- New games: Airline Tycoon First Class, Army of Two (PlayStation 3), Call of Cthulhu: The Wasted Land, City Car Driving 2.0, Conspiracy: Weapons of Mass Destruction, Constantine, Creepy Tale, Dinner With an Owl, Dragon Quest VI (Nintendo DS), Grand Theft Auto: London 1969, Hidden & Dangerous 2 (with Sabre Squadron), Hidden Paws, Mayhem Brawler, NASCAR Heat 3, Outlast, Theos: Cities of Myth and V.I.P.
- New games: 10 Million Pixels, A Juggler's Tale, BIOS, Bright Memory, Cloud Cutter, DC's Justice League: Cosmic Chaos, Deer Hunter: Reloaded, Doors: Paradox, Frontline Zed, Gemini: Heroes Reborn, Hoa, Lego Builder's Journey, Metal Garden, REZ PLZ, Serial Cleaner, Slotbound and The Long Return.
- New game screens for Antonball Deluxe, Astrea, Clickpocalypse II, Dressmaker, Dustland Delivery, EverSiege, Godzilla: Destroy All Monsters Melee Remastered, Hoop Land, Ikenfell, Invokyr, Pokémon Gamma Emerald, Sonic Project '06, theHunter: Primal, Tidy Up Together and Tunnet, and Bounty of One's gold nuggets.
- New Switch games: Fire Emblem: Three Houses, Hyrule Warriors: Age of Calamity, The Legend of Zelda: Echoes of Wisdom, Super Mario RPG, Super Mario 3D World (Wii U saves too), Super Mario Party, Mario + Rabbids Kingdom Battle and Sparks of Hope, Pikmin 4, Unicorn Overlord, and Mario Kart World on the Switch 2.
- New 3DS games: A Link Between Worlds, Tri Force Heroes, Metroid: Samus Returns and Mario & Luigi: Superstar Saga + Bowser's Minions.
- New Game Boy Advance and DS games: Metroid Fusion, Metroid: Zero Mission, Animal Crossing: Wild World and Dragon Quest IX.
- New Switch and Wii U games: Bayonetta 2, Captain Toad: Treasure Tracker (also 3DS), Pikmin 3, Yoshi's Crafted World and Yoshi's Woolly World (also 3DS).
- New GameCube and PlayStation 2 games: Pikmin 2, Star Fox Adventures, Viewtiful Joe, God Hand, Namco x Capcom and Driver: Parallel Lines.
- New Dreamcast games: Gauntlet Legends and Power Stone 2.
- New games for older Nintendo consoles: Super Mario World, Mischief Makers, Final Fantasy Tactics Advance, Mega Man Zero 1 to 4 and Mario Kart DS.
- New Wii U game: Splatoon.
- New PlayStation 2 games: Jak and Daxter: The Precursor Legacy, Jak II and Jak 3.
- New games: Death's Gambit, GRIS, Hunting Unlimited 2011, Jaws Unleashed, Mad Riders, Magicka, Mega Man X8, Ninja Gaiden 4, One Piece: Unlimited World Red, River City Ransom: Underground, Sanguo Lizhi Zhuan 2, Sudden Strike 4, The Admin, The Walking Dead: Survival Instinct, The Wild Eight, Thea: The Awakening, Virtual City, Warhammer 40,000: Deathwatch and Xin Shenqi Chuanshuo 3.
- New games: Ys: Memories of Celceta, Dynasty Warriors 6, Warriors Orochi Z, Devil May Cry 2 in the HD Collection, Battle Brothers, Krater, Taikou Risshiden V, Heroes of the Three Kingdoms 3, Sword and Fairy 4, Sword and Fairy 5 Prequel, Xuan-Yuan Sword V and The Clouds Faraway, Fantasy Sango 5, GuJian, Blade & Sword 1 and 2. Money, levels, health and more, listed for each game in GAMES.md.
- New games: Might & Magic Heroes VII, Dungeon Defenders, the rosters of NBA 2K9, 2K10, 2K12 and 2K13, Divinity II: Ego Draconis, Brothers in Arms: Hell's Highway, Romance of the Three Kingdoms XII, Sword and Fairy 3, Xuan-Yuan Sword 4, Wind Fantasy 3, and Heroes of Jin Yong with the Jinshu Hongyan Lu mod.
- New games: Star Wars: X-Wing, Monster Bash, Warcraft: Orcs & Humans, Frontier: Elite II, Tyrian, Dune (1992), Shenmue I, Shenmue II, Charlie Murder, Turok: Dinosaur Hunter, Strider (2014), Contrast, Q.U.B.E: Director's Cut, Tap Tap Infinity, Backrooms Break, Junkster, Redfall, Chaos Domain, The First Tree, Black The Fall, Super Smash Flash, Icewind Dale II, Realms of Arkania: Blade of Destiny, Realms of Arkania: Star Trail, Realms of Arkania: Shadows over Riva, FATE, Chinese Paladin: Sword and Fairy (new edition), Stonekeep, Serpent's Gaze, Quest for Glory I: So You Want to Be a Hero, Command & Conquer: Tiberian Sun, Journey, Wonderland Adventures.
- New games: Thimbleweed Park (every saved value by name), Heavenly Bodies (missions, challenges, collectables and statistics) and Bad Piggies (stars, scores, parts and sandboxes).
- 007 First Light (instinct, gadget supplies and difficulty at the last checkpoint).
- 1080° Snowboarding (N64, emulator saves) (match race progress, courses, tricks, and the best times, scores and contest results).
- 3-D Ultra Pinball: Creep Night (score and continues).
- 30-in-1 Game Collection: Vol. 2 for the Switch (stars and favorites).
- 99Vidas for the Switch (XP, characters and their upgrades, stages, lives and continues).
- A.O.T.: Wings of Freedom for the PS Vita (funds and items).
- Abiotic Factor (money, hunger, thirst and the other needs, health, the experience of each skill and item stacks).
- Absolum (Crystals, Primordial Seeds, Imbued Fruits and Radiance level).
- Abuse (health and ammo).
- Abyss Odyssey (money, experience and skill points).
- Abyssus (soul fragments and difficulty points).
- Ace Combat 2 for the PlayStation (money and the aircraft owned in every slot).
- Ace Combat 8: Wings of Theve (MRP, score and aircraft set slots).
- Ace Combat Zero for the PlayStation 2 (money, aircraft and special weapons).
- Activision Anthology for the PlayStation 2 (game modes, commercials, and patches).
- Adam's Venture: Origins (the levels you can play).
- Advance Wars 2: Black Hole Rising for the Game Boy Advance (coins and points).
- The Adventures of Sir Kicksalot (every skill's rank).
- Aeon Flux for the PlayStation 2 (health and data capsules).
- Age of Empires and The Rise of Rome (food, wood, stone and gold of every player).
- Age of Mythology and The Titans (food, wood, gold and favor of every player).
- AGON: The Lost Sword of Toledo (the state of the story).
- AGON: The Mysterious Codex (the state of the story).
- Aidyn Chronicles: The First Mage (N64, emulator saves) (gold, materials, potions and scrolls, and every character's attributes, skills and experience to spend).
- AirForce Delta for the Dreamcast (money).
- Albacete Warrior (health, shields, healing items and score).
- Albert Odyssey: Legend of Eldean (Saturn) (the HP, MP and experience of the party).
- Alien Hallway (the money of each profile).
- Alien Hallway 2 (your money).
- Aliens versus Predator (health, armor, weapons with their ammo, and the saves left in the level).
- Aliens versus Predator 2 (health, armor and ammo).
- Aliens versus Predator 2: Primal Hunt (health, armor and ammo).
- All Hands on Deck (coins).
- Alone in the Dark (1992) (health, lamp oil and ammunition).
- Alone in the Dark 2 (health).
- Alone in the Dark 3 (health and ammunition).
- Alter Echo for the PlayStation 2 (plasm and abilities).
- Alundra for the PlayStation (money, life and magic, gear).
- Amber's Blood: A Carol Reed Mystery (items and the state of the story).
- And Then There Were None (the state of the story).
- Animal Crossing (GameCube) (each player's Bells, savings, loan and pockets, and how much every villager likes them).
- Animal Well (health, equipment, eggs, bunnies and figurines).
- Anomalous Coffee Machine 2 (coins, health and drinks).
- Antioma (health and coins).
- Ape Escape 2 (PlayStation 2) (lives, cookies, coins, and the comics, tracks, movies, pictures and photos that are unlocked).
- Ape Escape for the PlayStation (lives, gold triangles and finished levels).
- Aporia: Beyond the Valley (the energy of the vial).
- Aragami (the results of every level, skills, scrolls and statistics).
- Arc the Lad for the PlayStation (every character's level, experience, HP, MP and stats, items and artifacts).
- ArcaniA: Gothic 4 (experience and the size of every stack you carry; Fall of Setarrif saves open too).
- Armed Forces Corp. (health and ammo).
- Armored Core (PlayStation) (credits).
- Armored Core 2 (PlayStation 2) (credits, arena rank, and sorties and arena victories).
- Armored Core 2: Another Age (PlayStation 2) (credits and sorties).
- ARMORED CORE VI FIRES OF RUBICON (COAM, loghunt points and mission ranks).
- Armored Core: Master of Arena (PlayStation) (credits).
- Armored Core: Project Phantasma for the PlayStation (credits).
- Army of Ruin (the money of every save slot).
- Army of Two: The 40th Day for the PlayStation 3 (money).
- Army Ranger: Mogadishu (health and ammo).
- Art of Murder: FBI Confidential (items and the state of the story).
- Asterix & Obelix XXL 2 (helmets, figurines and postcards).
- Astro Looter: Survivor (gold and experience).
- Atelier Ayesha Plus for the PS Vita (Cole, and each character's experience, stats and friendship).
- Atelier Escha & Logy Plus for the PS Vita (Cole).
- Atelier Meruru for the PS Vita and PlayStation 4 (Cole, and each character's experience, stats and friendship).
- Atelier Rorona for the PS Vita and PlayStation 4 (Cole, and each character's experience and stats).
- Atelier Totori for the PS Vita and PlayStation 4 (Cole, and each character's experience, stats and friendship).
- Auryn Quest (points and unlocked levels).
- Azure Dreams (PlayStation) (money).
- The Baby in Yellow (chapters and skins to unlock).
- Bakugan Battle Brawlers (DS, emulator saves) (money).
- Ballance (open levels).
- Baten Kaitos I & II HD Remaster (money and the level, HP and stats of all six characters of the first game).
- Baten Kaitos Origins (GameCube) (the party's TP and the experience of every character).
- Baten Kaitos: Eternal Wings and the Lost Ocean (GameCube) (money and the level, HP and stats of all six characters).
- Batman: Arkham Origins (experience, level and difficulty).
- Batman: The Telltale Series (what happened in each episode).
- Battle Chasers: Nightwar for the Switch (gold).
- Battlefleet Gothic: Armada (renown and the admiral's level and experience).
- Battlestar Galactica for the PlayStation 2 (extras, cheats and unlockables).
- Battlestations: Pacific (difficulty, and the best score of every mission).
- Battlestrike: Shadow of Stalingrad (health and ammo).
- Battletoads (difficulty and the score, grade and time of each level).
- Beat Down: Fists of Vengeance for the PlayStation 2 (money, level and experience, items).
- Behind the Frame: The Finest Scenery (colors found and chapters finished).
- Beltion: Beyond Ritual (gold, experience, health and stamina).
- Between the Stars (credits).
- Beyond Good & Evil (GameCube) (units).
- Bio Menace (lives, gems and score).
- Bionic Bay (unlocked levels, checkpoints and deaths).
- The Black Cauldron (score and everything Taran carries).
- Black Circle: A Carol Reed Mystery (items and the state of the story).
- Black for the PlayStation 2 (unlocked missions, kills and headshots).
- Bladestorm: Nightmare (money and skill points).
- Blake Stone: Aliens of Gold (lives, health, ammo and weapons).
- Blasphemous 2 (Tears of Atonement and Marks of Martyrdom).
- Blast Corps (N64, emulator saves) (money, the medal of every level, vehicles and rescued scientists).
- BlazBlue: Centralfiction (money).
- Blood Knights (gold).
- Blood Omen 2 (health and the weapon in hand).
- Blood West (health, stamina and the stacks in the bag).
- Bloodhound (health, armor, demon energy and ammo).
- BloodNet (money).
- Bloodstained: Ritual of the Night (coins, health and magic, the rank and grade of every shard, and the bag, with weapons, armor, food and materials to add).
- Blue Dragon: Awakened Shadow (DS) (gold).
- Blue Madonna: A Carol Reed Mystery (items and the state of the story).
- Blue Stinger for the Dreamcast (money).
- Blur (fans and career events).
- Boktai 2: Solar Boy Django for the Game Boy Advance (Soll, stats and experience).
- Boktai: The Sun Is in Your Hand for the Game Boy Advance (life, grenades and items).
- Bomb Rush Cyberfunk (reputation in each area, unlocked characters and locked abilities).
- Bookworm Adventures (health, unlocked extras and play statistics).
- Brain Lord for the Super Nintendo (gold).
- Breath of Fire (SNES) (gold and every character's level, HP and AP).
- Breath of Fire for the Game Boy Advance (gold, level, HP and AP).
- Breath of Fire II for the Game Boy Advance (money, experience, HP, AP and stats).
- Breath of Fire II for the SNES (money, and each character's experience, HP, AP and stats).
- Breath of Fire IV for the PlayStation (Zenny, each character's level, experience, HP, AP and stats, and the items, weapons, armor and accessories in the bag).
- Breath of Fire: Dragon Quarter (PlayStation 2) (zenny, party experience, the D-Counter, and the level and stats of every character).
- Breathedge (health, oxygen, hunger, thirst, battery and temperature).
- Bubble Bobble 4 Friends (skill levels and the progress of each area).
- Bugs Bunny & Taz: Time Busters for the PlayStation (carrots, and the gears, Acme boxes, boss tokens and characters of every level).
- Bujingai: The Forsaken City (PlayStation 2) (the level of Lau Wong's swords, health, spells and defense).
- Burnout 3: Takedown for the PlayStation 2 (points, medals and races with each car).
- Burnout Dominator for the PlayStation 2 (points and medals).
- Burnout Revenge for the PlayStation 2 (rank and completion).
- Bus World (driver level and experience).
- C-12: Final Resistance for the PlayStation (health, shield and the ammo of every weapon).
- Cabela's Big Game Hunter for the PlayStation 2 (money, hunting areas, and options).
- Caesar II (money).
- Call of Cthulhu (2018) (the seven skills).
- The Callisto Protocol (credits and ammunition).
- Can 'Em All (money, upgrade points and the day).
- Carmageddon II: Carpocalypse Now (credits and upgrades of every saved game).
- Castles II: Siege and Conquest (food, timber, iron, gold, relations and difficulty).
- Castlevania: Belmont's Curse (level, experience, health and mana fragments and the attack and defence upgrades).
- Castlevania: Legacy of Darkness for the Nintendo 64 (health, gold, red jewels and healing items in every slot).
- Cave Story 3D for the 3DS (health, Whimsical Stars and weapons).
- Caveblazers (Switch) (progress, and the arena's tokens, level and packs).
- CelSector (ammo reserves).
- Champions of Krynn for the Amiga (experience, Hit Points, abilities and money).
- Champions of Norrath for the PlayStation 2 (gold, attribute points, strength, intelligence, dexterity and stamina, health and mana).
- Chibi-Robo! (GameCube) (money, Happy Points, and battery).
- Children of Mana (DS, emulator saves) (money and recovery items).
- Chrono Ark (time money and the gold kept between runs).
- Claire de Lune (chapter progress).
- Clive Barker's Hellraiser: Revival (health and max health).
- CloverPit (clover tickets, spins, interest rate and run counts).
- Clutch (money).
- Code Geass: Hangyaku no Lelouch (DS, emulator saves) (each character's HP and experience).
- Code of Honor 2: Conspiracy Island (health and ammo).
- Code Vein (Haze, level and items).
- Codename: Iceman (score and carried items).
- Cold Case Files (the state of the story).
- Collapse (health and ammo).
- Collapse: The Rage (health and ammo).
- Colony Ship (your character's level and experience).
- Command & Conquer: Generals (the general's experience and the difficulty).
- Commander Keen 4: Secret of the Oracle (lives, ammo, score, wet suit and finished levels).
- Commander Keen: Invasion of the Vorticons (lives, ammo, score, ship parts and finished levels).
- Company of Heroes (squad veterancy).
- CONSCRIPT (health, cigarettes, scrap, ink and the bag).
- Contract J.A.C.K. (health, armor and ammo).
- CONTROL Resonant (Source, upgrade points and materials).
- Cooking Academy 2: World Cuisine (score, and the score and grade of every recipe).
- Cool Boarders 2001 (PlayStation 2) (the speed, jumping, strength and stamina of every rider).
- Covert Ops: Nuclear Dawn for the PlayStation (health, and the items carried and in the item box).
- Cozy Grove for the Switch (coins, and how many of each thing the backpack and storage hold).
- Crab Champions (keys, account level and the attempts, wins and streaks of each difficulty).
- Cralon (gold, health, courage, level and experience).
- Crash Bandicoot 2: Cortex Strikes Back (PlayStation) (the lives, crystals and gems of each slot).
- Crash Bandicoot: The Wrath of Cortex for the PlayStation 2 (lives, fruit, crystals, gems and relics).
- Crash Bandicoot: Warped for the PlayStation (lives, super powers and crystals).
- Crash Tag Team Racing for the PlayStation 2 (coins and Power Crystals).
- Crashday (cash and respect points).
- Croc's World 3 (Switch) (finished levels).
- Crossy Road (coins and high score).
- Cruis'n Blast for the Switch (cash and nitro of each player, the experience of every car, the cars you own and the keys found on each track).
- CRYSTAR for the PlayStation 4 (essence, the level, experience and stats of all four fighters, materials and food).
- CTU: Marine Sharpshooter (health and ammo).
- Curse of the Azure Bonds for the Amiga (experience, Hit Points, abilities and money).
- Curse of the Catacombs (health, bolts, nukes, potions and keys).
- Custom Robo Arena (DS, emulator saves) (money and stars).
- CyberMage: Darklight Awakening (ammunition, medicine and armor plates).
- Daemon X Machina: Titanic Scion (money, element release points, mercenary rank points and the counts of materials, attachments, healing, camp and trap items).
- Dance Dance Revolution SuperNOVA (PlayStation 2) (the shop points).
- A Dance of Fire and Ice (your tries on the first worlds).
- Danganronpa V3: Killing Harmony (Monocoins, casino coins and level).
- Danganronpa: Trigger Happy Havoc (the Monocoins of each slot).
- Dark Cloud 2 for the PlayStation 2 (gilda and level and stats of the equipped weapons).
- The Dark Queen of Krynn for the Amiga (experience, Hit Points, abilities, gems and jewelry).
- Dark Souls II, the original release (DARKSII0000.sl2) (the same screen as Scholar of the First Sin).
- The Darkest Tales (experience, skills and unlocks).
- The Darkness II (essence and relics).
- Darksiders II: Deathinitive Edition for the Switch (gilt, health and wrath potions, and the points in every skill Death has learned, for every slot).
- Dave Mirra Freestyle BMX (riders, levels, styles and bikes unlocked and best scores).
- Davyria: Heroes of Eternity (Ungraved) (your gold).
- Dead to Rights for the PlayStation 2 and GameCube (chapters, movies and minigames).
- Def Jam Vendetta for the PlayStation 2 (money, unlocked fighters and stages).
- Def Jam: Fight for NY for the PlayStation 2 (money and development points).
- Demon Slayer: The Hinokami Chronicles 2 (your Kimetsu Points).
- Demon Slayer: The Hinokami Chronicles, PlayStation and Switch saves (Kimetsu Points and items).
- Demon's Tier+ (Switch) (dragon coins, keys, ropes and potions).
- Descent (energy, shields, lives, weapons and missiles).
- Descent II (energy, shields, lives, weapons and missiles).
- Desperados III (ammunition each hero carries).
- Desperados: Wanted Dead or Alive (level reached).
- Destination: Treasure Island (puzzles and items).
- Detroit: Become Human (relationships, story events, bonus points and the Extras menu).
- Deus Ex: The Conspiracy for the PlayStation 2 (credits, skill points and bioelectric energy).
- Devastation (ammo).
- Devil Kings for the PlayStation 2 (levels, experience and weapons of the characters, items and unlocks; Sengoku Basara saves too).
- Devil Summoner: Raidou Kuzunoha vs. the Soulless Army for the PlayStation 2 (Raidou's HP and MAG, and the HP and MP of his demons).
- Diablo III for the Switch and PlayStation 4 (gold, Blood Shards, crafting materials and Greater Rift Keystones, apart for normal, Hardcore and seasonal heroes).
- Die Hard: Nakatomi Plaza (health and ammo).
- Digimon Rumble Arena 2 for the PlayStation 2 (characters and arenas).
- Digimon Story: Cyber Sleuth for the PS Vita (yen, party memory, the ABI, CAM and personality of the party's Digimon, and the items you own).
- Digimon World Dawn and Dusk (DS, emulator saves) (money and each character's HP, MP and stats).
- Digimon World DS (DS, emulator saves) (money and each character's HP, MP and stats).
- Digital Devil Saga 2 for the PlayStation 2 (Macca, the party's HP, MP and stats, items, and ammo).
- Digital Devil Saga for the PlayStation 2 (Macca, the party's HP, MP and stats, items, and ammo).
- Diner Dash (open shifts and stars of every restaurant).
- Dino Crisis 2 for the PlayStation (health, extinction points, ammo and items).
- Dinosaur King (DS, emulator saves) (money).
- Disgaea 1 Complete for the Switch (each character's level, experience, current HP and SP, the eight stats and mana).
- Disgaea 5 Complete (every character's level, experience, stats, mana and aptitudes).
- Disney Epic Mickey for the Wii (e-tickets, health, paint, thinner and sketches).
- Dog Man: Bark in Action (yarn).
- Donkey Kong Country Returns 3D for the Nintendo 3DS (bananas, Banana Coins and red balloons).
- Donkey Kong Land for the Game Boy (the open levels, the level you are on, the boulders cleared and the play time of every slot).
- Donkey Konga (GameCube) (coins).
- Donkey Konga 2 for the GameCube (coins).
- Donkey Konga 3 for the GameCube (coins).
- Doom 3: BFG Edition (armor, ammo and weapons).
- Door Kickers 2 (the experience and missions won of every trooper).
- Doraemon Story of Seasons for the PlayStation 4 (money, stamina, the date, the things in the bag, and the affection and stress of your animals).
- Doraemon: The Revenge of Giga Zombie (NES) (gold and every character's level and HP).
- Dragon Ball Z: Budokai Tenkaichi 3 (PlayStation 2) (zeni, characters and stages).
- Dragon Quest Builders for the Switch (the builder's HP, attack and defence, and how many of each thing the bag and the chest hold).
- Dragon Quest Heroes: Rocket Slime (DS, emulator saves) (gold, the tank's HP and its upgrades).
- Dragon Quest IV for the NES (gold, and each character's level, experience, HP and MP).
- Dragon Quest IV: Chapters of the Chosen (DS) (every character's level, HP and MP).
- Dragon Quest V for the Nintendo DS (gold, casino tokens, stats and items in the bag).
- Dragon Quest VII for the Nintendo 3DS (gold, the bank, casino tokens, mini medals, and the level, experience and stats of all six characters).
- Dragon Quest XI (3DS, decrypted saves) (gold, casino tokens, Mini Medals, and every character's level, experience, HP, MP and skill points).
- Dragon Star Varnir for the PlayStation 4 (gold, madness, every character's experience and Factor Points, the bonds, and the growth, fullness and madness of the little sisters).
- Dragon View for the Super Nintendo (Jade, fruit, scales and found items).
- Dragon Warrior (NES) (gold, experience, HP, MP, herbs, keys, items and equipment).
- Dragon Warrior II (NES) (every character's level, HP, MP, stats and items).
- DreadOut 2 (the ghosts you have met, the chapter and the key items you hold).
- Driv3r (cheats and unlocks).
- Drone Tactics (DS, emulator saves) (ore and each unit's experience).
- Ducati World for the Dreamcast (credits).
- Duke Nukem (1991) (health, firepower and items).
- Duke Nukem 64 for the Nintendo 64 (health, armor, ammo, weapons and equipment).
- Dumpster Gang (the garbage money, from `GarbageCurrency_i.sav`).
- Dungeon Keeper, with Deeper Dungeons (gold, and the rooms, spells, traps and doors you can use).
- Dungeon Master for the Amiga and Atari ST (health, food, statistics and skills of the champions).
- Dungeonbound (each hero's level, experience, gold, skill points and dungeon points).
- Dungeons 2 (the gold on each tile of the dungeon).
- Dungeons 4 (the gold, evilness and mana in store).
- Dungeons of Hinterberg (your Hinterbucks).
- Dynasty Warriors 3: Xtreme Legends for the PlayStation 2 (items).
- Dynasty Warriors 4 for the PlayStation 2 (every officer's stats and weapon experience).
- Dynasty Warriors 4: Xtreme Legends for the PlayStation 2 (every officer's stats and points, weapon experience, items, gold, bodyguard points).
- Dynasty Warriors 5 for the PlayStation 2 (every officer's stats and points, items).
- Dynasty Warriors 5: Empires for the PlayStation 2 (items and stats of the officers you created).
- Dynasty Warriors 5: Xtreme Legends for the PlayStation 2 (every officer's stats and points, items).
- EarthBound (SNES) (money, the bank and every character's level, HP, PP and stats).
- EarthBound Beginnings for the NES (money, the bank, and each character's level, experience, HP, PP and stats).
- East Side Story: A Carol Reed Mystery (items and the state of the story).
- El Matador (ammo).
- An Elder Scrolls Legend: Battlespire (attributes).
- Element Space (the four faction values).
- Elemental Gimmick Gear (Dreamcast) (Gabaro, EP, attack and defense).
- Elite Forces: Navy SEALs (health and ammo).
- Elite Forces: Navy SEALs - Weapons of Mass Destruction (health and ammo).
- Emergency 3 and 4 (mission scores).
- Emergency 5 (the score of a saved mission, also for Emergency 2016, 2017 and 20).
- ENDER MAGNOLIA: Bloom in the Mist (level, money, rare currency and upgrade points).
- Endling: Extinction is Forever (how hungry the cubs are, and the results).
- Everwind (character level, item counts and gear levels).
- Evil Under the Sun (the state of the story).
- Evolution 2: Far Off Promise (Dreamcast) (the party's money, and HP, FP and TP of four characters).
- Evolution: The World of Sacred Device (Dreamcast) (the party's money).
- Extermination for the PlayStation 2 (health, ammunition, weapon parts, items and documents).
- Eye of the Beholder II: The Legend of Darkmoon (hit points, food, level, experience, attributes and alignment of every character).
- F-Zero: Maximum Velocity for the Game Boy Advance (machines, classes, cleared circuits and options).
- Fantasy General (the experience of every unit).
- Fast Food Simulator (money, level, experience and the day).
- FAST Racing NEO on Wii U (vehicles, leagues and the jukebox).
- FAST RMX (vehicles, cups and online points).
- Fatal Frame II: Crimson Butterfly (PlayStation 2) (the notebooks, old books, photos and maps found).
- Fatal Frame III: The Tormented for the PlayStation 2 (points, films, healing items and which files you have found).
- FEDA: The Emblem of Justice for the Super Nintendo (each character's experience).
- FIFA Street (GameCube) (SB Points and reputation).
- Fight Night Round 3 for the PlayStation 2 (cash).
- Fight of Gods (skins).
- Final Fantasy Crystal Chronicles for the GameCube (gil, artifacts, materials, food and designs).
- Final Fantasy Explorers (gil, crystal points, items, atmaliths and materials).
- Final Fantasy I & II: Dawn of Souls for the GBA (gil and stats).
- Final Fantasy IV (DS, emulator saves) (money and each character's level, experience, HP, MP and stats).
- Final Fantasy IV Advance for the GBA (gil and HP and MP).
- Final Fantasy IV for the Super Nintendo (gil, experience, HP, MP and stats).
- The Final Fantasy Legend for the Game Boy (GP, and each character's HP and stats).
- Final Fantasy Legend II for the Game Boy (GP, and each character's HP and stats).
- Final Fantasy Legend III for the Game Boy (GP, and each character's level, HP, MP and stats).
- Final Fantasy Tactics A2: Grimoire of the Rift for the Nintendo DS (gil, clan points, the clan's talents, every unit's level and stats, equipment).
- Final Fantasy V Advance for the Game Boy Advance (gil, level, experience, HP, MP and items).
- Final Fantasy VI Advance for the Game Boy Advance (gil, level, experience, HP and MP).
- Final Fantasy: The 4 Heroes of Light for the Nintendo DS (gil, gems and each hero's HP, experience, AP and stats).
- Fire Emblem: The Binding Blade for the Game Boy Advance (money, every unit's level and stats, weapon ranks, equipment and the convoy).
- Fire Emblem: The Sacred Stones for the Game Boy Advance (money, every unit's level and stats, weapon ranks, equipment, the convoy).
- Five Nights at Freddy's: Help Wanted 2 (coins).
- FlatOut 4: Total Insanity (credits, event medals, cars and upgrades and challenge scores).
- Forgive Me Father 2 (ammo, the flashlight, and the abilities and perks of the Dark Tome).
- Freshly-Picked: Tingle's Rosy Rupeeland (DS, emulator saves) (rupees).
- From the Abyss for the Nintendo DS (Lufia, level, HP, SP and items).
- Front Mission 4 for the PlayStation 2 (funds and experience points of every pilot).
- Futurama for the PlayStation 2 (lives, health, ammunition and the gallery).
- Gabriel Knight 3: Blood of the Sacred, Blood of the Damned (score, who has each item, and the events that gave points).
- Galerians for the PlayStation (HP, AP, power level and the drugs carried).
- Garden Story (Switch) (amber and leaflets).
- Garfield Kart: Furious Racing on the Switch (puzzle pieces).
- Gateway to the Savage Frontier and Treasures of the Savage Frontier for the Amiga (experience, Hit Points, abilities and money).
- Genji: Dawn of the Samurai for the PlayStation 2 (money, essence, experience and item counts).
- Ghost Recon: Desert Siege (the skills of every soldier).
- Ghost Recon: Island Thunder (the skills of every soldier).
- Gigantosaurus: The Game (seeds).
- Gitaroo Man for the PlayStation 2 (movies).
- Global Defence Force for the PlayStation 2 (armor, cleared missions and weapons; Chikyuu Boueigun 2 saves too).
- Golden Trails: The New Western Rush (score, stars and hints).
- Goonya Fighter (Switch) (online ratings and adventure progress).
- Gran Turismo 3: A-Spec for the PlayStation 2 (credits, the medal of every license test and the cars in the garage).
- Grand Prix Manager (money).
- Grand Theft Auto (the scores and open episodes of every player).
- Grand Theft Auto 2 on the Dreamcast (cash, lives, health and ammo).
- Grand Theft Auto: Chinatown Wars (DS, emulator saves) (cash).
- Grandia III for the PlayStation 2 (money, every character's level, experience and stats, items, equipment, magic, mana eggs, skills, skill books).
- Gravity Rush 2 (precious gems and mining sites).
- Gravity Rush for the PS Vita (Precious Gems and the volumes).
- Great Greed for the Game Boy (gold, HP and MP).
- The Greatest Penguin Heist of All Time (money, items and clothing).
- Greedland (money and crystals).
- The Grinch 2: Saving Christmas (coins given to Cindy, and stars).
- The Grinch: Christmas Adventures (the puzzles you have solved in the main and the mirrored game).
- Grind Survivors (every currency you own).
- Grindstone (Switch) (gems, gold and crafting materials).
- Grom (health, weapon skills and items).
- Guitar Hero (PlayStation 2) (the cash of each difficulty, and the best score and stars of every song).
- Guitar Hero II (PlayStation 2) (the band's cash and the best score of every song on each difficulty).
- Guitar Hero III: Legends of Rock for the PlayStation 2 (bonus songs).
- Gungrave for the PlayStation 2 (options and extras).
- Half-Life for the PlayStation 2 (health and armor, flashlight, ammo).
- Hardwar (money and your moth's shields and damage).
- Harvest Moon DS Cute (DS, emulator saves) (gold).
- Harvest Moon: Friends of Mineral Town for the GBA (gold, lumber and rucksack size).
- Harvest Moon: More Friends of Mineral Town for the Game Boy Advance (gold).
- HASTE: Broken Worlds (lives, health, energy and resource of the run in progress).
- Hatred (the survival score and perks).
- Hell Pie (horns, levels, challenges and teleporters to unlock).
- Herdy Gerdy for the PlayStation 2 (abilities and unlocked levels).
- Heretic (health, armor, ammo, weapons, keys and artifacts), from the original .HSG saves or the .dsg saves of Doom Legacy.
- Heroes of Might and Magic (the resources of every player, and the experience, skills and armies of every hero).
- Heroes of Might and Magic: Quest for the DragonBone Staff for the PlayStation 2 (gold, leadership, army, and spells).
- Hordes of Hunger (the currency you spend between runs).
- Hoshigami: Ruining Blue Earth Remix (DS, emulator saves) (money and each character's experience and stats).
- Hot Shots Golf 3 for the PlayStation 2 (characters, caddies, courses, clubs, balls and shop items).
- Hotline Miami 2: Wrong Number on the PS Vita (scenes and high scores).
- The House Always Wins (the money of your casino).
- House Flipper 2 (money and statistics).
- House of Legacy (money, yuanbao and food).
- Hoyle Casino on the Dreamcast (bankroll).
- Hyrule Warriors (rupees, characters, materials and adventure map items).
- Hyrule Warriors Legends (rupees, characters and materials).
- Hyrule Warriors: Definitive Edition (rupees, characters and materials).
- Illusion of Gaia for the Super Nintendo (HP, strength, defense, dark gems and red jewels).
- Inazuma Eleven (DS, emulator saves) (money and friendship points).
- The Incredible Hulk: Ultimate Destruction for the PlayStation 2 (smash points).
- The Incredibles: Rise of the Underminer (GameCube) (the experience, super moves and upgrades of both heroes).
- inFAMOUS (experience points).
- Infinity Strash: Dragon Quest The Adventure of Dai (Switch) (gold, amber and experience).
- InfraSpace (resources, research and the rules of the world).
- InuYasha: Secret of the Divine Jewel for the Nintendo DS (Mon, and every character's HP, EP and stats).
- Iron Snout (Switch) (lifetime totals).
- Island Notes (the count of the items you carry).
- It Takes Two (the best scores and wins of the minigames).
- ITTA (Switch) (health and spirit).
- Jacksmith (money, score, rank and day in the exported save file).
- Jade Cocoon for the PlayStation (money, empty cocoons, HP and stats, and every minion's HP and MP).
- James Bond 007: From Russia with Love (GameCube) (skill points).
- James Cameron's Avatar: The Game (points earned and conquest points).
- JoJo's Bizarre Adventure: All Star Battle for the PlayStation 3 (gold and three characters).
- Just Shapes & Beats (story, Lost Chapter and party mode).
- KaM Remake (the open missions of both campaigns).
- Kamen Rider Climax Scramble (Switch) (experience, rank and each rider's growth).
- Kantai Collection Kai (supplies).
- Katamari Damacy for the PlayStation 2 (presents found).
- Kill It With Fire (equipment, upgrades and batteries to add, and challenge results).
- Killing Time: Resurrected (health and the ammunition of each type).
- Kiloblaster (score).
- The King of Fighters XIII (hidden characters, best scores and records).
- The King of Route 66 (PlayStation 2) (your money).
- King's Field for the PlayStation (HP, MP, weapons, armor, accessories and items).
- King's Quest III: To Heir Is Human (score and everything Gwydion carries).
- King's Quest VI: Heir Today, Gone Tomorrow (score and items carried).
- Kingdom Hearts 358/2 Days (DS, emulator saves) (munny, heart points and the crown and Nobody symbols).
- Kingdom Hearts HD 1.5+2.5 ReMIX on the PS4 (Kingdom Hearts and Kingdom Hearts II).
- Kingdom Hearts Re:coded (DS, emulator saves) (munny and Bug:Removers).
- Kingdom Rush 6: Genesis TD (gems, difficulty, items, the stars on each level and each hero's experience).
- Kirby & The Amazing Mirror for the GBA (vitality, mirror shards, spray paint, music and big chests).
- Kirby 64: The Crystal Shards for the Nintendo 64 (the crystal shards of every stage).
- Kirby's Blowout Blast for the 3DS (the amiibo statues).
- Kirby's Dream Buffet for the Switch (reward points, costumes, colors and character treats).
- Kirby: Nightmare in Dream Land for the GBA (completion, stages and switches).
- KKnD: Krush Kill 'n' Destroy (the oil credits of both sides).
- Klonoa 2: Lunatea's Veil (PlayStation 2) (the Phantomile stones and dolls of every vision).
- Kurukuru Kururin (GBA, emulator saves) (the rank, difficulty, extra levels, and the shape and paint of the Helirin).
- Lagoon (SNES) (gold, level, experience, HP, MP, strength and defense).
- Lagrange Point for the NES (each character's HP and BP).
- Lands of Lore: The Throne of Chaos (hit points, magic, skill levels and experience of the party).
- Lara Croft and the Guardian of Light (levels, weapons, artifacts and relics).
- Laura Bow in The Dagger of Amon Ra (items carried).
- Legacy of Kain: Soul Reaver for the PlayStation (health, glyph power, abilities and glyphs).
- Legacy of Ys: Books I & II (DS, emulator saves) (gold, experience and stats of every saved game).
- The Legacy: Realm of Terror (attributes, health and magic).
- Legaia 2: Duel Saga (PlayStation 2) (gold, items, and the level and experience of every character).
- The Legend of Alon D'ar for the PlayStation 2 (gold, power points, and hero stats).
- The Legend of Korra (money).
- The Legend of Zelda (NES, emulator saves) (rupees, keys, bombs, heart containers, equipment, and the map, compass and Triforce piece of every level).
- The Legend of Zelda: A Link to the Past & Four Swords for Game Boy Advance (hearts, magic, rupees, bombs, arrows and items).
- The Legend of Zelda: Majora's Mask 3D (3DS, decrypted saves) (rupees, health, magic, equipment, ammunition, items, masks, songs and boss remains).
- The Legend of Zelda: Ocarina of Time 3D (3DS, decrypted saves) (hearts, rupees, magic, equipment, ammo and its limits, songs, medallions, and the map, compass and keys of every dungeon).
- The Legend of Zelda: Skyward Sword (Wii) (rupees, health, and every treasure and bug with a Max crafting materials button, for each slot).
- The Legend of Zelda: Skyward Sword HD (Switch) (rupees, health, and every treasure and bug with a Max crafting materials button, for each slot).
- Legendary Hoplite (coins, ichor, battle spirits, points to spend and attributes).
- LEGO Brawls (player level and stats).
- LEGO Star Wars II: The Original Trilogy (GameCube) (studs, finished chapters, minikits, gold bricks, and red bricks).
- LEGO Star Wars: The Video Game (GameCube) (studs and the minikits of every chapter).
- LEGO Star Wars: The Video Game (PlayStation 2) (studs, and the minikits found in each chapter).
- Let Them Come Onslaught (credits for the armory).
- Lifeslide (Switch) (matter).
- Live A Live for the Super Nintendo (HP and stats of every hero).
- Looney Tunes Collector: Martian Alert! for the Game Boy Color (gold and items).
- Looney Tunes Collector: Martian Revenge! for the Game Boy Color (gold, Martian Ammo and Life Atoms).
- The Lord of the Rings: The Return of the King for the PlayStation 2 (levels and experience of all nine characters).
- Lost Bitcoin (coins and keys).
- The Lost Child (Switch) (money, karma, and the level, HP and MP of Hayato and Lua).
- Lost in Blue (DS) (both survivors' health, stamina, water and food).
- Lost Kingdoms (GameCube) (how many of each card you own).
- Lost Kingdoms II (GameCube) (the skill in each element and how many of each card you own).
- LostMagic for the Nintendo DS (the monsters' levels and experience and the items they carry).
- Lufia & The Fortress of Doom for the SNES (gold and items).
- Lufia: Curse of the Sinistrals (DS, emulator saves) (money and each character's level and stats).
- Luigi's Mansion 2 HD for the Switch (treasure, upgrades, mission grades, Boos, ghosts and gems).
- Luigi's Mansion: Dark Moon (Luigi's Mansion 2) for the 3DS (treasure, upgrades, mission grades, Boos, ghosts and gems).
- Luminous Arc (DS, emulator saves) (money).
- Lunar Knights for the Nintendo DS (money in the bank, solar station and experience).
- Lunar: Dragon Song for the Nintendo DS (silver, and the HP, MP and stats of every hero).
- Mad Maestro! for the PlayStation 2 (free play songs, bonus games, and music room).
- Madden NFL 2005 to 09 for the PlayStation 2 (player ratings).
- Mages of Mystralia (health, green and purple loot and the health and mana upgrades).
- Marathon Trilogy (Aleph One) (health, oxygen, weapons and ammunition).
- Marine Sharpshooter 3 (the last open mission).
- Marine Sharpshooter II: Jungle Warfare (health and ammo).
- Mario & Luigi: Bowser's Inside Story (DS, emulator saves) (coins, items, gear, and the level, experience and stats of Mario, Luigi and Bowser).
- Mario & Luigi: Paper Jam for the 3DS (coins, and the HP, BP and experience of Mario, Luigi and Paper Mario).
- Mario & Luigi: Partners in Time (DS, emulator saves) (coins, stats, items, Bros. Items, clothing and badges, for each slot).
- Mario & Luigi: Superstar Saga for the Game Boy Advance (coins, and the HP, BP and stats of both brothers in each save slot).
- Mario Golf: Advance Tour for the Game Boy Advance (the experience of both characters, with their names and levels).
- Mario Kart Live: Home Circuit (Switch) (coins and race totals).
- Mario Kart Wii (the ratings, records, cups, characters and vehicles of each license).
- Mario Party 4 for the GameCube (total stars, board records, wins of every character and presents).
- Mario Party 5 for the GameCube (total stars, Super Duel points and the board records of every character in all three files).
- Mario Tennis: Power Tour for the Game Boy Advance (the experience of both characters, with their names and levels).
- Mario vs. Donkey Kong 2: March of the Minis for the Nintendo DS (high scores and MINIMARIO cards).
- Marvel's Spider-Man 2 (skill points and tech parts).
- Marvel's Spider-Man Remastered (experience, skill points and tokens).
- Marvel's Spider-Man: Miles Morales (experience, skill points, activity tokens and tech parts).
- Maximo: Ghosts to Glory for the PlayStation 2 (lives, koins, spirits, keys, armor, shield and sword).
- MechCommander (resource points, pilot skills, and the armor of 'Mechs and vehicles).
- MechWarrior (1989) (money).
- Medal of Honor for the PlayStation (medals, secret codes and the shooting records).
- Medal of Honor Frontline for the GameCube (movies).
- Medal of Honor: Underground for the PlayStation (levels and mission ratings).
- MediEvil for the PlayStation (gold, health, weapons and shields).
- MediEvil II for the PlayStation (health, gold, weapons, ammunition and shields).
- Mega Man 11 for the Switch (Bolts, 1-Ups, tanks and support items).
- Mega Man 8 (PlayStation) (the bolts to spend in the lab, for each of the three slots).
- Mega Man Battle Network 2 for the Game Boy Advance (HP, Zenny, subchips and how many of each Battle Chip you have).
- Mega Man Battle Network 3 for the Game Boy Advance (HP, Zenny, Bug Frags, subchips and how many of each Battle Chip you have).
- Mega Man Battle Network 4 for the Game Boy Advance (HP, Zenny, Bug Frags, subchips and how many of each Battle Chip you have).
- Mega Man Battle Network 5 for the GBA (Zenny and Bug Frags).
- Mega Man Battle Network 6 for the GBA (Zenny and Bug Frags).
- Mega Man Battle Network for the GBA (Zenny, HP and buster upgrades).
- Mega Man Star Force (DS, emulator saves) (zenny).
- Mega Man Star Force 2 (DS, emulator saves) (zenny).
- Mega Man Star Force 3 (DS, emulator saves) (zenny and sub cards).
- Mega Man X DiVE Offline (experience and the count of every item).
- Mega Man X4 (character, max health, armor and tanks).
- Mega Man X4 for the PlayStation (the character, max health, armor and tanks).
- Mega Man X5 for the PlayStation (max health and weapon energy of X and Zero, and tanks).
- Mega Man X6 for the PlayStation (max health, weapon energy and Nightmare Souls of X and Zero).
- Mega Man X8 (PlayStation 2) (metals, retry chips, and the chips of X, Zero and Axl).
- Mega Man X: Command Mission for the PlayStation 2 and GameCube (Zenny and Force Metal energy).
- Mega Man Xtreme 2 for the Game Boy Color (the energy of every weapon).
- Mega Man Xtreme for the Game Boy Color (health, weapons with their energy, and Sub Tanks).
- Mega Man Zero/ZX Legacy Collection for the Switch (the Energy Crystals in every save of Mega Man Zero, Zero 3 and Zero 4).
- Mega Man ZX Advent (DS, emulator saves) (lives and E-Crystals, for each slot).
- Mega Man ZX for the Nintendo DS (lives and E-Crystals).
- Megami Tensei Gaiden: Last Bible for the Game Boy (money, and each party member's level, HP and MP).
- Megami Tensei Gaiden: Last Bible II for the Game Boy (money, and each party member's level, HP and MP).
- Melvor Idle 2 (currencies, skill experience and the bank).
- Meow Motors (Switch) (score and championship stars).
- Mercedes-Benz World Racing (score, cars, tracks and missions).
- Metal Gear Solid 2 and Metal Gear Solid 3 for the PlayStation 2 (ammunition, items and statistics).
- Metal Gear Solid 3: Snake Eater in the Master Collection (ammunition and statistics).
- Metal Gear Solid V: Ground Zeroes (best scores and times of the missions).
- Metal Gear Solid: Snake Eater 3D (Nintendo 3DS) (weapons, ammunition, items and medical supplies).
- Metroid II: Return of Samus for the Game Boy (energy, missiles, the beam and every item).
- Metroid Prime for the GameCube saves (health, ammunition, energy tanks, equipment and artifacts).
- Metropolis Street Racer for the Dreamcast (chapters unlocked).
- MiChangSheng (spirit stones, experience, HP, aptitude and lifespan).
- Middle-earth: Shadow of Mordor (level, experience, ability points and Mirian).
- Might and Magic III: Isles of Terra for the Amiga (gold, gems, food, and each character's level, experience, points and attributes).
- Miitopia (Switch) (gold, bananas, candies, tickets, and every Mii's job, personality, job experience and boosts).
- Mike Tyson Heavyweight Boxing for the PlayStation 2 (the earnings and bank account of the four custom boxers).
- Milki Delivery (money, energy, the day, the cow's happiness and the items you carry).
- Minecraft: Story Mode (what happened in each episode).
- Minecraft: Story Mode - Season Two (what happened in each episode).
- Miracle Warriors for the Master System (guilders and herbs).
- Mob Enforcer (health, armor and ammo).
- Mobile Suit Gundam: Journey to Jaburo for the PlayStation 2 (unlocked levels, movies and mobile suits).
- The Moment of Silence (the state of the story).
- Monster Hunter for the PlayStation 2 (zenny, the pouch and the item box).
- Monster Rancher 2 for the PlayStation (money, items and your monsters' stats).
- Monster Rancher 4 for the PlayStation 2 (gold, fame, items and the monsters raised to each rank).
- Monster Rancher Advance 2 for the Game Boy Advance (gold, your monster's stats and fame).
- Monster Rancher Advance for the Game Boy Advance (gold, your monster's stats and wins, and items).
- Moon Sweepers (dollars).
- Moria (gold, experience, hit points, mana and attributes).
- Morphies Law (Switch) (coins, experience and player level).
- Mortal Kombat: Deadly Alliance for the PlayStation 2 (koins, Konquest missions done, wins and losses).
- Mother 3 for the Game Boy Advance (DP, stats and goods).
- MotoGP 3 for the PlayStation 2 (the 100 challenges).
- Mouse: P.I. For Hire (health, armor, cash, weapon upgrades and ammo).
- Murder on the Orient Express (the state of the story).
- Naruto Shippuden: Ultimate Ninja 5 for the PlayStation 2 (money, the level, HP and chakra of the Master Mode team).
- Naruto Shippuden: Ultimate Ninja Storm 3 Full Burst (Ryo).
- Naruto Shippuden: Ultimate Ninja Storm Revolution (Ryo and medals).
- Naruto to Boruto: Shinobi Striker (the scrolls of each grade and your rank points).
- Naruto: Clash of Ninja 2 (GameCube) (money).
- Naruto: Path of the Ninja 2 (DS, emulator saves) (money and each character's HP, chakra and experience).
- Naruto: Path of the Ninja for the Nintendo DS (Ryo, health and chakra).
- Naruto: Ultimate Ninja 2 (PlayStation 2) (Ryo).
- NBA Street Vol. 2 (PlayStation 2) (reward points).
- NCAA Football 06 and 07 for the PlayStation 2 (player ratings).
- NCAA Football 2003 (PlayStation 2) (every player's ratings, jersey number, height and weight in a roster file).
- Need for Speed: Carbon (career cash).
- Neighbours From Hell (the state and rating of every episode).
- NEO Scavenger (money).
- New Super Mario Bros. for the Nintendo DS (lives, coins, score and Star Coins).
- New Super Mario Bros. U Deluxe for the Switch (lives, stored items and Star Coins).
- New Super Mario Bros. U for the Wii U (lives, stored items and Star Coins).
- New Super Mario Bros. Wii for the Wii (score, lives, coins, power-ups, Star Coins and exits).
- NFL Street (PlayStation 2) (the team's development points and each player's ratings, jersey number, height and weight).
- NFL Street 2 (PlayStation 2) (development points, and the ratings, jersey number and weight of every player on both teams).
- NHL 06 (PlayStation 2) (the ratings, jersey number, height and weight of every skater and goalie in a roster file).
- NHL 07 (PlayStation 2) (the ratings, jersey number, height and weight of every skater and goalie in a roster file).
- Ni no Kuni: Wrath of the White Witch on the Switch (level, HP, MP and stats of the party).
- Nickelodeon Kart Racers 3: Slime Speedway (currency earned and spent, and slime tokens).
- Night Swarm (currencies and rune levels).
- NINA: Agent Chronicles (health, armor and ammo).
- Ninja Assault for the PlayStation 2 (completed chapters and missions and unlocked weapons).
- Nioh: Complete Edition (gold, amrita, item counts and gear levels).
- No One Lives Forever (health, armor and ammo).
- No One Lives Forever 2: A Spy in H.A.R.M.'s Way (health, armor and ammo).
- Nostalgia (DS, emulator saves) (money and each character's level and experience).
- Obscure (difficulty, play time and times saved).
- Ogre Battle 64 (N64, emulator saves) (Goth, spare equipment, and every character's level, experience, HP, stats, alignment and element).
- Okami for the PlayStation 2 (money, health and items).
- Okami HD (money, praise, items and treasures of every slot).
- Omega Boost for the PlayStation (the zones and boost levels unlocked).
- Omikron: The Nomad Soul on the Dreamcast (seteks, magic rings and attributes of every save).
- One Piece: Burning Blood (Beli).
- One Piece: Gigant Battle! (DS, emulator saves) (money).
- One Piece: Pirate Warriors 4 on the Switch (Beli and coins).
- Onimusha 2: Samurai's Destiny (2025) (money, souls, items, ammunition and gifts in every slot).
- Onimusha 2: Samurai's Destiny for the PlayStation 2 (gold, items, ammunition and gifts).
- Onimusha 3: Demon Siege for the PlayStation 2 (souls, and Samanosuke's items and arrows in each slot).
- Onimusha Blade Warriors for the PlayStation 2 (the level, strength and soul points of every character, weapons and items).
- Onimusha: Dawn of Dreams for the PlayStation 2 (money, weapons and items).
- Onimusha: Warlords (PlayStation 2) (enhancement points and items).
- Operation Matriarchy (health and ammunition).
- Operation Thunderstorm (health and ammo).
- Orion Blue (money, bait and the inventory).
- Over the Hill (the distance of each vehicle, and the areas).
- Overcooked! 2 (scores, stars and level states; the save is decrypted with your Steam ID).
- Overcooked: Special Edition on the Switch (levels, best scores and stars).
- P.N.03 (GameCube) (points, continues, and suits).
- Pac-Man World 2 (PlayStation 2) (tokens and lives).
- Painkiller (2025) (gold and Ancient Souls).
- Panzer General (1994) (the strength of every unit).
- Papa's restaurant games (tips, tickets, rank and day in the exported save file).
- Paper Mario: Sticker Star (3DS, decrypted saves) (coins, HP, album pages, play time, and every sticker in the album).
- Paper Sorcerer (money and the level and class level of each active character).
- Parasite Eve II for the PlayStation (EXP, BP, parasite energies and ammo).
- Pathologic 2 (body condition, reputation, money and carried items).
- PC Store Together (the shop's cash, score and day).
- Penariums (coins and challenges).
- Perfect Dark (N64, emulator saves) (each agent's best times, co-operative missions, challenges, weapons found and firing range medals, and the records of Combat Simulator players).
- Perimeter (campaign progress and difficulty).
- Phantom Fury (health, armor, upgrade materials and ammo).
- Picross 3D: Round 2 on the 3DS (puzzle states, points, errors and times).
- PictoQuest on the Switch (solved puzzles).
- Pikmin (GameCube saves) (the day and the leaf, bud and flower Pikmin of each color in the Onions).
- Plants vs. Zombies: Replanted (money, the Adventure level, game modes and Crazy Dave's shop).
- Pokémon Box Ruby & Sapphire (GameCube): every Pokémon in the boxes.
- Pokémon Conquest for the Nintendo DS (every warrior's Pokémon: species, link experience and IVs).
- Pokémon Pinball: Ruby & Sapphire for the Game Boy Advance (the Pokédex and the high scores of both tables).
- Pokémon Quest on the Switch (Pokémon levels).
- Pokémon Ranger (DS, emulator saves) (captures, Poké Assists, conversations, high scores and the other records).
- Pokémon Shuffle on the 3DS (coins, jewels, hearts, items, enhancements).
- Pokémon Stadium and Pokémon Stadium 2 on the N64 (the Pokémon in the boxes: level, moves, EVs, IVs, friendship).
- The Polar Express (GameCube) (coins and lives).
- Pool of Radiance for the Amiga (experience, Hit Points, abilities and money).
- Pools of Darkness for the Amiga (experience, Hit Points, abilities and money).
- The Price Is Right (the first contestant's winnings and records).
- Pride FC: Fighting Championships (PlayStation 2) (the six skills of a created fighter).
- Primal for the PlayStation 2 (the energy of the four demon forms).
- Prince of Persia (1989) (minutes left and hit points).
- Prince of Persia 2: The Shadow and the Flame (the minutes left in every save).
- Prison Escape Simulator: Dig Out (toilet paper and premium coins).
- Pro Evolution Soccer 6 (the option file: every player's abilities, age and height).
- Probably Stolen: Cyberpunk Pawnshop Simulator (money and favor).
- Prodeus (health, armor, ore and the moves from the shop).
- Professor Layton and the Unwound Future for the Nintendo DS (picarats and hint coins).
- Quake II: Ground Zero (armor, ammo and weapons).
- Quake II: The Reckoning (armor, ammo and weapons).
- Queen's Domain (level, experience, health, ink points, items and weapon levels).
- R.I.P. - Reincarnation Insurance Program (gold coins, crystals and hero levels).
- RAGE (dollars and ammunition).
- Railroad Tycoon II (the cash of every railroad company, in all editions).
- Raptor: Call of the Shadows (money, mega bombs, shields and ship energy).
- Ratchet & Clank Collection on the PS Vita (bolts, weapons, gadgets, gold bolts; Going Commando and Up Your Arsenal saves open on their screens).
- Ratchet & Clank: Going Commando for the PlayStation 2 (bolts, raritanium, weapons, gadgets, ship upgrades, skill points and Platinum Bolts).
- Ratchet & Clank: Up Your Arsenal for the PlayStation 2 (bolts, weapons, gadgets, skill points and Titanium Bolts).
- Ratchet: Deadlocked for the PlayStation 2 (bolts, Dread Points, medals, weapon levels, mods and skill points).
- Ravenloft: Strahd's Possession (hit points, attributes, levels and experience of the party).
- Rayman 2 Forever on the Game Boy Color (lives and level of each slot).
- Rayman Legends: Definitive Edition on the Switch and Rayman Legends on the PS Vita (levels and Teensies).
- Ready 2 Rumble Boxing on the Dreamcast (every boxer's strength, stamina, dexterity and experience).
- Red Faction: Guerrilla (salvage, difficulty, EDF control of each sector and morale).
- Red Faction: Guerrilla Re-Mars-tered (salvage, difficulty, EDF control of each sector and morale).
- Rekindled: Cozy Tavern Life (gold, hearts and the shop level).
- REPLACED (healing charges, overdrive, cats and arcade records).
- Rescue Team 4 (score, and the stars, best score and best time of every level).
- Resident Evil Code: Veronica X for the PlayStation 2 (health, inventories and the item box).
- Resident Evil Survivor (PlayStation) (the weapons and ammunition carried).
- Resident Evil: Dead Aim (PlayStation 2) (the herbs, loaded rounds and ammunition of Bruce and Fong Ling).
- ReStory: Chill Electronics Repairs (the money in your wallet).
- Return to Monkey Island (the difficulty, and every story flag by name).
- Return to Mysterious Island (health, bonus points, puzzles and items).
- Reunion (money).
- Revenge of the Savage Planet (stash, bag and cash). Its saves opened on the screen of Journey to the Savage Planet before.
- Rhapsody of Zephyr (Dreamcast) (money).
- Rhapsody: A Musical Adventure (DS, emulator saves) (money, and Cornet's level, experience, HP and SP).
- Rhythm Doctor (the rank of each level).
- Rhythm Tengoku for the Game Boy Advance (medals and high scores of every game, perfects, reading material and drum kits).
- The Riftbreaker (building materials and ammunition).
- Rise of the Triad: Dark War (lives, health, ankhs, score and difficulty).
- Risk of Rain Returns (totals and records across your runs).
- Road Rash 64 for the Nintendo 64 (the money of the Big Game).
- Robot Alchemic Drive for the PlayStation 2 (every upgrade of the pilot and the robots).
- Robot Wars: Arenas of Destruction (PlayStation 2) (your team's cash).
- The Rogue Prince of Persia (spirit shards, skill points and the current run).
- Rogue Trooper (health).
- Rondo of Swords (DS, emulator saves) (gold).
- The Royal Marines Commando (health and ammo).
- Rudolph The Red Nosed Reindeer (your money).
- RUINER (kills, deaths, combos and play time).
- Rumble Racing for the PlayStation 2 (unlocked cars, tracks and cups).
- RuneScape: Dragonwilds (chests and the custom difficulty settings).
- Rygar: The Legendary Adventure for the PlayStation 2 (life and stats, tablets and scrolls).
- S.T.A.L.K.E.R.: Lost Alpha (money, supplies, ammo, and the condition of weapons and suits).
- The Saboteur (contraband).
- Sacred (health, attributes and skills).
- Saints Row: Gat Out of Hell (cash).
- Salvation Prophecy (money, rank, skill points and health).
- Samurai Western for the PlayStation 2 (weapons and accessories).
- Sands of Destruction (DS, emulator saves) (money and each character's level and stats).
- Sandustry (gold, fluxite, artifacts, energy, tickets and creatures).
- Scooby-Doo! Night of 100 Frights for the PlayStation 2 (Scooby Snacks, bubble gum, soap and monster tokens).
- Scott Pilgrim vs. The World: The Game (Switch) (money, lives and stats of every fighter).
- Scrap Mechanic (the items you carry and keep in chests).
- Secret of Evermore (SNES) (all four currencies, every character's level, experience and HP, items, weapons, alchemy, charms, and a Max crafting materials button for the ingredients).
- Secret of the Silver Blades for the Amiga (experience, Hit Points, abilities and money).
- Secret of the Stars (SNES) (gold and every character's level, HP and MP).
- The Secrets of Da Vinci: The Forbidden Manuscript (bonus points, puzzles and items).
- Secrets of Grindea (money, level, skill points and item counts).
- Sega Superstars Tennis (PlayStation 2) (the scores in all ten high score tables).
- Serious Sam 2 (health, armor, lives and score).
- Session: Skate Sim (money, sponsor standing and park objects).
- Seventh Cross: Evolution (Dreamcast) (your creature's HP, EP, EVP and nutrients).
- Shadow Fight 2 (coins, gems, level, experience and forge materials).
- Shadow Hearts (PlayStation 2) (cash, items and the souls Yuri can fuse with).
- Shadows of the Damned: Hella Remastered (health, white and red gems and ammunition).
- Shaman King: Master of Spirits 2 for the Game Boy Advance (money, HP, SP, attack, defense and four items).
- Shaman King: Master of Spirits for the Game Boy Advance (yen, HP, MP, attack, defense and three items).
- Shantae and the Seven Sirens (the gems of each file).
- Shaun Palmer's Pro Snowboarder for the PlayStation 2 (rider stats, levels, cheats, and movies).
- Sheltered (supplies and family stats).
- Shenmue for the Dreamcast (money, tokens, moves and capsule toys).
- Sherlock Holmes: The Mystery of the Mummy (the state of the story).
- Shin Megami Tensei IV for the 3DS (Macca, App Points, and the stats and skills of Flynn and his demons).
- Shin Megami Tensei: Devil Survivor (DS, emulator saves) (money, and the level and stats of every character and demon).
- Shin Megami Tensei: Devil Survivor 2 (DS, emulator saves) (money, and the level and stats of every character and demon).
- Shin Megami Tensei: Strange Journey (DS, emulator saves) (money).
- Shining Force Neo (PlayStation 2) (coins and energy).
- Shining Soul II for the Game Boy Advance (stats, status points and skill points).
- Shinobido 2: Revenge of Zen (PS Vita) (money, level, stats and ninja tools).
- Shogo: Mobile Armor Division (health, armor and ammo).
- Shox for the PlayStation 2 (money, cars, stages, and trophies).
- Shrek 2 for the PlayStation 2 (unlocked levels, upgrades and snapshots).
- Shrek the Third (dinars, parchment, chalices, costumes and unlocked extras).
- Sid Meier's Civilization (1991) (gold, government, advances, and the food, shields and buildings of your cities).
- Sid Meier's Civilization for the Amiga (gold, government, advances, and the size, food, shields and buildings of your cities).
- Sid Meier's Pirates! for the Amiga (gold).
- SIGNALIS (health, healing items, ammunition and the rounds in each weapon, read from the picture the save is kept in).
- Silent Hill 2 (2024) (health, healing items and ammo).
- Silent Hill 2 for the PlayStation 2 (healing items and ammo).
- Silent Hill 3 (PlayStation 2) (health, healing items, ammunition and the numbers behind the results, for every slot).
- Silent Service II (torpedoes and loaded tubes).
- SimFarm (money).
- The Simpsons: Road Rage for the PlayStation 2 (money and the ten best scores).
- SimTower (money).
- Sinner: Sacrifice for Redemption (souls and times finished).
- Skies of Arcadia for the Dreamcast (gold, stats, magic, equipment, items, crew and the ship).
- Skulls of the Shogun (experience, levels and gold skulls).
- Skyhill (health, food, level, experience, skill points and the three stats).
- Sly 2: Band of Thieves for the PlayStation 2 (coins, health and gadget power).
- Sly 3: Honor Among Thieves for the PlayStation 2 (coins and challenges).
- Sly Cooper and the Thievius Raccoonus for the PlayStation 2 (lives, coins, levels, clue bottles, vaults and time trials).
- Slyders (gold and crystals).
- Sonic 3 A.I.R. (lives, continues and emeralds).
- Sonic Forces (the rank and score of every stage, SOS missions and languages).
- Sonic Frontiers (rings, levels, skill points, seeds, coins and skills, also for Amy, Knuckles and Tails).
- Sonic Robo Blast 2 (lives, score and continues).
- Sonic Rush Adventure (DS, emulator saves) (rings and materials).
- Sonic the Hedgehog (2006) for the Xbox 360 and Marathon Recompiled (lives, rings, upgrades and unlocks).
- Sonic Triple Trouble 16-Bit (lives and score of each save slot).
- Soul Blazer (SNES) (gems and HP).
- Soulmask (technology points and unspent attribute points).
- Space Quest IV: Roger Wilco and the Time Rippers (score and items carried).
- Space Quest V: The Next Mutation (score and items carried).
- SpaceChem (every assignment and its results).
- Spaceflight Simulator (the fuel in every rocket tank).
- Speed Devils (Dreamcast) (your driver's money).
- Speed Kings for the PlayStation 2 (respect challenges).
- Spider-Man 2 (2004) (health and hero points).
- The SpongeBob SquarePants Movie (GameCube) (Manliness points and SpongeBob's and Patrick's upgrades).
- The SpongeBob SquarePants Movie (the state of the story).
- SpongeBob SquarePants: Battle for Bikini Bottom for the PlayStation 2 (shiny objects, golden spatulas, socks and maximum health).
- SpyHunter (PlayStation 2) (each agent's objective points).
- Spyro 2: Ripto's Rage! for the PlayStation (gems, orbs, open levels and moves).
- Spyro the Dragon for the PlayStation (gems, dragons and eggs of every level).
- Spyro: A Hero's Tail (PlayStation 2) (gems, health, lock picks, light and dark gems, dragon eggs and ammo).
- Spyro: Enter the Dragonfly for the PlayStation 2 (lives, and the gems and dragonflies of every level).
- Spyro: Year of the Dragon for the PlayStation (gems, dragon eggs and open levels).
- SSX 3 for the PlayStation 2 and the GameCube (the money of every rider).
- SSX for the PlayStation 2 (characters, and the boards and outfits of every rider).
- SSX Tricky for the PlayStation 2 and the GameCube (characters, and the tricks, boards and outfits of every rider).
- Star Control II (the fuel and crew of your flagship).
- Star Defender III (lives, score and progress of each player).
- Star Fox 64 for the Nintendo 64 (planets, medals and sound options).
- Star Fox Command for the Nintendo DS (unlocked endings and top records).
- Star Ocean for the Super Nintendo (HP and MP of every character).
- Star Ocean: The Last Hope - 4K & Full HD Remaster (money, difficulty, every character's level, experience, stats and skill levels).
- Star Ocean: The Second Story for the PlayStation (money, every character's level and stats, skills).
- Star Wars Episode I: Racer (Dreamcast) (Truguts, pit droids, parts and podracers of up to four pilots).
- Star Wars: Bounty Hunter for the PlayStation 2 (bounties, levels, and secrets).
- Star Wars: Empire at War (the money of every faction).
- Star Wars: Rogue Squadron 3D (rank and medals).
- Star Wars: The Force Unleashed for the PlayStation 2 (Force points).
- Star Wars: The Force Unleashed on PC (Force spheres, concept art and cinematics).
- Starcom: Unknown Space (resources, skill points and crew experience).
- StarRupture (data points and the level and reputation of each corporation).
- StarTropics for the NES (heart containers).
- State of Emergency for the PlayStation 2 (characters, Revolution levels, and Kaos stages).
- SteamWorld Dig (experience, orbs, depth and deaths).
- SteamWorld Dig 2 (artifacts).
- Storage Hunter Simulator (the credits of each player).
- Stories Untold (episodes finished).
- Stray (badges and memories to tick).
- Street Rod 2: The Next Generation (cash).
- Strike Force Heroes 2 (money, experience and level of the first four classes).
- Stronghold Crusader (`crusader.cfg` with the missions won in both trails).
- Stuntman for the PlayStation 2 (scenes and toys).
- Subwar 2050 (a pilot's money).
- Suikoden for the PlayStation (potch, and every character's level, experience, HP, stats and weapon level).
- Suikoden II for the PlayStation (money, every character's level and stats, spells, weapon levels).
- Suikoden III for the PlayStation 2 (potch, level and experience of every character, skill points and stats).
- Suikoden Tactics for the PlayStation 2 (potch, skill points, experience of every character, stats, rune levels and items in the bag).
- Suikoden Tierkreis (DS, emulator saves) (money).
- Suikoden V for the PlayStation 2 (potch, party SP, level and experience of every character, HP and skill ranks).
- The Sum of All Fears (the skills of every soldier).
- Summon Night: Swordcraft Story 2 for the Game Boy Advance (money, HP and fishing points).
- Summon Night: Swordcraft Story for the Game Boy Advance (money, experience and items).
- Summoner 2 (PlayStation 2) (the gold of the party).
- The Summoning (the character's level, health and magic points, attributes and skill levels).
- Sunblaze (open chapters, deaths and finishes).
- Sunny Garcia Surfing for the PlayStation 2 (surfers, beaches, boards, and outfits).
- Super Bomberman R (Switch) (coins).
- Super Dragon Ball Heroes: World Mission (Switch) (Zeni, tickets and items).
- Super Magbot (finished levels, bonus collectibles, best times and open worlds).
- Super Mario 64 DS for the Nintendo DS (characters, the stars and coin record of every course, and cannons).
- Super Mario Advance 4: Super Mario Bros. 3 for the Game Boy Advance (lives, coins and items).
- Super Mario Bros. Remastered (the world and level you continue from, lives, coins and score).
- Super Mario Galaxy (Switch) (for each slot and for Mario and Luigi the Star Bits, deaths, the Hungry Lumas and every Power Star by portal).
- Super Mario Galaxy 2 (Switch) (for each slot the lives, Star Bits, coins, deaths, the Hungry Lumas, the Power Star gates, and every Power Star and Comet Medal by world).
- Super Mario World 2: Yoshi's Island (SNES, emulator saves) (your lives, and the score of every level and whether it is finished).
- Super Meat Boy (chapter progress and every level).
- Super Meat Boy 3D (each level's light and dark completion, bandage and deaths).
- Super Paper Mario for the Wii (level, coins, items, Catch Cards, recipes and treasure maps).
- Super Robot Wars Alpha (Dreamcast) (funds).
- SUPERHOT (the finished story and unlock switches).
- SuperTux (lives, coins, the bonus and the levels solved).
- The Surge (tech scrap).
- The Surge 2 (tech scrap).
- SurrounDead (level, skill points, passive skills and needs).
- Sushi Striker: The Way of Sushido (3DS, decrypted saves) (charms, canned food and renewal beans).
- Sushi Striker: The Way of Sushido (Switch) (charms, canned food and renewal beans).
- SWAT 4 (unlocked career missions).
- Sword Coast Legends (gold, and the experience, health and attributes of the hero and companions).
- The Sword of Hope II for the Game Boy (gold, items, and each character's HP, MP and stats).
- Sword of the Stars: The Pit (attributes, skills, health, psi points, food and points to spend).
- Syphon Filter 2 (PlayStation) (the health, armor, weapons and ammunition kept for every level).
- Syphon Filter 3 (PlayStation) (the health, armor, weapons and ammunition kept for every level).
- Tactics Ogre for the PlayStation (money, every unit's level and stats).
- Tactics Ogre: Reborn (Goth, union level, unit levels and loyalty, faction regard and item counts).
- Tactics Ogre: The Knight of Lodis for the Game Boy Advance (money, unit levels, HP and MP).
- Tale of Immortal (spirit stones and your cultivator's health, energy, mood and attributes).
- Tale of Wuxia and Tale of Wuxia: The Pre-Sequel (money, stats and items).
- Tales from the Borderlands (Fiona's money and items, and what happened in each episode).
- Tales of Destiny for the PlayStation (money, every character's level and stats).
- Tales of Legendia for the PlayStation 2 (money, every character's level and stats).
- Tales of the Abyss for the PlayStation 2 (Gald, level and experience of every character, HP and TP and items).
- Tangledeep (Switch) (money and the Job Points of every job).
- Tavern Manager Simulator (gold, debt, prestige, stock and staff experience).
- TechnoMage: Return of Eternity (attributes, gold, potions, arrows and magic cubes).
- Teenage Mutant Ninja Turtles: Shredder's Revenge (Switch) (the power level of all seven characters).
- Tekken 4 for the PlayStation 2 (unlocked characters and the theater).
- Tekken 5 for the PlayStation 2 (fight money).
- Tenchu: Wrath of Heaven (PlayStation 2) (the items, abilities and missions of Rikimaru, Ayame and Tesshu).
- Terminator 3: The Redemption for the GameCube (terabytes).
- Terranigma (SNES) (gems, level, HP, strength, defense and luck).
- Terrorist Takedown 2: US Navy SEALs (health and ammo).
- Terrorist Takedown 3 (health and ammo).
- Test Drive 6 for the PlayStation (money, tournaments, and challenges).
- Test Drive Unlimited 2 (money, casino coupons, level points and car upgrades).
- Tetris Effect (your player level and its points).
- TFC: The Fertile Crescent (timber, clay, metal and knowledge points of every player).
- Thea 2: The Shattering (the gods and trait cards open for a new game).
- Time Stalkers for the Dreamcast (gold).
- TimeSplitters 2 for the PlayStation 2 (the medals of every profile).
- TimeSplitters: Future Perfect for the PlayStation 2 (the medals of every profile).
- Tiny Tactics (the points, lives and challenges of every level).
- Titanfall 2 (unlocked campaign missions and difficulty).
- Tobu Tobu Girl (Game Boy, emulator saves) (the best scores and times of every level and of the infinite mode).
- Tokyo Bus Guide (Dreamcast) (EXP).
- Tokyo Mirage Sessions #FE Encore (Switch) (yen, and each character's level, HP, EP and stats).
- Tokyo Xanadu (PS Vita) (yen, and how many you have of every item you hold).
- Tokyo Xtreme Racer (Dreamcast) (CP and the day).
- Tokyo Xtreme Racer 2 (Dreamcast) (CP, the day, races, wins and losses).
- Tokyo Xtreme Racer: Zero (PlayStation 2) (money and days).
- Tom Clancy's Ghost Recon (the skills of every soldier).
- Tom Clancy's Rainbow Six 3: Raven Shield (the skills of every operative, also in Athena Sword).
- Tom Clancy's Rainbow Six: Lockdown (finished missions and completion).
- Tomb Raider Chronicles (Dreamcast) (weapons, ammunition, medipacks, flares and secrets).
- Tomb Raider: The Angel of Darkness (money, health items and ammunition).
- Tomb Raider: The Angel of Darkness for the PlayStation 2 (money).
- Tomb Raider: The Dagger of Xian (health, medipacks, flares and shotgun shells).
- Tomb Raider: Unfinished Business (medipacks, weapons and ammo).
- Tomodachi Life: Living the Dream (Switch) (money, every food and treasure, and each Mii's level progress, bond, fullness and personality).
- Tony Hawk's Pro Skater 2 (Dreamcast) (cash and skater stats).
- Tony Hawk's Pro Skater 3 for the PlayStation 2 (stats and stat points of every skater).
- Tony Hawk's Pro Skater 4 for the PlayStation 2 (cash, stats and points to spend).
- Tony Hawk's Underground 2 for the PlayStation 2 (the stats of every skater).
- Tony Hawk's Underground for the PlayStation 2 (the stats of every skater).
- Tormented Souls (item counts, loaded ammo, saves made and enemies killed).
- Totally Accurate Battle Simulator (secret and legacy units to unlock).
- The Touryst (Switch) (coins and tokens).
- Toy Shire (your T-Coins).
- Train Sim World 3 (driver level and experience, and the experience of every route and train).
- Transformers: Devastation (money).
- Transport Tycoon (the money and loan of every company).
- Treasure Planet: Battle at Procyon (the campaign's victory points).
- The Treasures of Montezuma 4 (PS Vita) (light rings, experience, and the level of every bonus, totem and part of the ziggurat).
- Tricolore Crises (Dreamcast) (money, and each character's level, EXP and HP).
- Trine (experience, health and energy, skill points and levels unlocked).
- TRON 2.0 (health and energy).
- Tropico 6 (treasury, Swiss bank account, raid and research points).
- Turok 3: Shadow of Oblivion for the Nintendo 64 (health, life force, ammo and weapons).
- Turok: Dinosaur Hunter for the Nintendo 64 (lives, life force, ammo and weapons).
- Twisted Tower (coins, snacks, grenades, health and ammo).
- Two Torn Towers (money, crystals and skill levels).
- Two Worlds II (hero's level, attribute points, skill points and aura).
- UK Truck Simulator (money, reputation, trucks, garages and cities).
- Ultima Underworld: The Stygian Abyss (attributes, skills, vitality, mana and skill points).
- Ultima VII Part Two: Serpent Isle (the attributes of the Avatar and companions).
- Ultimate Chicken Horse (characters, levels and statistics).
- Unbox the Room (levels completed, last level and plush toys).
- Uncharted 2: Among Thieves for the PlayStation 3 (money left to spend, the Crushing difficulty, ammo and grenades).
- Unleashed Recompiled (rings).
- Unpacking (stickers).
- Valor Mortis (experience points, consumables and upgrade materials).
- Vampire Crawlers (coins, power-ups, characters and the gem slots of each card).
- Vandal Hearts II for the PlayStation (gold and who is in the party).
- Vangers (beebs, luck and dominance).
- Vexx (PlayStation 2) (the hearts found in every world).
- Vietnam 2: Special Assignment (health, armor and ammo).
- Vietnam: Black Ops (health and ammo).
- Viewtiful Joe 2 for the PlayStation 2 (health and VFX gauge, V-Boomerangs and bombs).
- Vigilante 8: 2nd Offense for the PlayStation (the acceleration, speed, armor and target avoidance of every driver's car).
- Virtua Tennis (Dreamcast) (the money to spend in World Circuit).
- Virus: The Game (the level you play).
- VOEZ (Switch) (the keys that unlock songs).
- Voyage: Inspired by Jules Verne (money, puzzles and items).
- The Walking Dead: Season Two (what happened in each episode, and the items carried).
- Wanted: Dead (skill points of the first save slot).
- War for the Overworld (mana, sins and creatures).
- Warcraft II: Beyond the Dark Portal (gold, lumber and oil).
- Warhammer Survivors (coins, total and lifetime coins).
- WarioWare, Inc.: Mega Microgame$! for the Game Boy Advance (unlocked stages, microgames and minigames, high scores).
- Way of the Samurai 2 for the PlayStation 2 (money, samurai points, weapon stats and items).
- WCW/nWo Revenge (N64, emulator saves) (every wrestler's name and ring name, for each of the four outfits).
- Weapon Shop Fantasy (money, storage and the stats of your staff).
- Wild Arms 3 for the PlayStation 2 (money, and the HP and experience of every character).
- Wild Arms 4 for the PlayStation 2 (money, every character's level and stats, gear, items).
- Wild Arms 5 (PlayStation 2) (money, items, and the experience of every character).
- Wild Arms Alter Code: F for the PlayStation 2 (gella, every character's level, experience, HP and MP, items).
- Wild West Supermarket Simulator (the money of your store).
- Wind Fantasy 2 aLIVE (money, items, health and magic).
- Wing Commander: Privateer (credits and reputation).
- Witchhaven (health, armor, weapons, ammunition, scrolls and potions).
- Wo Long: Fallen Dynasty (Copper, Genuine Qi and Accolades).
- The Wolf Among Us (what happened in each episode).
- Wolfschanze 2 (health and ammo).
- The World Ends with You for the Nintendo DS (yen, drop rate and each character's bonuses).
- The World Ends with You: Final Remix (Switch) (yen, level, experience, difficulty, the characters' stats and how many of each mastered pin you have).
- World of Final Fantasy (Switch, PS Vita) (gil, each mirage's experience and the items you own).
- World Racing 2 (score, cars, tracks and missions).
- World War II Sniper: Call to Victory (health and ammo).
- Worms 2 (every team's results).
- Worms Armageddon (unlocks and every team's results and special weapon).
- Worms World Party (every team's results and special weapon).
- Wulverblade (Switch) (the completed levels, and the weapons, history, letters and research you have found).
- WWF No Mercy for the Nintendo 64 (the names of created wrestlers on a Controller Pak).
- WWF WrestleMania 2000 (N64, emulator saves) (every wrestler's name and ring name, for each of the four outfits).
- X-Men Legends for the PlayStation 2 (the stats and points of every hero, Danger Room credits).
- X-Men Legends II: Rise of Apocalypse for the PlayStation 2 (levels, stats and points of all heroes).
- XEL (circuit boards, ammo and crafting materials).
- Xenonauts 2 (funds, operation points, regions and every soldier's stats).
- Xenosaga Episode I for the PlayStation 2 (money, every character's level and stats, gear, items).
- Xenosaga Episode II for the PlayStation 2 (money, every character's level and stats, skills, items).
- Xenosaga Episode III for the PlayStation 2 (money, every character's level and stats).
- Xin Jianxia Chuanqi (money and the items you carry).
- Yanya Caballista: City Skater for the PlayStation 2 (challenges).
- Yarn Guardians (cookies, fish and the health of the cats).
- Yo-kai Watch 2 for the 3DS (money, the level of each Yo-kai, items and equipment).
- Yo-kai Watch for the 3DS (money, the level of each Yo-kai, items and equipment).
- Yoshi's Island DS (DS, emulator saves) (your lives, and the score of every level you have finished).
- Yoshi's Island: Super Mario Advance 3 (GBA, emulator saves) (your lives, and the score of every level and whether it is finished).
- Ys Seven (gold, SP, stats and skill levels).
- Yu-Gi-Oh! 5D's World Championship 2009 (DS, emulator saves) (duel points).
- Yu-Gi-Oh! 5D's World Championship 2010 (DS, emulator saves) (duel points).
- Yu-Gi-Oh! Forbidden Memories for the PlayStation (starchips, the deck, the cards in the chest, and Free Duel records).
- Yu-Gi-Oh! GX Spirit Caller (DS, emulator saves) (duel points).
- Yu-Gi-Oh! Reshef of Destruction for the Game Boy Advance (money).
- Yu-Gi-Oh! The Duelists of the Roses for the PlayStation 2 (duel locations and wins and losses).
- Yu-Gi-Oh! The Sacred Cards for the Game Boy Advance (money).
- Yu-Gi-Oh! World Championship 2007 (DS, emulator saves) (duel points).
- Yu-Gi-Oh! World Championship 2008 (DS, emulator saves) (duel points).
- Yu-Gi-Oh! Worldwide Edition: Stairway to the Destined Duel for the Game Boy Advance (duel points).
- Z: The Game Remastered (open levels and won levels).
- Zaero (armor, ammo and weapons).
- Zelda II: The Adventure of Link for the NES (levels, containers, spells, items, and sword techniques).
- Zoids Legacy for the Game Boy Advance (money).
- Zone of the Enders for the PlayStation 2 (ammo of every sub-weapon and enemies defeated).
- Zone of the Enders: The Fist of Mars for the Game Boy Advance (money).
- Zorro The Chronicles (Zorro Points).

## 1.1.1

- Android: the app no longer freezes and closes when the system restarts it, for example after a change of font size or language. Edits that weren't saved were lost when that happened.
- Android: starting the app again while it is running keeps the open save and its edits.

The Windows, Linux and macOS programs are the same as in 1.1.0.

## 1.1.0

> The Android app is back

- An Android app, for 64-bit phones and tablets with Android 8 or later. Download the APK, open it on the device and allow the install. The app asks for access to all files, so that it can open saves from emulators and shared folders.
- It has the same game screens as the desktop program, and backs up a save before changing it.

## 1.0.2

- Super Smash Bros. Melee saves open with their screen again in the downloaded program. In 1.0.0 and 1.0.1 they opened as an unknown file.
- Persona 5 Royal names the Confidants you stayed friends with. Before, they were listed as a number, such as Confidant 25.
- Sleeping Dogs: Definitive Edition: Cop and Triad upgrade points can be edited.

## 1.0.1

- Some values saved without error but changed the wrong thing. They now change what their label says in about 60 games, among them Dishonored 2 (sleep darts and stinging bolts are named, and more items are listed), Morrowind (gold and carried items), Like a Dragon: Ishin!, Sonic Adventure 2 on PC, Tales of Symphonia, Torchlight II, Dying Light, Planet Crafter, Terraria modifiers and Dragon's Dogma vocations.
- The load screen now shows the new money, level or name after an edit in Elden Ring, Final Fantasy V and VI, Golden Sun, Digimon World 3, Tales of Vesperia and others.
- Shotgun ammo in the classic Tomb Raider games is counted in shells, and Breath of the Wild durability in whole points.
- Dead Rising 2 shows all three save slots.
- Elden Ring's New Game+ cycle is shown but no longer edited.
- OpenTTD saves from recent versions open with their screen again.
- More edits now reach every copy the save keeps, so load screens and slot lists agree with the game: Kingdom Hearts, Chain of Memories, Mario Kart 64, Wario Land II and 3, Jagged Alliance 2, S.T.A.L.K.E.R., No Man's Sky, Pathway, Stardew Valley, Wartales, The Plucky Squire and about 30 more.
- Stats that a game keeps twice now move together, so an edit is not undone by the copy the game reads: Chrono Trigger, Final Fantasy V and IX, Breath of Fire III, Disgaea, Shining Force III, Ys VI, Paper Mario: The Thousand-Year Door, Rogue Galaxy and others.
- Edits the game throws away on load are no longer offered, or are shown without a box to type in: PAYDAY 2 skill points, Bitburner skill levels, Bug Fables stats with medals, Caesar III culture, Heroes III full movement, MechCommander 2 rank and a few more.
- Wrong names and places are corrected: Hollow Knight's Dash Slash and Great Slash, ULTRAKILL's Marksman and Sharpshooter, Untitled Goose Game tasks, KOTOR story flags, Bayonetta halos and items on PC, Darksiders II Boatman coins, and Deaths in the Zelda Oracle games.
- New rows: Disgaea 6 worn equipment, Kingdom Hearts learned magic, NieR Replicant levels for Kaine and Emil, Tavern Master's winter and beach taverns, Fable renown, and No Man's Sky expedition saves edit the expedition.
- Labels that named the wrong value are corrected in about 40 more games: Persona 4's Courage and Knowledge, Vagrant Story weapon kills, Geometry Dash shards, Mercenaries 2 money, Mon Bazou's needs, Wild Arms levels, Parasite Eve HP, XCOM 2 kills toward promotion and others.
- More second copies are written with an edit: Quake's ammo counter, Half-Life difficulty on every visited map, Hexen artifacts, The Simpsons: Hit & Run cards, RollerCoaster Tycoon money, Mystic Quest's three save copies, Final Fantasy VIII gil and TerraTech's load menu.
- Spelunky 2 and The Alters saves are written with the check values the games expect.
- Limits follow the games: Golden Sun coins, Melee coins, Jurassic World Evolution money, Dragon Warrior VII experience, Hexen II artifacts and Postal 2 ammo.
- ELEX, ELEX II and Risen 3 show their Elexit and gold, Wobbly Life's newer save files are found, and Ori and the Blind Forest saves from the original edition open.

## 1.0.0

> 1770+ games, with new Call of Duty, Battlefield and classic adventure screens

This is Universal Save Editor 1.0.

### Since 0.9.0

- There are now 1770+ supported PC and console games, up from about 590.
- A new look, with tables that fit the window and keep their headings in view.
- Search takes short names like bg3 and forgives small typos, and the game list can be grouped by series or genre.
- Six more interface languages, 13 in all.
- Much more to edit in games such as Elden Ring, Dark Souls, Persona, Pokémon, Minecraft, Skyrim and Stellaris.
- The save manager can back up whole folders, check backups, and export and import them.
- Big saves open in about half the time and use far less memory.
- Many saves that were refused or broken after an edit are now written correctly.

### New since 0.9.18

- Shooters: Battlefield 1, 3, 4, V, Hardline and Bad Company 2, twelve Call of Duty campaigns, three Wolfenstein games, six Delta Force games and more.
- Strategy: Age of Empires II and its Definitive Edition, Command & Conquer: Red Alert 3, World in Conflict and more. Campaign missions can be opened in the American Conquest, Cossacks and StarCraft games.
- Adventures: King's Quest, Myst, The Legend of Kyrandia, Gabriel Knight, Phantasmagoria, Beneath a Steel Sky and many other classics.
- Also new: Gears of War 4, Gears 5, Cloudpunk, ABZÛ, Alone in the Dark, South of Midnight and BONELAB.
- Saves from older Unreal Engine games, and from Botanicula, now open as values.
- Japanese and Chinese text lines up with the numbers beside it.
- On a Mac, menus and tips name the Cmd key, and Ctrl+Tab switches between open saves.
- Tidier buttons, windows and tab rows, and fuller game names in Find saves.

GAMES.md lists what each screen can change.

## 0.9.18

> Saving fixes, about 90 more games, Crimson Desert

- Many screens had edits that could not be saved, or that left a save the game would not load. They are fixed, among them Silent Hill 4, Terminator Salvation, Batman: Arkham City, The Sims 3, Chrono Cross, Rain World, Nine Sols and PAYDAY 2.
- An edit the save has no room for, such as one item too many for a full bag, is now turned down with the reason. Values the game never has, such as 0 health, are refused too.
- About 90 more games got a screen of their own, among them Crimson Desert, Batman: Arkham Knight, ELEX and ELEX II, Vampire: The Masquerade - Bloodlines 2, Wartales, Coral Island and Ratchet & Clank: Rift Apart.
- Encrypted saves now open for Goat Simulator 3, Digimon Story: Time Stranger and Cyber Sleuth, Crimson Desert and Resident Evil 0 and HD Remaster.
- Switch: new screens for games such as Cadence of Hyrule, No More Heroes 3 and Advance Wars 1+2: Re-Boot Camp, and Switch saves now open on the screens of Bayonetta, FEZ, Inscryption, Minecraft Dungeons and more.
- Batman: Arkham Knight: tick off Riddler Trophies, riddles and breakable objects. Crimson Desert: change resources, items and gear refinement, with a Max crafting materials button.
- GreedFall and Pillars of Eternity: many saves that opened without their screen now open on it.

GAMES.md lists what each screen can change.

## 0.9.17

> Over 600 new game screens, a new look, easier game search

- More than 600 games got a screen of their own, among them SILENT HILL f, Avowed, Ori and the Will of the Wisps, Prince of Persia: The Lost Crown, and PlayStation classics such as Chrono Trigger and Final Fantasy VI.
- New look with dark navy panels and gold headings. Tables fit the window, keep their headings in view and are easier to read.
- Finding a game is easier. Search takes short names like bg3 and small typos, the list can be grouped by series or genre, and a save that fits several games lets you switch between their screens.
- Elden Ring and Dark Souls: change your equipped weapons, armor and talismans in Elden Ring, and pick which bonfires you can warp to in Dark Souls and Dark Souls II.
- Hollow Knight and Silksong: add maps and pins, complete the Hunter's Journal and see items by name. Hades and Hades II have much more to unlock.
- Survival games: add items by name in Core Keeper, Raft and Don't Starve, heal and train characters in Project Zomboid, and set up duplicants and geysers in Oxygen Not Included.
- PlayStation 2 saves now open for Final Fantasy X-2 and XII, Persona 4, Grand Theft Auto III and Vice City, and more cheat cartridge exports and memory cards work.
- German, French, Spanish, Italian and Brazilian Portuguese read more naturally.
- Fixed edits that were refused when saving in a range of games, among them several Nintendo 64 titles, Fallout 1 and 2 and Red Dead Redemption 2.
- The browser version now keeps the checksum right when you edit large saves.

Many more games have new edits and fixes. GAMES.md lists what each screen can change.

## 0.9.16

> Over 140 new game screens, deeper Elden Ring and Dark Souls edits, Pokémon fan games

- More than 140 games got a screen of their own, among them Grand Theft Auto V and the Definitive Edition trilogy, Final Fantasy XII, Dragon Age: Inquisition, Xenoblade Chronicles, Civilization V and VII, and Rogue Legacy 2.
- Elden Ring and Dark Souls: set up flasks, Great Rune and Ashes of War in Elden Ring. In Dark Souls II and III, add more items and gear, and item counts stop at the game's own limits.
- Persona and Monster Hunter: add and edit Personas in Persona 3 Reload, 4 Golden, 5 Royal and 5 Strikers, and add items in Monster Hunter Rise and Wilds.
- Pokémon: more to change from Red and Blue to Violet, including abilities, natures and the Pokédex. Fan games such as Infinite Fusion open on their own screens.
- Minecraft: add, swap, remove and enchant items in Java and Bedrock worlds.
- Skyrim, Fallout and The Witcher 3: Skyrim spells and perks, Fallout 4 crafting components, and adding items in The Witcher 3 and Fallout 3 and New Vegas.
- Games without a screen: search for a value of any number type, narrow it down with a second save and name what you find. More Unreal Engine, RPG Maker, Ren'Py and Godot saves open with names you can read.
- Big saves open in about half the time and use far less memory.
- Fixed several saves that were refused when saving, text shown in the wrong language and crashes on damaged files.

Many more games have new edits and fixes. GAMES.md lists what each screen can change.

## 0.9.15

> S.T.A.L.K.E.R., Fallout 1 and 2, XCOM 2 and Gran Turismo edits

- S.T.A.L.K.E.R.: edit rank and reputation, change ammo rounds, and add or remove ammo boxes.
- Fallout 1 and 2: edit the character's age.
- XCOM 2 War of the Chosen: soldiers can learn and forget abilities. The save may change size when you do.
- Gran Turismo (PlayStation): change the colour and dirtiness of garage cars.

## 0.9.14

> Fallout 4 and Skyrim, Cyberpunk 2077 perks, PAYDAY 2, OMORI

- OMORI: the snacks and toys in the other world's bag are listed by name and can be edited.
- Plants vs. Zombies: mini-game and puzzle trophies show as ticks, with Win all mini-games and Win all puzzles buttons.
- PAYDAY 2: edit unspent perk points. The perk point total moves with them, so perk decks stay put when the game loads.
- Cyberpunk 2077: the twelve milestone perks are listed by name with the level bought. They are shown only.
- Fallout 4: change the character's level and raise any S.P.E.C.I.A.L. chart perk to its top rank. No perk points are given for a level change.
- Skyrim: add base-game potions, food, ingredients, materials, arrows and bolts by name. The level now shows on more saves.

## 0.9.13

> Deeper screens for Last Epoch, Noita, Tears of the Kingdom and more

- Last Epoch: edit passive and skill points by name, and item rolls and forging potential, with a Max rolls button.
- Noita: edit each wand's stats and the uses left on its spells.
- Tears of the Kingdom: new weapon, bow, shield and armour tables with durability, bonus and fused items.
- Final Fantasy Pixel Remaster (I-VI): set each character's gear by name and see learned magic and abilities.
- Nioh 2: a Gear panel lists every weapon, armour piece, soul core and accessory with its effects. It is shown only.
- Elden Ring Nightreign: edit relics, their effects and curses, and fill each hero's vessels with relics that fit.
- Elden Ring: unlock gestures and pick the spell in each memory slot.
- Baldur's Gate, Baldur's Gate II and Icewind Dale (original editions): party gold, reputation, experience, abilities and item stacks.
- Red Dead Redemption 2: edit horse bonding, dirt and hunger, gun wear, and gold bars.
- New screens for Trimps, Cuphead, Enter the Gungeon, Etherlords, Prison Architect and Slay the Spire 2, plus many more edits in games already supported (see GAMES.md).
- Large saves, such as late-game X4, now save in a second or two, and searching the Values list is about three times faster.
- Screen readers now read a name for every checkbox and drop-down.
- Many saves that were refused after an edit, or crashed the editor when damaged, now work or fail cleanly.
- The browser version opens many more kinds of save and has every game added since its last rebuild.

For the full list of games and what each screen edits, see GAMES.md.

## 0.9.12

> Kingdom Come: Deliverance skills, Final Fantasy VIII Remastered, XCOM: Chimera Squad

- Kingdom Come: Deliverance: edit Henry's skills up to level 20, and his stats.
- XCOM: Chimera Squad: edit each agent's rank, kills, missions and stats such as Aim, HP and Will. Credits and intel aren't found yet.
- Final Fantasy VIII Remastered, and the 2000 PC release: edit gil, story progress, Triple Triad record, party experience, HP and stat bonuses, magic, Guardian Forces, the bag and cards.
- Skyrim: while the Skills panel is shown, the Skill Increases statistic follows the skills and can't be changed on its own.

## 0.9.11

> Fallout 3, New Vegas, Fallout 4 and Skyrim inventories and perks, Nioh 3

- Skyrim: edit the 18 skill levels, gold, and the count of each carried item, with about 700 items named.
- Fallout 4: new Perks, S.P.E.C.I.A.L. and Items panels, and bottle caps can be changed.
- Fallout 3 and New Vegas: new Perks and Inventory panels, and saves from a Russian Windows show names in the right letters.
- Nioh 3 has a game screen with amrita, gold, attributes and every item by name. Nioh 2 lists every item by name too.
- Persona 5 Royal: new Confidants, social stats and Items pages.
- Civilization VI: set each civilisation's gold.
- Minecraft Bedrock: world settings from level.dat, and the player's inventory from exported worlds.
- The Sims 4: swap personality traits, and pick households from a drop-down.
- Dragon Age II, GreedFall, Balatro, Don't Starve Together, Slay the Spire and Lies of P get game screens or new tabs.
- Edits that the editor refused on save now work in Dragon's Dogma: Dark Arisen, Kingdom Hearts III, Star Wars: KOTOR, Neverwinter Nights, Planescape: Torment and Infinity Engine saves.
- Ctrl+PageDown and Ctrl+PageUp step through a screen's tabs, and file notes appear in your language.
- The Max crafting materials button is removed for games whose stack size no public source states.

## 0.9.10

> Stellaris galaxy editing, Black Myth: Wukong, Persona 4 Golden

- Stellaris: a Systems tab with a galaxy map you can zoom and drag, showing systems, hyperlanes and each empire's territory, and a searchable system list.
- Stellaris: change a system's planets and moons, swap or add deposits, rename systems and bodies, and add or cut hyperlanes.
- Stellaris: add new star systems by clicking a spot on the map. A Leaders tab sets your leaders' level and age.
- Black Myth: Wukong: item counts with names, a Max crafting materials button for herbs and materials, and spirits, curios, gourds and vessels you can add.
- Persona 4 Golden: edit every Persona in use (level, experience, stats and skills) and item counts by name. Saves from the PC game now open on this screen.
- Slime Rancher: switch vacpack upgrades on or off, and change the items in the vacpack and ranch storage slots.
- Borderlands 3 profile: unlock every skin, head, ECHO theme, emote, room decoration, weapon skin and trinket.
- Tiny Tina's Wonderlands: edit hero stats, Lost Souls and the chaos level. Profile saves open too, with Skeleton Keys, Myth Rank and cosmetic unlocks.
- Hades: keepsakes show their in-game names.
- Stardew Valley: the Load menu summary updates with the save, so edited gold and name show there.
- The Max crafting materials button is now only offered for games whose stack size a public source states.

## 0.9.9

> Attack on Titan 3 is supported: money, renown, every item and the motivation points, plus Final Fantasy VII and X-2 items

- Attack on Titan 3 (A.O.T. 3): money, renown, every item by name in the inventory's tabs with a Max all button per tab (never key items), and the Bravery, Knowledge and Leadership points; the save's encryption is handled for you
- Final Fantasy X-2: item and accessory counts by name, dresspheres and garment grids
- Final Fantasy VII: item, weapon, armor and accessory counts by name and materia AP; empty save slots are no longer given a checksum when saving

## 0.9.8

> Fixes saving after unlocking Attack on Titan 2 soldiers, plus Octopath Traveler item counts

- Attack on Titan 2: unlocking soldiers saved nothing ("the new file didn't read back exactly as edited"); the pair list no longer depends on who is unlocked, so the save is written
- Octopath Traveler and Octopath Traveler II: item counts by name, and a Max crafting materials button for the concocting materials

## 0.9.7

> Attack on Titan 2: unlock the soldiers still shown as "?", plus Final Fantasy IX and XIII, Dark Souls III, Sekiro and Elden Ring updates

- Attack on Titan 2: soldiers still shown as "?" in the Camaraderie list (including the Final Battle extras) can be unlocked one by one or with an Unlock all soldiers button. Opening a soldier only shows their card; it gives no XP. Tested on one save in the game; keep a backup
- Final Fantasy IX: item counts by name and party records (frogs caught, dragons defeated, escapes, card games); the screen's note is now translated
- Final Fantasy XIII: each party member's CP, HP, strength and magic, item and upgrade component counts by name, and a Max crafting materials button for the components
- Dark Souls III: editable character name and New Game+ cycle, and ticks for bonfire areas and bosses (base game and DLC); Sekiro: the New Game+ cycle. Dark Souls III saves from early 2017 patches open for Value search only
- Elden Ring: saves from late patches whose storage box count doesn't add up now show their graces, bosses, cookbooks and map fragments again (the storage grid stays hidden and gear can't be added on such a slot)
- No Man's Sky: saves from 2026 with stray bytes in an item id open on the game screen and are written back unchanged; units, nanites and quicksilver above 2,147,483,647 are shown as the large numbers they are instead of negative ones
- Minecraft: the Java 26.x `level.dat` layout (spawn and difficulty) is recognised
- Palworld: large worlds are read with bounded memory and a character's moves, equipment and health are left unread; a world too big for the free memory says so and changes nothing
- Table headings in narrow number columns (Diablo II item tables among them) show their full text

## 0.9.6

> 80 more games (now 670+) and deeper editing for Elden Ring, Cyberpunk 2077, Palworld, Borderlands, Stardew Valley, Minecraft and The Sims 4

- New game screens include Kingdom Come: Deliverance II, Oblivion Remastered, Satisfactory, Monster Hunter Wilds, Rise and World, Dragon's Dogma 2, Resident Evil 4, Dragon Age: The Veilguard, Marvel's Midnight Suns, Hogwarts Legacy, Tears of the Kingdom, Bloodborne, Dragon Ball Xenoverse 2, Mafia III, Far Cry 4, Watch Dogs, Grand Theft Auto IV, Madden NFL 25 and 26, and many older and console games (Game Boy Advance, GameCube, Wii, SNES and PS2 memory-card saves)
- Elden Ring: cookbooks, whetblades and map fragments as ticks, an editable character name and New Game+ cycle
- Cyberpunk 2077: every stackable item in V's inventory and stash, plus level, street cred, attributes and points (from patch 2.1 on; older saves are shown only)
- Palworld: a world screen with player levels, stat points and Pal level, rank, talents, souls and passives
- Borderlands 2 and 3: edit gear levels, remove gear, copy and add gear codes; rarity and parts are read-only. Borderlands 3 profile: keys, Guardian Rank tokens, SDUs and bank gear
- Stardew Valley: professions, known recipes, Community Center bundles and mail flags
- Minecraft: player files, item components and enchantment editing
- Diablo II: items with names and properties, item level, stack size and socket edits, quests, difficulty unlock and the Resurrected shared stash
- Persona 5 Royal: choose Personas, traits and skills by name
- The Sims 4: each Sim's needs and skill levels (traits and jobs are shown only)
- No Man's Sky, Valheim, Hades and Resident Evil game screens extended; Resident Evil 2 shows item names
- Fix Cyrillic names in Bethesda and Fallout saves; Skyrim and Fallout 4 let you choose the text encoding of the save header
- Game screens fit phone widths in every language, and the layout check now runs for all 13 languages
- Monster Hunter: World opens only saves written before the Iceborne update. Keep a backup before editing

## 0.9.5

> Attack on Titan 2 camaraderie XP, base supplies and bigger gift limits

- Attack on Titan 2: camaraderie XP can be edited for each pair of soldiers
- Attack on Titan 2: base supplies can be edited, up to 999,999
- Attack on Titan 2: gifts go up to 999 and the Max button sets 999

## 0.9.4

> Pinned values, Open as, a bigger save manager, slot copy, Search everything, 13 interface languages and many data-safety fixes

- Values list: pin values and a Common edits group; File > Open as opens a file as another game; the save review has tick boxes with Tick all and Untick all
- Save manager: whole-folder backups, Check backups, Export and Import backups, and a Backup space window with age cleanup and a size limit
- Copy a slot for Final Fantasy VII, Super Mario 64, Ocarina of Time, A Link to the Past, Super Metroid, Chrono Trigger and Final Fantasy VI; found saves show who is in each one; an Xbox app save can be copied to the Steam version
- Ready-made presets, backup, restore and apply commands on the command line, portable mode and Open with
- Search everything (Ctrl+K); a Popular group and a genre filter when finding a game's saves; the theme can follow the system and the window size is remembered
- New interface languages: Russian, Korean, Traditional Chinese, Italian, Polish and Turkish (13 in all), with each language's own number style
- Number boxes group digits, do quick maths and show the real limits beside the box; header card shows last saved and play time
- Attack on Titan 2: Max button for the gifts
- Browser version: save back to the opened file in Chrome and Edge, work offline after the first visit and show loading progress
- Data safety: a same-size rewrite of the open save is detected by a hash and asked about before saving; the first-save .bak stays whole; Save anyway keeps asking after a failure; settings are written through a checked temporary file; slot copy refuses a damaged source; copying to the Steam version never writes through a link into the Xbox app's folders; unsaved changes are never dropped when backing up and starting a new game
- Layout: every game screen is checked for fit, tabs lay out when their data changes, dialogs stay inside a phone-width window and translated names fit

## 0.9.3

> Attack on Titan 2 Another Mode EXP and a first-launch update question

- Attack on Titan 2: Another Mode EXP can be edited for each character, with a Max EXP button; the game ranks characters up by itself
- Attack on Titan 2: the Training Field screen no longer has a Max button and warns that levels set by editing give no rewards
- First launch asks once whether to check for new versions (Yes by default) and remembers the answer

## 0.9.2

> Attack on Titan 2 training points and Titan Research Room

- Attack on Titan 2: Training Field is edited as points (0 to 3000) instead of levels
- Attack on Titan 2: new Titan Research Room tab with level and EXP

## 0.9.1

> Attack on Titan 2 Training Field levels and named gear

- Attack on Titan 2: Training Field levels can be edited, with a Max training button
- Attack on Titan 2: every Blade, Scabbard and ODM gear piece is named

## 0.9.0

> Every game screen now has section tabs, plus Space Engineers fixes

- Game screens: each section is its own tab, with a dot on tabs that have changes and an Advanced tab at the end (Values, Tree, Raw JSON); the tab row wraps onto more lines when there are many
- Space Engineers: credits rows are named, table steppers line up, and the app folder is ignored when checking whether the game is running

## 0.8.7

> New screens for The Witcher 2, Pillars of Eternity, Space Engineers, Voices of the Void and many more, plus Attack on Titan 2 gear editing

- New game screens: The Witcher 2, Pillars of Eternity, Space Engineers, Voices of the Void, Vampire: The Masquerade - Bloodlines, Yu-Gi-Oh! Legacy of the Duelist, Shadow of War, Dead Space 2, Just Cause 2, Invisible, Inc., Legend of Grimrock, OpenTTD, Rogue Legacy, Underrail, Dragon's Dogma: Dark Arisen, FTL, Project Zomboid, Road 96, Epic Battle Fantasy 5, Amnesia: The Dark Descent, Darkwood and Barotrauma
- Attack on Titan 2: edit, add and upgrade Blades, Scabbards and ODM gear; Equip all skills button; regiment funds stay editable when above the recorded total
- Kingdom Come: Deliverance and DOOM Eternal saves open; map chunk files are no longer mistaken for Sekiro saves
- Metal Gear Solid V: skill 48 is named Materials engineer
- Drop-down lists keep a steady size while filtering

## 0.8.6

> Raft player screen, Metal Gear Solid V research and staff upgrades, Onimusha charms

- New game screen: Raft (player file: hotbar, inventory, health, hunger, thirst, Max crafting materials)
- Metal Gear Solid V: research and development list with a Develop everything available button; Everyone to S++ also lifts the stat cap and sets the other staff stats; local material amounts shown and maxed
- Onimusha: the Charms list shows every charm with an Add button for missing ones; the unused money field is removed
- Attack on Titan 2: the unused material row is hidden
- Saves whose size bytes looked shorter than the file open on their screen, and Find my game's saves details no longer stretch

## 0.8.5

> Many more game screens, favourites on the start page, and big saves open with a progress bar

- Star games in *Find my game's saves*; favourites and recently opened games sit at the top of the start page
- A changed value shows its original on hover and has a one-click reset beside it
- The keyboard shortcut list covers tabs
- New game screens: Horizon Forbidden West, Into the Breach, Escape from Duckov, ASTLIBRA Revision, Supermarket Simulator, Monster Train 2, High on Life, Hunting Simulator 2, Destroy All Humans! (2020), Cyberdimension Neptunia, Jurassic World Evolution, Game Dev Tycoon and RollerCoaster Tycoon
- Attack on Titan 2: every crafting material and gift named, friendship points, unowned gifts and equipped skills
- Onimusha: Appearances panel for base-game sword looks, outfits and haori coats
- Borderlands 4: saves keyed to an Epic account id open
- Terraria 1.4.5 player files open again; Kerbal science sandbox saves open on the Space program screen
- Big saves open with a progress bar and a Cancel button; large Unreal saves get a full tree when memory allows
- Compare window: filter box, number changes shown, copy as text
- Saves in cloud-synced folders are labelled, and a copied Elden Ring character is checked before writing
- The save finder knows more places: OneDrive and redirected Documents, old Steam library lists, other launchers' folders, Linux and macOS folders, more Wine prefixes
- Display fixes: long labels and file names, float text, skill levels, number boxes, and titles across many screens
- A "Did it work in your game?" form on every game page

## 0.8.4

> Now available for macOS

- macOS download (Apple Silicon and Intel in one app); it is not signed by Apple, so the first launch needs right-click > Open
- The website and release notes list the macOS download, and the site picks it for Mac visitors

## 0.8.3

> Close a save in one click, and Raft saves now open on their own screen

- A visible Close save button, Ctrl+W in the File menu and the shortcuts list
- Raft: game mode, storage box stacks, learned and researched items, and a Max crafting materials button
- A Questions and ideas link in the Help menu opens the project's Discussions page

## 0.8.2

> Baldur's Gate 3 edits load in the game again

- Fixed: every Baldur's Gate 3 save edited with 0.8.1 or earlier failed to load in the game. The save's entity-store checksum is now rewritten when saving, and the packed sections use the block size the game expects
- Baldur's Gate 3: Add items is available again, and every recruited companion (including Minthara) is listed even with nothing stacked
- The save finder searches every fixed drive, uses the Windows known folders, remembers its results, and offers a new search when a remembered save is gone
- Game screens use the full window width, lists and tables keep a steady size, the Metal Gear Solid V staff table has column headings, tick boxes are square, and labels wrap on phone screens
- More of the app is translated: file notes, format names, Golden Sun Djinn and equipment texts and Bonus stat labels

## 0.8.1

- Fixed: Baldur's Gate 3 saves that were edited (gold, stack sizes, flags) could fail to load in the game ("server shutting down"); the save's packed sections are now written the way the game writes them. Adding items to Baldur's Gate 3 inventories stays hidden until an edited save is confirmed to load in the game
- Fixed: Report a problem opened a GitHub 406 page; the form now opens with the detected save type filled in
- Undo and Revert treat one press of a mass-edit button (Max crafting materials and similar) as a single step, so one Undo or Revert puts the whole batch back
- Start page game rows are an even height, the Metal Gear Solid V staff table keeps a fixed size while scrolling, and scroll lists are taller on tall windows
- Smaller downloads: release builds use whole-program optimisation and stripped symbols
- Fixed: Metal Gear Solid V: edits to staff, resources, Mother Base platforms and other packed values couldn't be saved ("didn't read back exactly as edited"); every field now saves and reads back

## 0.8.0

- Backups › Quick restore asks before restoring: it names the backup and the save it replaces, and says the save on disk is backed up first
- Delete preset asks before deleting the preset; Cancel or Escape keeps it
- Fixed: backups dated in the future (taken while the computer's clock was set ahead) made each new backup be deleted on the next save, so only one recent backup was kept; they now go first when old backups are cleared out, and show their date without an age
- The open view tab (Values, Tree, …) and the open file tab are underlined, so they stand out from the others in both themes
- Fixed: choosing Save and close when quitting with several unsaved tabs saved one tab and closed the window; it now asks about each unsaved tab. Saving is also held back while a file is still being opened
- Fixed: a save that is a link to a file elsewhere (for example in a synced folder) kept its link when saved or restored; before, the link was replaced by a plain file and the linked file was left unchanged
- Fixed: Export decoded data, and the command line's decode -o, back up a file they replace; exporting over the save itself could leave a file the game can't load, with no backup
- Fixed: when a file the game checks against its save (such as Persona 4 Golden's .binslot) can't be written, the save is put back so the two still match, in the app, when restoring a backup and on the command line; restoring no longer says it worked when that file couldn't be updated
- Messages about saving, restoring, backing up and importing say whether the file on disk was changed and what to do next; confirm buttons name what they do (Restore now, Delete permanently, Open without saving); the app says "backup" throughout
- More of the app is translated: file dialog titles, the backup list, toolbar chips, the hex view guide, keyboard shortcut list and backup ages
- Easier to read and use: text, status colours and control outlines meet contrast guidelines in the light and dark themes; changed values and warnings are marked by more than colour
- Keyboard: a focus ring shows where Tab is; confirm dialogs start on Cancel and Tab stays inside them
- Screen readers: icon buttons, switches, section headers, search boxes and value boxes have names

- Fixed: Metal Gear Solid V: The Phantom Pain saves (TPP_GAME_DATA, PERSONAL_DATA, TPP_CONFIG_DATA) opened as hex instead of the game screen
- Metal Gear Solid V: Ground Zeroes saves are decrypted for the hex view, with their checksum redone on save
- Find my game's saves also looks in The Phantom Pain's 287700\local save folder
- Phone-size windows (the Android app, a narrow browser window): the menus fold into one ☰ button so the toolbar is a single line (menu, file name, Undo, Save); game screens get a row of large section chips to swipe through and tap to jump to each part, marked when a part holds a change; header tiles sit two to a row and keep their − and + buttons; the Changes list takes the whole width
- Save shows how many changes it will write ("Save (3)"), and the Changes button sits next to it
- The note about the opened file takes one line under the toolbar (More shows all of it); Dismiss hides it for every file with the same note, and View › Show the note about this file brings it back

- Light theme: text boxes have an outline, changed values and the unsaved-changes count are readable on white, the open Changes button no longer shows white text on a pale background, and switches that are off are visible
- Windows and dialogs have more room inside their edges (phone-width screens keep the narrow margin)
- The − and + buttons next to number boxes are as tall as the box, so they are easier to hit
- Values view without the Windows icon font (Linux, macOS, browser): section headers show drawn arrows instead of the letters "v" and ">", and the revert button says "Revert" in the chosen language
- Game screens: a value shown both in the header tile and in a panel no longer shares one text box's focus between the two
- Game screens: panels side by side switch to fewer columns when their rows don't fit, instead of running under the next panel and hiding its − and + buttons
- The toolbar wraps onto a second line when a long file name, game name or translation doesn't fit, instead of drawing the Changes button over the format label; the game screen's find box is wide enough for its translated hint
- Start page, toolbar labels and the backup folder text in Preferences are translated; "Label: text" lines wrap evenly; the start page no longer shows a "Common places…" heading with nothing under it
- Divinity: Original Sin 2: a character without attributes in the save says so instead of showing an empty Attributes panel
- Find my game's saves: each game's description (what can be edited, where its saves are, the file names) is now shown in the chosen language
- Values view: the list of values is built about twice as fast and takes well under half the memory for very large saves (half a million values), so loading, saving and edits that rebuild it are quicker
- Total War campaign saves open about 30% faster
- Number boxes: Up and Down arrows step the value by 1 while the box has focus (Shift: 10), within the field's allowed range
- Long drop-down lists (hundreds of items) only draw the rows in view, so they open instantly; Find my game's saves shows the first 60 saves of a game with a "Show all" link
- Find my game's saves: hovering the search box explains that words in any order and short names work
- Saving a large file no longer freezes the window: files over 256 KB (or with 20,000 values or more) are written, backed up and verified in the background behind a "Saving the file" box, nothing can be edited meanwhile, closing the window waits for the save to finish, and the Values list is no longer rebuilt after a save that leaves it the same
- Opening is faster still: more format checks turn a file down from its first bytes, and a large JSON save is read once instead of up to five times (a 23 MB save opens in about a quarter of the time)
- Faster opening: the checks that work out which game a file belongs to now look at its first bytes before doing the expensive work, so large saves open sooner; files over 256 KB open in the background and the window stays responsive
- Find my game's saves: the search box understands words in any order and short names (bg3, gta5, ff7, botw); the list of found saves is no longer worked out again on every frame
- Changes panel and unsaved-changes tracking are much faster after large bulk edits; the panel lists the first 300 changes and says so
- Status messages, hints and labels that were English-only are now translated into all six languages
- Fixed: importing values into a structured save did not mark it as changed; some saves (Star Wars Jedi: Fallen Order, Gothic 2) were mistaken for Dragon Quest Builders 2 data
- Optional new-version alert: Preferences › Tell me when a new version is out (off by default) checks GitHub for the latest release at startup and shows a dismissible banner with a download link; Help › Check for a new version does it once on demand. Only the request for the public latest-release page is sent

## 0.7.0

- New game screens: Kingdom Rush, Frontiers, Origins, Alliance TD and Vengeance (gems, difficulty, upgrades, heroes); Lua saves in the local-variable form open
- New game screens: Sea of Stars (level, experience, gold, deaths; .NET length-prefixed JSON opened) and The Messenger (play time, deaths, New Game Plus; scrambled text opened)
- Sonic Adventure 2 (PC): game screen for the Chao garden file (stat levels and points of every Chao), with its checksum rewritten
- Tales of Vesperia: Definitive Edition (PC): game screen (gald and the level, experience, HP, TP and stats of all nine characters)
- New game screens: Darksiders Genesis (souls, coins, keys, shards), Journey to the Savage Planet (stash resources with Max crafting materials), My Hero One's Justice and My Hero One's Justice 2 (cash, hero coins), Vikings: Wolves of Midgard (gold, iron, steel, blood, jotunjarn and ores)
- Batman: Arkham City (PC): game screen (difficulty, experience, player level, upgrades bought for Batman and Catwoman); the LZO-packed save is unpacked and packed again
- Grand Theft Auto: San Andreas (2005 PC release): game screen (money, health and armor, body stats, skills, weapons and ammunition, story line, options), with the save checksum rewritten
- Single Player Tarkov (SPT): game screen for profile files (level, experience, skills, trader standing, health, currency stacks)
- New game screens for ten Assassin's Creed games, from Brotherhood to Odyssey: money, Creed Points (Unity), XP and ability points (Origins, Odyssey), crafting materials with Max crafting materials (Black Flag, Rogue, Syndicate, Odyssey), trade goods and ammunition. The saves are unscrambled with the key worked out from the file, unpacked and packed again with their block checks
- New game screens: The Elder Scrolls III: Morrowind and IV: Oblivion (level, gold, attributes, skills, vitals; Morrowind also the inventory counts)
- New game screens: WorldBox (units and village resources), Core Keeper (skills, coins, inventory), HoloCure (HoloCoins and upgrades), Potion Craft (gold, popularity, karma, inventory with Max crafting materials), World War Z (currency, coins, level, class perks), Roboquest (wrenches, difficulty, statistics), Car Mechanic Simulator 2018 (money, level, experience), The Long Drive (vitals and trip), and Total War: Warhammer, Attila and Thrones of Britannia treasuries
- More game screens: Borderlands (2009) and the Enhanced edition (level, experience, skill points, money, skills, ammunition), The Evil Within (green gel, trap parts, weapon and stat upgrades from inventory.zwei), Wreckfest (credits, experience and fame from career.cres, unpacked and packed again), Generation Zero (skill points, experience, level, inventory amounts, resource store and safehouse storage with Max crafting materials), NieR Replicant (health, level, experience, money, recovery items, materials with Max crafting materials per slot), Devil May Cry 1 from the HD Collection (orbs and play time per slot) and Mewgenics (house gold and food, adventure coins, day); Bloodstained: Ritual of the Night saves now open (decoded, with its trailing block kept) in Values and Tree
- JSON saves with bare `Infinity` or `NaN` numbers (Unity and .NET writers) now open and are written back unchanged
- Find my game's saves: long game names are shortened (full name on hover) so the badge never overlaps the details, the right-hand side scrolls as a whole and starts at the top for each game, and the window uses its full width
- Scrolling a list or table inside a screen stays in that list at its top and bottom instead of scrolling the page; column headings of the long tables (XCOM, XCOM 2, Final Fantasy VII Remake materia) stay visible while scrolling
- Number boxes in tables are wide enough for their value (decimals were cut off); on phone-width screens the -/+ buttons give way instead of running off the edge
- Fixed a crash when opening some text saves with non-English characters near the start
- West of Loathing: game screen (meat, level, experience, stats, skills and perks, inventory)
- Shape of Dreams: game screen (stardust, mastery and traveler records)
- Travellers Rest: game screen (money, upgrades, inventory)
- Youtubers Life: game screen (money, channel, youtuber skills)
- Luck be a Landlord: game screen (coins, tokens, rent); Godot JSON-lines saves open as one object keyed by each node's path
- Touhou Luna Nights: game screen (gold, level, gems, upgrades); saves made of one base64 value per line open as a list
- EVERSPACE: game screen (DNA fragments, records, perks)
- Streets of Rogue: game screen (nuggets, unlocks)
- Ys VIII: Lacrimosa of DANA: game screen (play time, equipment, item counts)
- Dragon Quest XI S: game screen (party stats, item bags), with the save's encryption opened
- Dynasty Warriors 8: Xtreme Legends, One Piece: Pirate Warriors 3 and 4, Persona 5 Strikers: game screens, with the Koei Tecmo save encryption opened
- Torchlight III: game screen (character traits, gear), with the JSON text inside the Unreal save opened
- Dragon Ball Xenoverse: game screen (custom characters)
- Chronicon: game screen (level, free skill and mastery points), with the hex-text character opened as bytes
- Sword Art Online: Fatal Bullet: game screen (inventory quantities), with the encrypted save opened and re-sealed
- Gothic and Gothic II: game screen (script variables and dialogue flags)
- Dragon Quest Builders 2: game screen (builder stats, mini medals, pockets and bag), with the compressed data opened and re-sealed

## 0.6.1

- Windows: the C runtime is now built into the program, so it starts without the Visual C++ Redistributable (fixes the "VCRUNTIME140.dll was not found" error)
- Download file names now include the version, e.g. UniversalSaveEditor-0.6.1-windows-x64.exe

## 0.6.0

### New game screens
- Final Fantasy XVI: gil, Ability Points, consumables and materials with Max crafting materials (the save's archive is read with the compression dictionary from your own installed game)
- Dishonored (coins), Dishonored 2 (Raw Whalebone with Max crafting materials, runes, ammunition) and Deathloop (Residuum, stress, loop progress)
- Pokémon Infinite Fusion: trainer, badges, difficulty, party and PC Pokémon, bag
- Red Dead Redemption and Red Dead Redemption 2 (PC): money, honor, cores, camp funds, satchel supplies, horses, statistics; RDR2 also has story challenge ranks and compendium ticks
- Final Fantasy Resonance: Gil, characters, Visions, items and artifacts
- Atomic Heart (crafting materials with a max button, neuropolymer), Deus Ex: Mankind Divided (credits, Praxis kits, crafting parts, ammo), World of Horror (unlocks, last run, settings)
- Story flags and choices for Baldur's Gate 3, Pathfinder: Kingmaker, The Witcher 3, Fallout: New Vegas and Golden Sun

### Experimental
- Red Dead Redemption 2: adding supplies the satchel lacks is experimental; keep a backup

### Value editing and game screens
- Numbers show the range the save accepts on hover; a right-click menu on every value (copy value, name or path, set to minimum or maximum, revert, show in Tree)
- The Tree has a filter box; game screens have a find box (Ctrl+F) that highlights and scrolls to a label
- Save-wide buttons on game screens are gathered in one Quick actions strip
- Short risk notes on hover and in the save confirmation; read-only values give a reason
- Slay the Spire's add box offers the ids already in the save
- Skyrim and Fallout 4 saves show character, level and place in the save finder

### Clearer interface
- Arrows, the remove button and other symbols no longer show as empty boxes on Linux, macOS, Android and in the browser
- Escape closes dialogs; File has Reload from disk and Close file; View has Review changes before saving
- The Backups menu says each thing once (Back up now, Backups for this save, Quick restore); the backup folder setting is in the save manager
- Menu shortcuts line up; recent files show their folder; greyed-out Tools items say why
- The file-type chip names the game on saves that are plain JSON or XML
- Long notes about an opened file show under the toolbar instead of being cut off in the status bar
- A reminder about Steam Cloud after saving a file in a Steam userdata folder
- Number boxes fit their value; big numbers lose the -/+ buttons, Shift and Ctrl step by 10 and 100
- Game screens no longer run slightly wider than the window; Slay the Spire and Diablo II columns are labelled

### Tools for games without a screen
- Bulk edit in the Values tab: tick values (or all a search shows) and set, add to or multiply them in one step
- Presets: keep a set of changes and make them again on another save or slot (Tools › Presets, Changes panel)
- Names given to values in the hex view can become a template for every save of the game, and can be exported and imported
- The hex view has a step-by-step guide for finding a value, and the search can refine by itself each time the game saves
- Copy the list of changes as text (Edit menu, Changes panel)

### Safer saving and an easier start
- Saving stops and asks when the save changed on disk since it was opened (the game autosaved, cloud sync): reload, save anyway (the newer file is backed up first) or cancel; a notice with Reload appears when you come back to the window
- Failures show as a red banner under the toolbar until dismissed
- Japanese, Chinese and Korean names show with the system's fonts on Windows, Linux and macOS
- The start page lists Your games: games whose saves were found, newest first, one click to open; Find my game's saves is the main button
- Find my game's saves lists the games found on this computer first, can hide the rest, and shows a Screen, Values or Hex badge per game with a filter
- Edit › Preferences (theme, zoom, review before saving, the hex-view guide, how many automatic backups to keep, backup folder) and a Help menu (shortcuts, supported games, website, Report a problem, Request a game, licences, About)
- Issue forms on GitHub for save problems and game requests
- Dialogs and the save manager fit narrow windows

### Languages
- The interface is in English, German, Spanish, French, Brazilian Portuguese, Japanese and Simplified Chinese; it follows the system language, and Edit › Preferences › Language changes it

### Several saves at once
- Open several saves in tabs; each keeps its own changes and undo history
- Copy a value or a whole group (an inventory, a character) and paste it into another save

### Installing
- Scoop manifest for Windows, and a note on the SmartScreen warning for new downloads

## 0.5.1

### New game screens
- Sleeping Dogs: Definitive Edition, Horizon Zero Dawn, Judgment, Yakuza Kiwami 3 and Dark Ties
- Subnautica 2, Saints Row IV, Slime Rancher, Stellar Blade, Pragmata, Wandering Sword, Fable: The Lost Chapters, The Planet Crafter
- Stud wallets for more LEGO games: Marvel Super Heroes 1 and 2, The Lord of the Rings, The Hobbit, Jurassic World, Batman 3, The Force Awakens, The Incredibles, DC Super-Villains

### Existing games expanded
- Watch Dogs 2 opens every progress save; Jedi: Survivor uses the Jedi screen
- Death Stranding shows and edits likes received
- Onimusha: Max crafting materials only changes the save slot on screen

### Features
- Releases include SHA256SUMS.txt for checking downloads

## 0.5.0

### New game screens
- Metal Gear Solid V: The Phantom Pain (decrypts the save; GMP, heroism, staff, resources, Mother Base and FOB), Tiny Tina's Wonderlands, Euro Truck Simulator 2 and American Truck Simulator, X4: Foundations, Total War: Warhammer II and Troy
- Mortal Shell and Mortal Shell II, Shadow Warrior 2, Everspace 2, Moonlighter, Wasteland 2, ATOM RPG, Ori and the Blind Forest, OMORI, ENDER LILIES
- Warhammer 40,000: Mechanicus, Mutant Year Zero, Car Mechanic Simulator 2021, Medieval Dynasty, For The King, Resident Evil 5 (Steam), Anno 1800
- Lies of P, Tokyo Xtreme Racer, Dave the Diver, My Summer Car, ULTRAKILL, RPG Maker XP games, Divinity: Original Sin Enhanced Edition
- Alpha Protocol, Drakensang, Salt and Sanctuary, theHunter: Call of the Wild, BeamNG.drive, The Forest
- Yakuza 3, 4 and 5 Remastered, Like a Dragon: Ishin! and Gaiden, Tyranny, Death Stranding facility stocks
- Star Wars Jedi: Fallen Order, Saints Row: The Third, Watch Dogs 2
- LEGO stud counters and wallets: Star Wars (2005), The Complete Saga, III, The Skywalker Saga, Batman 1 and 2, Indiana Jones 1 and 2, Harry Potter 1-7, Pirates of the Caribbean, City Undercover

### Existing games expanded
- Difficulty selectors for Minecraft, Grim Dawn, Torchlight II and Half-Life
- Baldur's Gate 3 gold and item stack sizes; KOTOR story variables; Original Sin item stacks
- Max crafting materials now uses each game's own cap (Death Stranding 2, Metro Exodus, MGSV plants); Onimusha upgrade materials added to slots that lack them
- Unreal saves: UE 4.25 timestamp headers and UE 5 save-object lists; UTF-16 JSON without a byte-order mark

### Features
- The save manager has its own Backups menu

## 0.4.0

### New game screens
- Persona 3 Reload and Persona 3 Portable; Celeste; Sons of the Forest clock and weather
- The Sims 4 households; Deep Rock Galactic: Survivor
- Kingdom Hearts III, Trails to Azure / Ao no Kiseki KAI, Trails in the Sky 1st Chapter, Rune Factory 4 Special, FANTASIAN Neo Dimension
- Final Fantasy XIII (PC), Final Fantasy VIII Remastered and Pixel Remaster I-VI, Tales of Symphonia, GTA III and Vice City
- Warhammer 40,000: Rogue Trader, BioShock Infinite, Prey (2017), Ace Combat 8, Stellar Blade
- SnowRunner garage, Space Haven fleet, Terra Invicta factions, Bitburner, Prison Architect, Sonic Mania, Need for Speed: Most Wanted (2005)
- FF7 Remake and Rebirth: gil, inventory and materia; Kenshi squad stats; Cave Story+ and Cave Story
- Many more catalog entries (Kerbal Space Program, The Long Dark, Satisfactory, Civilization VII, Astroneer and others); about 265 games in total

### Features
- Save manager (its own Backups menu next to File, Edit, View and Tools): automatic and named backups stored next to the save, restore with a backup of the current file first, and set a save aside to start a new game
- Verified writes: backups and restores go to a temporary file, are flushed, read back and checked before anything is replaced; an unreadable save is never overwritten
- Console cheat patches (Save Wizard and script-engine patch files) with a Tools window and `patch` command
- Single PS1/PS2/PS3 save files (.mcs, .psx, .psu, .max, .cbs, .xps/.sps, .psv), Dreamcast and Sega Saturn saves, encrypted console saves through their patch codes
- Templates: a JSON file per unknown game names its values and checksum
- Keyed JSON, CBOR, Snappy, Unreal multi-section and typed-tree saves open as values; keyed-JSON games such as Megabonk and Eiyuden Chronicle

## 0.3.0

### New game screens
- LEGO Batman: Legacy of the Dark Knight (decrypts the save; studs screen)
- The Sims (2000) / Legacy Collection and The Sims 2: families, funds, skills and personality
- Plants vs. Zombies (Game of the Year): money, shop, Survival progress, Zen Garden
- Nioh 1-3, Wo Long, Fatal Frame II Remake, Stranger of Paradise (own-key decrypt and re-encrypt)
- Monster Hunter Rise (Steam) and Resident Evil 4 (2023): encrypted saves read and written
- Fallout 3 and New Vegas, NieR:Automata, Yakuza 6, Clair Obscur: Expedition 33
- Half-Life: Alyx, Black Mesa, Dead Rising 1/2/Off the Record, Cuphead, Antimatter Dimensions
- Schedule I, Sons of the Forest, Death Must Die, Deep Rock Galactic, Cult of the Lamb, Fallout Shelter
- Phasmophobia, Lethal Company, R.E.P.O.
- Paradox ironman (binary) saves edited in place: Europa Universalis IV/V, Crusader Kings II/III, Hearts of Iron IV, Victoria 3, Imperator: Rome
- Catalog additions: Against the Storm, Brotato, Farming Simulator 25, Kingdom Two Crowns, Quasimorph, Risk of Rain Returns, The Planet Crafter, Touhou Mystia's Izakaya

### Existing games expanded
- Max crafting materials button on many more screens
- FFX abilities, items and arena; Fallout 1/2 perks and traits; Wasteland 3 reputation; Diablo II waypoints; Grim Dawn factions; Pokémon Gen III badges
- Mass Effect story flags, Golden Sun Djinn, Borderlands 2 storage, KOTOR and Neverwinter Nights item stacks
- RPG Maker party inventory, Hollow Knight spells and stag stations, Stardew friendships and backpack
- Slay the Spire add/remove, Undertale route flags, Lethal Company ship items, RimWorld stockpiles

### Features
- Command line: info, list, get, set, decode, encode and games, with JSON output, verification and backups
- Value search: unknown-value, range and compare scans
- Checksum finder: locate and rewrite a CRC, sum or hash in unknown saves
- Change the Steam account in a save
- Backups: named permanent copies, chosen folder, compare versions, import edited data back
- Emulator memory cards (PlayStation, PS2, DeSmuME .dsv), Xbox app / Game Pass containers
- Flash .sol, Haxe (OpenFL, HaxeFlixel), Unity PlayerPrefs, Unreal maps and sets, Dead Cells container
- Select game finds saves in Proton and Wine prefixes (Linux, Steam Deck)
- Android APK is no longer distributed; its source and build steps stay in the repo

## 0.2.0
Earlier release.
