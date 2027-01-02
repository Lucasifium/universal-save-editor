//! Finding a game by what a player types: words of its name in any order, short names ("bg3",
//! "gta 5", "re4 remake"), other names it is known by, Roman or ordinary numbers, with or
//! without punctuation and accents, and small typos. Used by the game list, the command box and
//! the website (`site.rs` writes the same words into the pages, `site/search.js` compares them).

use crate::games::GAMES;
use crate::series::{series_of, SERIES};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Other names of single games: how the catalog name starts, and what else players type for it.
/// Never shown, only searched. A name stands for every game whose catalog name starts that way.
const OTHER_NAMES: &[(&str, &[&str])] = &[
    ("ARK: Survival Evolved", &["ase"]),
    ("Animal Crossing: New Horizons", &["あつまれ どうぶつの森", "あつ森"]),
    ("Assassin's Creed (Ubisoft Connect games)", &["assassins creed valhalla", "assassins creed mirage", "assassins creed shadows"]),
    ("Attack on Titan", &["shingeki no kyojin", "進撃の巨人"]),
    ("Balatro", &["小丑牌"]),
    ("Baldur's Gate 3", &["博德之门3", "柏德之門3", "バルダーズ・ゲート3", "발더스 게이트 3", "балдурс гейт 3"]),
    ("Batman: Arkham Asylum", &["baa"]),
    ("Batman: Arkham City", &["bac"]),
    ("Black Myth: Wukong", &["黑神话悟空", "黑神話悟空", "bmw"]),
    ("Bloodborne", &["bb"]),
    ("Castlevania: Symphony of the Night", &["sotn"]),
    ("Clair Obscur: Expedition 33", &["e33", "coe33"]),
    ("Civilization IV: Beyond the Sword", &["bts"]),
    ("Civilization", &["sid meiers", "文明", "시드 마이어의 문명", "цивилизация"]),
    ("Command & Conquer: Generals Zero Hour", &["zh"]),
    ("Cyberpunk 2077", &["cp77", "cp2077", "赛博朋克2077", "電馭叛客2077", "サイバーパンク2077", "사이버펑크 2077", "киберпанк 2077"]),
    ("Dark Souls Remastered", &["dsr", "ds1", "dark souls 1"]),
    ("Dark Souls: Prepare to Die Edition", &["ptde", "ds1", "dark souls 1"]),
    ("Dark Souls II: Scholar", &["sotfs"]),
    ("Dark Souls", &["黑暗之魂", "ダークソウル", "다크 소울"]),
    ("Darkest Dungeon", &["暗黑地牢"]),
    ("Dave the Diver", &["潜水员戴夫", "데이브 더 다이버"]),
    ("Dead Cells", &["死亡细胞"]),
    ("Devil May Cry HD Collection", &["dmc1"]),
    ("Diablo II: Resurrected", &["d2r"]),
    ("Diablo II (Lord of Destruction", &["lod"]),
    ("Disco Elysium", &["极乐迪斯科"]),
    ("Don't Starve", &["饥荒"]),
    ("Dragon Quest", &["dragon warrior", "ドラゴンクエスト", "ドラクエ", "勇者斗恶龙"]),
    ("Dyson Sphere Program", &["戴森球计划"]),
    ("Elden Ring", &["艾尔登法环", "艾爾登法環", "エルデンリング", "엘든 링", "элден ринг"]),
    ("Euro Truck Simulator 2", &["欧洲卡车模拟2"]),
    ("Factorio", &["异星工厂", "факторио"]),
    ("Fallout: New Vegas", &["fonv"]),
    ("Fallout", &["辐射", "фоллаут"]),
    ("Far Cry (Ubisoft Connect games)", &["far cry 3", "far cry 5", "far cry 6", "far cry primal", "far cry new dawn"]),
    ("Final Fantasy Pixel Remaster", &["ffpr", "ff1", "ff2", "ff3", "ff4", "ff5", "ff6"]),
    ("Final Fantasy VII Remake", &["ff7r"]),
    ("Final Fantasy VII Rebirth", &["ff7rb"]),
    ("Final Fantasy XII The Zodiac Age", &["tza"]),
    ("Final Fantasy", &["ファイナルファンタジー", "最终幻想", "파이널 판타지"]),
    ("Ghost of Tsushima", &["got", "对马岛之魂"]),
    ("God of War", &["战神"]),
    ("Grand Theft Auto", &["侠盗猎车手", "гта"]),
    ("Hades", &["哈迪斯"]),
    ("Harry Potter and the Philosopher's Stone", &["sorcerers stone"]),
    ("Hogwarts Legacy", &["hl", "霍格沃茨之遗", "ホグワーツ・レガシー"]),
    ("Hollow Knight: Silksong", &["hkss", "丝之歌"]),
    ("Hollow Knight", &["空洞骑士", "ホロウナイト", "할로우 나이트"]),
    ("Kenshi", &["剑士"]),
    ("Kerbal Space Program", &["ksp"]),
    ("Kingdom Come: Deliverance", &["天国拯救"]),
    ("Kingdom Hearts", &["キングダム ハーツ"]),
    ("Koei Tecmo games", &["nioh 1", "wo long", "wo long fallen dynasty", "fatal frame 2"]),
    ("LEGO Star Wars: The Complete Saga", &["tcs"]),
    ("LEGO Star Wars: The Skywalker Saga", &["tss"]),
    ("Lies of P", &["匹诺曹的谎言", "p의 거짓"]),
    ("Like a Dragon: Infinite Wealth", &["yakuza 8", "lad8"]),
    ("Like a Dragon", &["龍が如く", "yakuza"]),
    ("Mafia: The City of Lost Heaven", &["mafia 1"]),
    ("Mass Effect (2008)", &["me1", "mass effect 1"]),
    ("Mass Effect Legendary Edition", &["mele", "le1", "le2", "le3"]),
    ("Metal Gear Solid V: Ground Zeroes", &["gz", "mgsgz"]),
    ("Metal Gear Solid V: The Phantom Pain", &["mgs5", "mgs 5", "mgsv", "tpp"]),
    ("Middle-earth: Shadow of War", &["lord of the rings", "lotr", "sow"]),
    ("Minecraft", &["我的世界", "マインクラフト", "마인크래프트", "майнкрафт"]),
    ("Monster Hunter", &["モンスターハンター", "モンハン", "怪物猎人", "몬스터 헌터"]),
    ("Mount & Blade", &["骑马与砍杀"]),
    ("NieR", &["ニーア"]),
    ("Nioh", &["仁王"]),
    ("No Man's Sky", &["无人深空"]),
    ("Onimusha 2: Samurai's Destiny (2025)", &["onimusha 2 remaster"]),
    ("Oxygen Not Included", &["缺氧"]),
    ("Palworld", &["パルワールド", "幻兽帕鲁", "팰월드"]),
    ("Pathfinder: Wrath of the Righteous", &["wotr", "wrath"]),
    ("Persona", &["shin megami tensei", "ペルソナ", "女神异闻录", "페르소나"]),
    ("Phoenix Wright", &["gyakuten saiban", "逆転裁判"]),
    ("Planescape: Torment", &["pst"]),
    ("Pokémon", &["pocket monsters", "ポケモン", "포켓몬", "宝可梦"]),
    ("Project Zomboid", &["pz", "僵尸毁灭工程"]),
    ("Red Dead Redemption", &["荒野大镖客", "레드 데드 리뎀션"]),
    ("Resident Evil 2 (2019)", &["re2r", "resident evil 2 remake"]),
    ("Resident Evil 3 (2020)", &["re3r", "resident evil 3 remake"]),
    ("Resident Evil 4 (2023)", &["re4r", "resident evil 4 remake"]),
    ("Resident Evil Requiem", &["re9", "resident evil 9"]),
    ("Resident Evil Village", &["re8", "resident evil 8"]),
    ("Resident Evil Zero", &["re0", "resident evil 0"]),
    ("Resident Evil", &["バイオハザード", "生化危机", "바이오하자드", "обитель зла"]),
    ("RimWorld", &["边缘世界", "림월드", "римворлд"]),
    ("S.T.A.L.K.E.R.: Call of Pripyat", &["cop", "зов припяти"]),
    ("S.T.A.L.K.E.R.: Clear Sky", &["чистое небо"]),
    ("S.T.A.L.K.E.R.: Shadow of Chernobyl", &["soc", "тень чернобыля"]),
    ("S.T.A.L.K.E.R.", &["сталкер"]),
    ("Secret of Mana", &["seiken densetsu 2", "聖剣伝説2"]),
    ("Sekiro", &["只狼", "세키로"]),
    ("Shin Megami Tensei: Lucifer's Call", &["smt nocturne", "shin megami tensei 3"]),
    ("Single Player Tarkov", &["escape from tarkov", "eft"]),
    ("Skyrim", &["the elder scrolls v", "tes5", "скайрим", "スカイリム", "上古卷轴5", "스카이림"]),
    ("Slay the Spire", &["杀戮尖塔"]),
    ("Star Wars Jedi: Fallen Order", &["swjfo", "jfo"]),
    ("Star Wars: Knights of the Old Republic", &["swkotor"]),
    ("Stardew Valley", &["sdv", "星露谷物语", "星露穀物語", "スターデューバレー", "스타듀 밸리"]),
    ("Subnautica", &["深海迷航"]),
    ("Terraria", &["泰拉瑞亚", "テラリア", "테라리아", "террария"]),
    ("The Binding of Isaac", &["boi", "以撒的结合"]),
    ("The Elder Scrolls III: Morrowind", &["морровинд"]),
    ("The Elder Scrolls IV: Oblivion", &["обливион"]),
    ("The Forest", &["森林"]),
    ("The Legend of Heroes: Trails in the Sky", &["sora no kiseki"]),
    ("The Legend of Heroes: Trails of Cold Steel", &["sen no kiseki"]),
    ("The Legend of Zelda: Breath of the Wild", &["ブレス オブ ザ ワイルド"]),
    ("The Legend of Zelda", &["ゼルダの伝説", "塞尔达传说", "젤다의 전설"]),
    ("The Sims", &["模拟人生", "심즈", "симс"]),
    ("The Witcher 3", &["the witcher 3 wild hunt", "wild hunt", "巫师3", "ウィッチャー3", "위쳐 3", "ведьмак 3"]),
    ("The Witcher", &["巫师", "wiedzmin", "ведьмак"]),
    ("Thief Gold", &["thief the dark project"]),
    ("This War of Mine", &["twom", "这是我的战争"]),
    ("Trials of Mana", &["seiken densetsu 3", "聖剣伝説3"]),
    ("Trails in the Sky", &["sora no kiseki"]),
    ("Undertale", &["アンダーテール", "传说之下", "언더테일"]),
    ("Valheim", &["英灵神殿"]),
    ("Vampire Survivors", &["吸血鬼幸存者"]),
    ("X-COM: UFO Defense", &["ufo enemy unknown", "xcom 1994"]),
    ("X-COM: Terror from the Deep", &["tftd"]),
    ("Yakuza", &["龍が如く", "ryu ga gotoku", "人中之龙", "용과 같이"]),
];

