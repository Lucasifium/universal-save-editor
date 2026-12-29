//! Game series: which games of the list belong together, and the short words players use for a
//! series ("gta", "ff"). Used by the game search, the "By series" list and the website.

/// One series: its name, how its games' names start, and short words that stand for it.
pub struct Series {
    pub name: &'static str,
    /// Beginnings of game names, each ending where a word does.
    pub starts: &'static [&'static str],
    /// Words that mean the series when typed in a search box, written the way `fold` leaves them.
    pub short: &'static [&'static str],
}

const fn s(name: &'static str, starts: &'static [&'static str], short: &'static [&'static str]) -> Series {
    Series { name, starts, short }
}

/// Every series with two or more games in the list, in alphabetical order.
pub const SERIES: &[Series] = &[
    s(".hack", &[".hack", ".hack//G.U."], &[]),
    s("18 Wheels of Steel", &["18 Wheels of Steel"], &["wos"]),
    s("Agatha Christie", &["And Then There Were None", "Murder on the Orient Express", "Evil Under the Sun"], &[]),
    s("Age of Pirates and Sea Dogs", &["Age of Pirates", "Age of Pirates 2", "Sea Dogs", "Caribbean Legend"], &[]),
    s("Aliens", &["Aliens"], &[]),
    s("Animal Crossing", &["Animal Crossing"], &["ac"]),
    s("Anno", &["Anno"], &[]),
    s("Assassin's Creed", &["Assassin's Creed"], &["ac", "asscreed"]),
    s("Atelier", &["Atelier"], &[]),
    s("Attack on Titan", &["Attack on Titan"], &["aot", "snk"]),
    s("Avatar", &["Avatar"], &[]),
    s("Axiom Verge", &["Axiom Verge"], &[]),
    s("Baldur's Gate", &["Baldur's Gate"], &["bg"]),
    s("Banjo-Kazooie", &["Banjo-Kazooie", "Banjo-Tooie"], &["bk"]),
    s("Batman", &["Batman", "LEGO Batman", "LEGO Batman 2", "LEGO Batman 3", "Gotham Knights"], &[]),
    s("BioShock", &["BioShock"], &["bs"]),
    s("Blasphemous", &["Blasphemous"], &[]),
    s("BONEWORKS", &["BONELAB", "BONEWORKS"], &[]),
    s("Borderlands", &["Borderlands", "Tiny Tina's Wonderlands"], &["bl"]),
    s("Bus Simulator", &["Bus Simulator"], &[]),
    s("Call of Duty", &["Call of Duty"], &["cod"]),
    s("Car Mechanic Simulator", &["Car Mechanic Simulator"], &["cms"]),
    s("Carmageddon", &["Carmageddon"], &[]),
    s("Castlevania", &["Castlevania", "Bloodstained"], &["cv"]),
    s("Chrono", &["Chrono Trigger", "Chrono Cross"], &["ct"]),
    s("Civilization", &["Civilization", "Sid Meier's Civilization", "Sid Meier's Colonization"], &["civ", "civilisation"]),
    s("Command & Conquer", &["Command & Conquer"], &["cnc", "cc", "ra"]),
    s("Control", &["Control", "CONTROL Resonant"], &[]),
    s("Crash Bandicoot", &["Crash Bandicoot", "Crash Team Racing"], &["ctr"]),
    s("Crusader Kings", &["Crusader Kings"], &["ck"]),
    s("Crysis", &["Crysis"], &[]),
    s("Dakar", &["Dakar"], &[]),
    s("Dark Souls", &["Dark Souls"], &["ds", "dks", "souls"]),
    s("Darkest Dungeon", &["Darkest Dungeon"], &["dd"]),
    s("Darksiders", &["Darksiders"], &["ds"]),
    s("Dead Island", &["Dead Island"], &["di"]),
    s("Dead Rising", &["Dead Rising"], &["dr"]),
    s("Dead Space", &["Dead Space"], &["ds"]),
    s("Death Stranding", &["Death Stranding"], &["ds"]),
    s("Deep Rock Galactic", &["Deep Rock Galactic"], &["drg"]),
    s("Destroy All Humans!", &["Destroy All Humans"], &["dah"]),
    s("Deus Ex", &["Deus Ex"], &["dx"]),
    s("Devil May Cry", &["Devil May Cry"], &["dmc"]),
    s("Diablo", &["Diablo"], &["d"]),
    s("Disciples", &["Disciples"], &[]),
    s("Dishonored", &["Dishonored", "Deathloop"], &["dh"]),
    s("Divinity", &["Divinity", "Divine Divinity"], &[]),
    s("Don't Starve", &["Don't Starve"], &["ds"]),
    s("Donkey Kong", &["Donkey Kong", "Diddy Kong Racing"], &["dk", "dkc"]),
    s("Doom", &["Doom", "DOOM"], &[]),
    s("Double Dragon", &["Double Dragon"], &[]),
    s("Dragon Age", &["Dragon Age"], &["da"]),
    s("Dragon Ball", &["Dragon Ball"], &["db", "dbz", "dbx"]),
    s("Dragon Quest", &["Dragon Quest"], &["dq", "dqb"]),
    s("Dragon's Dogma", &["Dragon's Dogma"], &["dd"]),
    s("Drakensang", &["Drakensang"], &[]),
    s("Duke Nukem", &["Duke Nukem"], &["dn", "duke"]),
    s("Dungeon Siege", &["Dungeon Siege"], &["ds"]),
    s("Dying Light", &["Dying Light"], &["dl"]),
    s("Dynasty Warriors", &["Dynasty Warriors", "Warriors Orochi", "Samurai Warriors", "Warriors All-Stars"], &["dw", "musou"]),
    s("Elden Ring", &["Elden Ring"], &["er"]),
    s("Europa Universalis", &["Europa Universalis"], &["eu"]),
    s("Everspace", &["EVERSPACE", "Everspace"], &[]),
    s("Fable", &["Fable"], &[]),
    s("Fallout", &["Fallout"], &["fo"]),
    s("Far Cry", &["Far Cry"], &["fc"]),
    s("Farming Simulator", &["Farming Simulator"], &["fs", "ls"]),
    s("Final Fantasy", &["Final Fantasy", "Crisis Core", "Stranger of Paradise", "Theatrhythm Final Fantasy"], &["ff"]),
    s("Fire Emblem", &["Fire Emblem"], &["fe"]),
    s("Five Nights at Freddy's", &["Five Nights at Freddy's", "FNaF World", "Ultimate Custom Night"], &["fnaf"]),
    s("For the King", &["For The King", "For the King"], &["ftk"]),
    s("Gas Guzzlers", &["Gas Guzzlers"], &[]),
    s("Ghost Recon", &["Ghost Recon", "Tom Clancy's Ghost Recon"], &["gr"]),
    s("God of War", &["God of War"], &["gow"]),
    s("Goemon", &["Goemon's Great Adventure", "Mystical Ninja Starring Goemon"], &["goemon"]),
    s("Golden Sun", &["Golden Sun"], &["gs"]),
    s("Gothic", &["Gothic"], &[]),
    s("Grand Theft Auto", &["Grand Theft Auto"], &["gta"]),
    s("Grandia", &["Grandia"], &[]),
    s("Hades", &["Hades"], &[]),
    s("Half-Life", &["Half-Life", "Black Mesa"], &["hl"]),
    s("Harry Potter", &["Harry Potter", "LEGO Harry Potter", "Hogwarts Legacy"], &["hp"]),
    s("Heretic and Hexen", &["Heretic", "Hexen"], &[]),
    s("Heroes of Might and Magic", &["Heroes of Might and Magic", "Might and Magic", "Might and Magic VI", "Dark Messiah of Might and Magic"], &["homm", "heroes", "mm"]),
    s("Hollow Knight", &["Hollow Knight"], &["hk"]),
    s("Horizon", &["Horizon Zero Dawn", "Horizon Forbidden West"], &["hzd", "hfw"]),
    s("Horizon Chase", &["Horizon Chase"], &[]),
    s("Hot Wheels", &["Hot Wheels"], &["hw"]),
    s("Hotline Miami", &["Hotline Miami"], &["hm"]),
    s("Icarus", &["ICARUS"], &[]),
    s("Icewind Dale", &["Icewind Dale"], &["iwd", "id"]),
    s("Jagged Alliance", &["Jagged Alliance"], &["ja"]),
    s("John Deere", &["John Deere"], &[]),
    s("Judgment", &["Judgment", "Lost Judgment"], &[]),
    s("Jurassic World Evolution", &["Jurassic World Evolution"], &["jwe"]),
    s("Kingdom Come: Deliverance", &["Kingdom Come: Deliverance"], &["kcd"]),
    s("Kingdom Hearts", &["Kingdom Hearts"], &["kh"]),
    s("Kingdom Rush", &["Kingdom Rush", "Legends of Kingdom Rush"], &["kr"]),
    s("Kingdoms of Amalur", &["Kingdoms of Amalur"], &["koa"]),
    s("Kirby", &["Kirby", "Kirby's Adventure", "Super Kirby Clash", "Team Kirby Clash"], &[]),
    s("Legend of Grimrock", &["Legend of Grimrock"], &["log"]),
    s("LEGO", &["LEGO", "The LEGO NINJAGO Movie Video Game"], &["tt"]),
    s("Mafia", &["Mafia"], &[]),
    s("Mana", &["Legend of Mana", "Secret of Mana", "Trials of Mana", "Mystic Quest"], &["seiken", "mana"]),
    s("Mario", &["Mario", "Super Mario", "Paper Mario", "Luigi's Mansion", "Wario Land", "Yoshi's Story"], &["mk", "sm"]),
    s("Marvel's Spider-Man", &["Marvel's Spider-Man"], &["spidey", "msm"]),
    s("Mass Effect", &["Mass Effect"], &["me", "mele"]),
    s("MechWarrior", &["MechWarrior", "MechCommander"], &["mw", "battletech"]),
    s("Metal Gear Solid", &["Metal Gear Solid"], &["mgs"]),
    s("Metro", &["Metro 2033", "Metro Exodus", "Metro: Last Light"], &[]),
    s("Metroid", &["Metroid", "Super Metroid"], &[]),
    s("Minecraft", &["Minecraft"], &["mc"]),
    s("Monster Hunter", &["Monster Hunter"], &["mh"]),
    s("Monster Train", &["Monster Train"], &["mt"]),
    s("Mortal Shell", &["Mortal Shell"], &["ms"]),
    s("Mount & Blade", &["Mount & Blade"], &["mnb", "mb"]),
    s("My Hero One's Justice", &["My Hero One's Justice"], &["mhoj", "mha"]),
    s("Need for Speed", &["Need for Speed"], &["nfs"]),
    s("Neptunia", &["Hyperdimension Neptunia", "Megadimension Neptunia", "Cyberdimension Neptunia", "Superdimension Neptune"], &["nep", "neptunia", "hdn"]),
    s("Ni no Kuni", &["Ni no Kuni"], &["nnk"]),
    s("NieR", &["NieR"], &[]),
    s("Ninja Gaiden", &["Ninja Gaiden"], &["ng"]),
    s("Nioh", &["Nioh"], &[]),
    s("Octopath Traveler", &["Octopath Traveler"], &["ot"]),
    s("Oddworld", &["Oddworld"], &[]),
    s("One Piece: Pirate Warriors", &["One Piece: Pirate Warriors"], &["oppw", "pw"]),
    s("Overlord", &["Overlord"], &[]),
    s("Painkiller", &["Painkiller"], &[]),
    s("Pathfinder", &["Pathfinder"], &["pf"]),
    s("PAYDAY", &["PAYDAY"], &["pd"]),
    s("Penumbra and Amnesia", &["Penumbra", "Amnesia"], &[]),
    s("Persona", &["Persona"], &["p", "smt"]),
    s("Pillars of Eternity", &["Pillars of Eternity"], &["poe"]),
    s("Pokémon", &["Pokémon"], &["pkmn", "poke"]),
    s("Postal", &["Postal", "POSTAL"], &[]),
    s("Psychonauts", &["Psychonauts"], &[]),
    s("Quake", &["Quake"], &["q"]),
    s("Rayman", &["Rayman"], &[]),
    s("Realms of Arkania", &["Realms of Arkania"], &["roa", "dsa"]),
    s("Red Dead Redemption", &["Red Dead Redemption"], &["rdr"]),
    s("Remnant", &["Remnant"], &[]),
    s("Resident Evil", &["Resident Evil"], &["re", "resi", "biohazard", "bio"]),
    s("RIDE", &["RIDE"], &[]),
    s("Risen", &["Risen"], &[]),
    s("Risk of Rain", &["Risk of Rain"], &["ror"]),
    s("River City", &["River City Girls"], &["rcg"]),
    s("Rogue Legacy", &["Rogue Legacy"], &["rl"]),
    s("RollerCoaster Tycoon", &["RollerCoaster Tycoon"], &["rct"]),
    s("RPG Maker", &["RPG Maker"], &["rm", "rpgm"]),
    s("Rune", &["Rune Classic", "Rune II"], &[]),
    s("S.T.A.L.K.E.R.", &["S.T.A.L.K.E.R."], &[]),
    s("Saints Row", &["Saints Row"], &["sr"]),
    s("Savage Planet", &["Journey to the Savage Planet", "Revenge of the Savage Planet"], &[]),
    s("Serious Sam", &["Serious Sam"], &["ss"]),
    s("Shadow Warrior", &["Shadow Warrior"], &["sw"]),
    s("Shadowrun", &["Shadowrun"], &["sr"]),
    s("Shenmue", &["Shenmue"], &[]),
    s("Shining", &["Shining Force", "Shining the Holy Ark", "Shining Resonance"], &["sf"]),
    s("Silent Hill", &["Silent Hill"], &["sh"]),
    s("SimCity", &["SimCity"], &["sc"]),
    s("Slay the Spire", &["Slay the Spire"], &["sts"]),
    s("Slime Rancher", &["Slime Rancher"], &["sr"]),
    s("Sniper Ghost Warrior", &["Sniper Ghost Warrior", "Sniper: Ghost Warrior"], &["sgw"]),
    s("Sonic", &["Sonic"], &[]),
    s("Spelunky", &["Spelunky"], &[]),
    s("SpongeBob SquarePants", &["SpongeBob SquarePants"], &["bfbb"]),
    s("Star Trek", &["Star Trek"], &["st"]),
    s("Star Wars", &["Star Wars", "Star Wars Jedi", "LEGO Star Wars", "LEGO Star Wars II", "LEGO Star Wars III"], &["sw"]),
    s("Subnautica", &["Subnautica"], &["sn"]),
    s("Super Smash Bros.", &["Super Smash Bros"], &["ssb", "smash"]),
    s("Supraland", &["Supraland"], &[]),
    s("System Shock", &["System Shock"], &["ss"]),
    s("Tales of", &["Tales of Phantasia", "Tales of Symphonia", "Tales of Vesperia"], &[]),
    s("Tekken", &["Tekken"], &["tk"]),
    s("Terminator", &["Terminator"], &[]),
    s("Terraria", &["Terraria"], &[]),
    s("The Banner Saga", &["The Banner Saga"], &["tbs"]),
    s("The Elder Scrolls", &["The Elder Scrolls", "An Elder Scrolls Legend", "Skyrim", "Enderal"], &["tes", "elder"]),
    s("The Last of Us", &["The Last of Us"], &["tlou"]),
    s("The Legend of Heroes: Trails", &["The Legend of Heroes", "Trails from Zero", "Trails in the Sky", "Trails to Azure"], &["trails", "kiseki", "loh", "eiyuu"]),
    s("The Legend of Zelda", &["The Legend of Zelda"], &["loz", "tloz", "zelda"]),
    s("The Sims", &["The Sims"], &["ts", "sims"]),
    s("The Witcher", &["The Witcher"], &["w", "tw", "witcher"]),
    s("Thief", &["Thief Gold", "Thief II"], &[]),
    s("This Is the Police", &["This Is the Police"], &["titp"]),
    s("Titan Quest", &["Titan Quest"], &["tq"]),
    s("Tomb Raider", &["Tomb Raider", "Rise of the Tomb Raider", "Shadow of the Tomb Raider"], &["tr", "lara"]),
    s("Tony Hawk", &["Tony Hawk's"], &["thps", "th"]),
    s("Torchlight", &["Torchlight"], &["tl"]),
    s("Total War", &["Total War", "A Total War Saga", "Total War Saga", "Empire: Total War", "Napoleon: Total War"], &["tw"]),
    s("Touhou", &["Touhou", "The Disappearing of Gensokyo"], &[]),
    s("Tropico", &["Tropico"], &[]),
    s("Truck Simulator", &["American Truck Simulator", "Euro Truck Simulator"], &["ets", "ats"]),
    s("Two Point", &["Two Point"], &["tp"]),
    s("UFO: Aftermath", &["UFO: Aftermath", "UFO: Aftershock"], &[]),
    s("Undertale and Deltarune", &["Undertale", "Deltarune", "Deltatraveler"], &["ut", "dr"]),
    s("Unreal", &["Unreal Gold", "Unreal II", "Unreal Tournament"], &["ut"]),
    s("Vampire: The Masquerade", &["Vampire: The Masquerade"], &["vtm", "vtmb"]),
    s("Warcraft and StarCraft", &["Warcraft", "StarCraft"], &["wc", "sc"]),
    s("Warhammer 40,000", &["Warhammer 40,000", "Necromunda"], &["40k", "wh40k", "w40k", "dow"]),
    s("Wasteland", &["Wasteland"], &["wl"]),
    s("Watch Dogs", &["Watch Dogs"], &["wd"]),
    s("Wizardry", &["Wizardry"], &["wiz"]),
    s("World Racing", &["World Racing", "Mercedes-Benz World Racing"], &[]),
    s("Worms", &["Worms"], &[]),
    s("X", &["X Rebirth", "X2", "X3", "X4"], &[]),
    s("XCOM", &["XCOM", "X-COM", "OpenXcom"], &[]),
    s("Xeno", &["Xenoblade Chronicles", "Xenogears"], &["xc", "xb"]),
    s("Yakuza and Like a Dragon", &["Yakuza", "Like a Dragon"], &["ryu", "rgg", "lad"]),
    s("Yooka-Laylee", &["Yooka-Laylee"], &["yl"]),
    s("Ys", &["Ys", "Ys VIII"], &[]),
];

/// Whether `name` starts with `start`, and the word (or the whole name) ends there.
fn begins(name: &str, start: &str) -> bool {
    name.strip_prefix(start).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
}

/// The series a game (catalog name) is in, by its place in `SERIES`. The longest matching
/// beginning wins, so "LEGO Star Wars" is with Star Wars and "LEGO Worlds" with LEGO.
pub fn series_of(name: &str) -> Option<usize> {
    SERIES
        .iter()
        .enumerate()
        .flat_map(|(i, s)| s.starts.iter().filter(|p| begins(name, p)).map(move |p| (p.len(), i)))
        .max_by_key(|(len, i)| (*len, std::cmp::Reverse(*i)))
        .map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::GAMES;

    #[test]
    fn every_series_is_in_order_and_has_two_games() {
        let names: Vec<String> = SERIES.iter().map(|s| s.name.to_lowercase()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        let mut wrong = vec![];
        for (i, s) in SERIES.iter().enumerate() {
            let n = GAMES.iter().filter(|g| series_of(g.name) == Some(i)).count();
            if n < 2 {
                wrong.push(format!("{} has {n} game(s)", s.name));
            }
            for p in s.starts {
                if !GAMES.iter().any(|g| begins(g.name, p)) {
                    wrong.push(format!("{}: no game starts with {p:?}", s.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn games_go_to_the_right_series() {
        let of = |n: &str| series_of(n).map(|i| SERIES[i].name);
        assert_eq!(of("LEGO Star Wars: The Complete Saga"), Some("Star Wars"));
        assert_eq!(of("LEGO Worlds"), Some("LEGO"));
        assert_eq!(of("Metroid Dread (Switch)"), Some("Metroid"));
        assert_eq!(of("Metro Exodus"), Some("Metro"));
        assert_eq!(of("Horizon Chase Turbo"), Some("Horizon Chase"));
        assert_eq!(of("Thief Simulator"), None);
        assert_eq!(of("Elden Ring Nightreign"), Some("Elden Ring"));
        assert_eq!(of("Celeste"), None);
    }
}