/// `s` as it is compared: lower case, no accents, "&" as "and", no apostrophes or full stops
/// inside words, and one space between words.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for c in s.chars().flat_map(char::to_lowercase) {
        let plain: &str = match c {
            // Left out: "assassin's" is "assassins", "s.t.a.l.k.e.r." is "stalker".
            '\'' | '\u{2019}' | '\u{2018}' | '`' | '\u{b4}' | '.' | '\u{300}'..='\u{36f}' => continue,
            '&' => {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str("and");
                gap = true;
                continue;
            }
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ą' => "a",
            'ç' | 'ć' | 'č' => "c",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => "e",
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => "i",
            'ł' => "l",
            'ñ' | 'ń' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => "o",
            'ś' | 'š' | 'ş' => "s",
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => "u",
            'ý' | 'ÿ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            'ğ' => "g",
            'ß' => "ss",
            'æ' => "ae",
            'œ' => "oe",
            _ => "",
        };
        if plain.is_empty() && !c.is_alphanumeric() {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        if plain.is_empty() {
            out.push(c);
        } else {
            out.push_str(plain);
        }
    }
    out
}

/// The number a word stands for: "7" and "vii" are both 7.
fn number(w: &str) -> Option<u32> {
    const NUMERALS: [&str; 20] = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv", "xv", "xvi", "xvii", "xviii", "xix", "xx"];
    if w.len() <= 5 && w.bytes().all(|b| b.is_ascii_digit()) {
        return w.parse().ok();
    }
    NUMERALS.iter().position(|n| *n == w).map(|i| i as u32 + 1)
}

/// `folded` with every number written in digits ("dark souls iii" as "dark souls 3").
fn in_digits(folded: &str) -> String {
    folded.split(' ').map(|w| number(w).map_or_else(|| w.to_string(), |n| n.to_string())).collect::<Vec<_>>().join(" ")
}

/// First letters of the words, numbers kept whole: "gta5".
fn initials(folded: &str) -> String {
    folded.split(' ').map(|w| if w.bytes().all(|b| b.is_ascii_digit()) { w } else { w.char_indices().nth(1).map_or(w, |(i, _)| &w[..i]) }).collect()
}

/// What a game can be found by.
struct Entry {
    /// The name without its brackets, folded, with numbers in digits.
    title: String,
    /// The same without spaces.
    joined: String,
    /// Every word of the whole name (brackets too) and of its other names, numbers in digits.
    words: Vec<String>,
    /// Initials: "ff7ri", "gtav", "botw".
    shorts: Vec<String>,
    /// Other names, folded, with numbers in digits.
    others: Vec<String>,
    /// Words that stand for the game's series: "ff".
    series: Vec<&'static str>,
}

impl Entry {
    fn new(name: &str) -> Self {
        // "(PC)", "(2013 Steam)" are not part of the name people say.
        let plain = name.split('(').next().unwrap_or(name);
        let folded = fold(plain);
        let title = in_digits(&folded);
        let mut shorts = vec![];
        let mut short = |s: String| {
            if s.chars().count() > 1 && !shorts.contains(&s) {
                shorts.push(s);
            }
        };
        // The whole name, then the part after each colon, slash or dash ("Breath of the Wild").
        let parts: Vec<&str> = plain.split([':', '/', '\u{2013}']).flat_map(|p| p.split(" - ")).collect();
        for k in 0..parts.len() {
            // From here to the end ("botw") and this part alone ("ffx" of "Final Fantasy X / X-2").
            let (rest, alone) = (fold(&parts[k..].join(" ")), fold(parts[k]));
            let without_the = rest.strip_prefix("the ").map(str::to_string);
            for t in [rest].into_iter().chain(without_the).chain([alone]).filter(|t| !t.is_empty()) {
                short(initials(&in_digits(&t)));
                // "gtav" as well as "gta5".
                short(t.split(' ').map(|w| if number(w).is_some() { w.to_string() } else { initials(w) }).collect());
            }
        }
        let others: Vec<String> = OTHER_NAMES.iter().filter(|(n, _)| name.starts_with(n)).flat_map(|(_, o)| o.iter()).map(|o| in_digits(&fold(o))).collect();
        let mut words: Vec<String> = vec![];
        for w in in_digits(&fold(name)).split(' ').chain(others.iter().flat_map(|o| o.split(' '))) {
            if !w.is_empty() && !words.iter().any(|x| x == w) {
                words.push(w.to_string());
            }
        }
        Self {
            joined: title.replace(' ', ""),
            title,
            words,
            shorts,
            others,
            series: series_of(name).map(|i| SERIES[i].short.to_vec()).unwrap_or_default(),
        }
    }

    /// How well one typed word fits (lower is better), or `None` when it doesn't.
    fn word(&self, w: &str) -> Option<u32> {
        // Numbers have to be the same number, or the start of a longer one still being typed.
        if w.bytes().all(|b| b.is_ascii_digit()) {
            if self.words.iter().any(|x| x == w) {
                return Some(0);
            }
            return self.words.iter().any(|x| x.len() == 4 && x.starts_with(w)).then_some(3);
        }
        if self.words.iter().any(|x| x == w) || self.series.contains(&w) && w.len() > 1 {
            return Some(0);
        }
        if self.words.iter().any(|x| x.starts_with(w)) {
            return Some(1);
        }
        // "ff7" in "ff7 remake", "re4" in "re4 2023": the series and its number, or the initials.
        if let Some((s, n)) = letters_then_number(w) {
            if self.series.contains(&s) && self.words.iter().any(|x| x == n) {
                return Some(0);
            }
            if self.words.iter().any(|x| x == s) && self.words.iter().any(|x| x == n) {
                return Some(1);
            }
        }
        if w.len() > 1 && self.shorts.iter().any(|x| x == w) {
            return Some(1);
        }
        if w.chars().count() > 2 && self.shorts.iter().any(|x| x.starts_with(w)) {
            return Some(2);
        }
        // Inside a word, or across a space the name has and the player left out.
        (w.chars().count() > 2 && self.words.iter().any(|x| x.contains(w)) || w.chars().count() > 3 && self.joined.contains(w)).then_some(3)
    }

    /// How well the typed text fits (lower is better), or `None` when it doesn't.
    fn score(&self, q: &Query) -> Option<u32> {
        let j = q.joined.as_str();
        if self.title == q.text || self.joined == j {
            return Some(0);
        }
        if self.others.iter().any(|o| *o == q.text || o.replace(' ', "") == j) {
            return Some(1);
        }
        if j.len() > 1 && self.shorts.iter().any(|s| s == j || *s == q.raw) {
            return Some(2);
        }
        let words: Option<u32> = q.words.iter().map(|w| self.word(w)).sum();
        if let Some(n) = words {
            let the = self.title.strip_prefix("the ").unwrap_or(&self.title);
            let starts = self.title.starts_with(&q.text) || the.starts_with(&q.text);
            return Some(if n == 0 && starts { 3 } else if starts { 4 } else { 5 + n });
        }
        if j.chars().count() > 1 && self.shorts.iter().any(|s| s.starts_with(j) || s.starts_with(&q.raw)) {
            return Some(20);
        }
        (j.chars().count() > 3 && self.joined.contains(j)).then_some(21)
    }

    /// How far off the typed text is when every word may hold a small typo, or `None`.
    fn typo_score(&self, q: &Query) -> Option<u32> {
        let by_word: Option<u32> = q
            .words
            .iter()
            .map(|w| {
                if let Some(n) = self.word(w) {
                    return Some(n.min(1));
                }
                let most = typos_allowed(w)?;
                self.words.iter().filter_map(|x| typos(w, x, most)).min().map(|d| d * 10)
            })
            .sum();
        // Words run together or split in the wrong place: "stardewvaley", "under tail".
        // The numbers in it have to be right.
        let digits = |s: &str| -> String { s.chars().filter(char::is_ascii_digit).collect() };
        let same_numbers = digits(&self.joined).starts_with(&digits(&q.joined));
        let whole = typos_allowed(&q.joined).filter(|_| same_numbers).and_then(|most| typos(&q.joined, &self.joined, most)).map(|d| d * 10 + 1);
        by_word.into_iter().chain(whole).min()
    }
}

/// "ff7" as "ff" and "7".
fn letters_then_number(w: &str) -> Option<(&str, &str)> {
    let at = w.find(|c: char| c.is_ascii_digit())?;
    let (s, n) = w.split_at(at);
    (!s.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some((s, n))
}

/// How many wrong letters a word may have and still be taken for another; none for short words
/// and numbers, where one letter makes a different game.
fn typos_allowed(w: &str) -> Option<usize> {
    match w.chars().count() {
        _ if w.bytes().all(|b| b.is_ascii_digit()) => None,
        0..=3 => None,
        4..=6 => Some(1),
        _ => Some(2),
    }
}

/// How many letters have to be added, left out, changed or swapped with their neighbour to make
/// `typed` the start of `word` (or all of it), when that is at most `most`.
fn typos(typed: &str, word: &str, most: usize) -> Option<u32> {
    let a: Vec<char> = typed.chars().collect();
    let b: Vec<char> = word.chars().take(a.len() + most).collect();
    if b.len() + most < a.len() || a.first() != b.first() && a.get(1) != b.get(1) {
        return None;
    }
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1).min(rows[i][j - 1] + 1).min(rows[i - 1][j - 1] + same);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    // A word still being typed is compared with the start of the name's word.
    let d = if word.chars().count() > a.len() + most { rows[a.len()].iter().copied().min() } else { rows[a.len()].last().copied() }?;
    (d <= most).then_some(d as u32)
}

struct Query {
    /// Folded, numbers in digits.
    text: String,
    words: Vec<String>,
    joined: String,
    /// Folded and joined, numbers as typed ("gtav").
    raw: String,
}

impl Query {
    fn new(typed: &str) -> Self {
        let folded = fold(typed);
        let text = in_digits(&folded);
        Self { words: text.split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect(), joined: text.replace(' ', ""), raw: folded.replace(' ', ""), text }
    }
}

fn entries() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| GAMES.iter().map(|g| Entry::new(g.name)).collect())
}

/// What a search found: the games' places in `GAMES`, the likeliest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matches {
    pub games: Vec<usize>,
    /// No name fits what was typed, and these are the closest spellings.
    pub guessed: bool,
}

/// The games that fit what was typed, the likeliest first; every game, in the catalog's order,
/// when nothing is typed. Only when nothing fits are close spellings looked for.
pub fn search(typed: &str) -> Matches {
    let q = Query::new(typed);
    if q.words.is_empty() {
        // Only signs typed ("???") find nothing; an empty box finds everything.
        return Matches { games: if typed.trim().is_empty() { (0..GAMES.len()).collect() } else { vec![] }, guessed: false };
    }
    let ranked = |score: &dyn Fn(&Entry) -> Option<u32>, keep: u32| -> Vec<usize> {
        let mut hits: Vec<(u32, bool, bool, usize)> = entries().iter().enumerate().filter_map(|(i, e)| Some((score(e)?, !is_popular(i), !facts(i).consoles.is_empty(), i))).collect();
        hits.sort_unstable();
        let best = hits.first().map_or(0, |h| h.0);
        hits.into_iter().filter(|h| h.0 <= best.saturating_add(keep)).map(|h| h.3).collect()
    };
    let games = ranked(&|e| e.score(&q), u32::MAX);
    if !games.is_empty() {
        return Matches { games, guessed: false };
    }
    let games = ranked(&|e| e.typo_score(&q), 9);
    Matches { guessed: !games.is_empty(), games }
}

/// Well-known games shown under "Popular" (catalog names, as in `games::GAMES`).
pub const POPULAR: &[&str] = &[
    "Elden Ring",
    "Baldur's Gate 3",
    "Cyberpunk 2077",
    "The Witcher 3",
    "Skyrim (Special / Anniversary Edition)",
    "Fallout 4",
    "Stardew Valley",
    "Terraria (characters)",
    "Minecraft (Java Edition)",
    "Hollow Knight",
    "Dark Souls III",
    "Sekiro: Shadows Die Twice",
    "Red Dead Redemption 2",
    "Palworld",
    "Hades",
    "Monster Hunter Wilds",
    "Persona 5 Royal",
    "Black Myth: Wukong",
    "Clair Obscur: Expedition 33",
    "The Sims 4",
];

/// The catalog index of each popular game.
pub fn popular_indices() -> Vec<usize> {
    POPULAR.iter().filter_map(|n| crate::games::GAMES.iter().position(|g| g.name == *n)).collect()
}

/// Between games that fit equally well, the well-known ones come first, then PC games.
fn is_popular(i: usize) -> bool {
    static ALL: OnceLock<std::collections::HashSet<usize>> = OnceLock::new();
    ALL.get_or_init(|| popular_indices().into_iter().collect()).contains(&i)
}

/// The words the website's search compares, for a game: its initials, its other names, the short
/// words of its series and "1" for a well-known game, separated by "|" (see `site/search.js`).
#[cfg(any(test, feature = "testing"))]
pub fn site_keys(name: &str) -> String {
    let e = Entry::new(name);
    let known = GAMES.iter().position(|g| g.name == name).is_some_and(is_popular);
    format!("{}|{}|{}|{}", e.shorts.join(" "), e.others.join(","), e.series.join(" "), if known { "1" } else { "" }).trim_end_matches('|').to_string()
}

/// What the game list needs to know about each game, worked out once.
pub struct Facts {
    pub level: crate::games::Level,
    pub consoles: Vec<&'static str>,
    pub series: Option<usize>,
    pub genre: Option<&'static str>,
}

pub fn facts(i: usize) -> &'static Facts {
    static ALL: OnceLock<Vec<Facts>> = OnceLock::new();
    &ALL.get_or_init(|| {
        let genres: HashMap<&str, &str> = crate::genres::GAME_GENRES.iter().copied().collect();
        GAMES.iter().map(|g| Facts { level: crate::games::level(g), consoles: crate::games::consoles_of(g.name), series: series_of(g.name), genre: genres.get(g.name).copied() }).collect()
    })[i]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(typed: &str) -> Vec<&'static str> {
        search(typed).games.into_iter().take(6).map(|i| GAMES[i].name).collect()
    }

    /// (typed, the first result).
    const FIRST: &[(&str, &str)] = &[
        ("bg3", "Baldur's Gate 3"),
        ("baldurs gate 3", "Baldur's Gate 3"),
        ("Baldur's Gate III", "Baldur's Gate 3"),
        ("bg2", "Baldur's Gate II: Enhanced Edition"),
        ("er", "Elden Ring"),
        ("elden ring", "Elden Ring"),
        ("GTA 5", "Grand Theft Auto V"),
        ("gta5", "Grand Theft Auto V"),
        ("gtav", "Grand Theft Auto V"),
        ("gta v", "Grand Theft Auto V"),
        ("gta iv", "Grand Theft Auto IV"),
        ("gta sa", "Grand Theft Auto: San Andreas"),
        ("gta san andreas", "Grand Theft Auto: San Andreas"),
        ("gta vice city", "Grand Theft Auto: Vice City"),
        ("ds3", "Dark Souls III"),
        ("dark souls 3", "Dark Souls III"),
        ("dark souls 1", "Dark Souls Remastered"),
        ("ff7", "Final Fantasy VII (2013 Steam)"),
        ("ff 7 rebirth", "Final Fantasy VII Rebirth"),
        ("ff7 remake", "Final Fantasy VII Remake Intergrade"),
        ("ffx", "Final Fantasy X / X-2 HD Remaster"),
        ("ff16", "Final Fantasy XVI"),
        ("re4 remake", "Resident Evil 4 (2023)"),
        ("re8", "Resident Evil Village"),
        ("re village", "Resident Evil Village"),
        ("rdr2", "Red Dead Redemption 2"),
        ("witcher 3", "The Witcher 3"),
        ("3 witcher", "The Witcher 3"),
        ("w3", "The Witcher 3"),
        ("botw", "The Legend of Zelda: Breath of the Wild"),
        ("totk", "The Legend of Zelda: Tears of the Kingdom"),
        ("zelda ocarina", "The Legend of Zelda: Ocarina of Time (N64 and GameCube saves)"),
        ("nms", "No Man's Sky"),
        ("no mans sky", "No Man's Sky"),
        ("stalker clear sky", "S.T.A.L.K.E.R.: Clear Sky"),
        ("nier automata", "NieR:Automata"),
        ("half life 2", "Half-Life 2 / Episode One / Episode Two"),
        ("spiderman", "Marvel's Spider-Man 2"),
        ("ragnarok", "God of War Ragnar\u{f6}k"),
        ("brutal legend", "Br\u{fc}tal Legend"),
        ("republique", "R\u{e9}publique"),
        ("pokemon infinite fusion", "Pok\u{e9}mon Infinite Fusion"),
        ("civ 6", "Civilization VI"),
        ("civ5", "Civilization V"),
        ("civ 7", "Sid Meier's Civilization VII"),
        ("ck3", "Crusader Kings III"),
        ("hoi4", "Hearts of Iron IV"),
        ("eu4", "Europa Universalis IV"),
        ("kcd2", "Kingdom Come: Deliverance II"),
        ("cp2077", "Cyberpunk 2077"),
        ("cyberpunk", "Cyberpunk 2077"),
        ("skyrim", "Skyrim (Special / Anniversary Edition)"),
        ("tes5", "Skyrim (Special / Anniversary Edition)"),
        ("fnv", "Fallout: New Vegas"),
        ("fo4", "Fallout 4"),
        ("fallout4", "Fallout 4"),
        ("p5r", "Persona 5 Royal"),
        ("kotor", "Star Wars: Knights of the Old Republic"),
        ("mgsv", "Metal Gear Solid V: The Phantom Pain"),
        ("mgs 5", "Metal Gear Solid V: The Phantom Pain"),
        ("dmc5", "Devil May Cry 5"),
        ("ac black flag", "Assassin's Creed IV Black Flag"),
        ("poe2", "Pillars of Eternity II: Deadfire"),
        ("dos2", "Divinity: Original Sin 2 Definitive Edition"),
        ("me3", "Mass Effect 3"),
        ("d2r", "Diablo II: Resurrected"),
        ("diablo 2", "Diablo II (Lord of Destruction 1.10+)"),
        ("bl3", "Borderlands 3"),
        ("silksong", "Hollow Knight: Silksong"),
        ("hollow knight", "Hollow Knight"),
        ("isaac", "The Binding of Isaac: Rebirth"),
        ("tarkov", "Single Player Tarkov (SPT)"),
        ("yakuza 8", "Like a Dragon: Infinite Wealth"),
        ("xcom ew", "XCOM: Enemy Unknown / Enemy Within"),
        ("\u{30a8}\u{30eb}\u{30c7}\u{30f3}\u{30ea}\u{30f3}\u{30b0}", "Elden Ring"),
        ("\u{432}\u{435}\u{434}\u{44c}\u{43c}\u{430}\u{43a} 3", "The Witcher 3"),
    ];

    #[test]
    fn what_players_type_finds_the_game_first() {
        let wrong: Vec<String> = FIRST.iter().filter(|(q, want)| top(q).first() != Some(want)).map(|(q, want)| format!("{q:?}: wanted {want:?}, got {:?}", top(q))).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn typos_find_the_closest_name() {
        let wrong: Vec<String> = [
            ("edlen ring", "Elden Ring"),
            ("eldn ring", "Elden Ring"),
            ("skyrm", "Skyrim (Special / Anniversary Edition)"),
            ("stardwe valley", "Stardew Valley"),
            ("stardewvaley", "Stardew Valley"),
            ("cyberpuk", "Cyberpunk 2077"),
            ("boderlands 2", "Borderlands 2"),
            ("witchr 3", "The Witcher 3"),
            ("sekrio", "Sekiro: Shadows Die Twice"),
            ("hollow night", "Hollow Knight"),
            ("under tale", "Undertale"),
            ("assasins creed odyssey", "Assassin's Creed Odyssey"),
        ]
        .iter()
        .filter(|(q, want)| top(q).first() != Some(want))
        .map(|(q, want)| format!("{q:?}: wanted {want:?}, got {:?}", top(q)))
        .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_wrong_number_or_nonsense_finds_nothing() {
        for q in ["ff99", "zzqqxx", "elden ring 7", "???", "qj"] {
            assert_eq!(search(q).games, Vec::<usize>::new(), "{q:?} found {:?}", top(q));
        }
        assert_eq!(search("  ").games.len(), GAMES.len());
        assert!(!search("skyrim").guessed);
        assert!(search("skyrm").guessed);
    }

    #[test]
    fn every_game_is_found_by_its_own_name() {
        for (i, g) in GAMES.iter().enumerate() {
            // Some names are the start of others ("Quake"), and console versions share one.
            let plain = g.name.split('(').next().unwrap();
            for q in [g.name, plain] {
                let m = search(q);
                assert!(!m.guessed && m.games.iter().take(8).any(|x| *x == i), "{q:?} finds {:?}", m.games.iter().take(8).map(|x| GAMES[*x].name).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn every_other_name_belongs_to_a_game_and_finds_it() {
        for (start, others) in OTHER_NAMES {
            assert!(GAMES.iter().any(|g| g.name.starts_with(start)), "no game starts with {start:?}");
            for o in *others {
                let m = search(o);
                assert!(m.games.iter().any(|i| GAMES[*i].name.starts_with(start)), "{o:?} does not find {start:?}");
            }
        }
    }

    #[test]
    fn folding_drops_signs_and_accents() {
        assert_eq!(fold("S.T.A.L.K.E.R.: Clear Sky"), "stalker clear sky");
        assert_eq!(fold("Mount & Blade: Warband"), "mount and blade warband");
        assert_eq!(fold("God of War Ragnar\u{f6}k"), "god of war ragnarok");
        assert_eq!(in_digits("final fantasy xiii"), "final fantasy 13");
        assert_eq!(fold("  "), "");
    }

    #[test]
    fn every_popular_game_is_in_the_catalog() {
        for n in POPULAR {
            assert!(crate::games::GAMES.iter().any(|g| g.name == *n), "{n} is not in games::GAMES");
        }
        assert_eq!(popular_indices().len(), POPULAR.len());
        assert!((15..=25).contains(&POPULAR.len()));
    }
}
