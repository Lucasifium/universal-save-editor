//! RPG Maker saves of every version, seen one way: where each value the player cares about is
//! kept (gold, the characters, what is carried, variables and switches), and the names the
//! game's own data files give them. The files are only read, never copied or changed.
//!
//! * MV and MZ: JSON (`data/*.json`)
//! * XP, VX and VX Ace: Ruby data (`Data/*.rxdata`, `.rvdata`, `.rvdata2`)
//! * 2000 and 2003: `RPG_RT.ldb` and `RPG_RT.lmt`

use crate::fmt::lcf;
use crate::i18n::tx;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    MvMz,
    Xp,
    Vx,
    Ace,
    Lcf,
}

/// What a carried thing is, by the list it is kept in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Item,
    Weapon,
    Armor,
}

/// One worn piece: the box that holds its number, and what may go there.
#[derive(Clone, Debug)]
pub struct Slot {
    pub ptr: String,
    pub kind: Kind,
    /// The part of the body (the game's own number for it), when it is certain.
    pub part: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub id: i64,
    /// Where the character is kept.
    pub base: String,
    /// A second copy of the same character (XP keeps the party members twice).
    pub copy: Option<String>,
    pub in_party: bool,
}

/// Where a save keeps things. Pointers may name values this save does not have.
#[derive(Clone, Debug)]
pub struct Layout {
    pub engine: Engine,
    pub gold: String,
    pub steps: String,
    /// The frame counter and how many frames make a second.
    pub frames: Option<(String, f64)>,
    /// The ids of the party members, when they are a plain list of numbers.
    pub members: Option<String>,
    pub actors: Vec<Actor>,
    pub items: String,
    /// `None`: one list holds all three (2000 and 2003).
    pub weapons: Option<String>,
    pub armors: Option<String>,
    pub variables: Option<String>,
    pub switches: Option<String>,
    pub self_switches: Option<String>,
    /// Counts the game keeps about the playthrough, as (name, pointer).
    pub counters: Vec<(&'static str, String)>,
}

/// The kinds of value a character has, by engine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    Nickname,
    Class,
    Level,
    Exp,
    Hp,
    Mp,
    Tp,
    Skills,
}

/// The eight stats an actor's bonuses go to, in the engine's order.
const PARAMS: [&str; 8] = ["Max HP", "Max MP", "Attack", "Defense", tx("M. Attack"), tx("M. Defense"), "Agility", "Luck"];

impl Layout {
    pub fn field(&self, root: &Value, base: &str, f: Field) -> String {
        let key = match (self.engine, f) {
            (Engine::MvMz, Field::Exp) => return format!("{base}/_exp/{}", root.pointer(&format!("{base}/_classId")).and_then(Value::as_i64).unwrap_or(0)),
            (Engine::Ace, Field::Exp) => return format!("{base}/@exp/{}", root.pointer(&format!("{base}/@class_id")).and_then(Value::as_i64).unwrap_or(0)),
            (Engine::MvMz, Field::Skills) => return list(root, &format!("{base}/_skills")).unwrap_or_else(|| format!("{base}/_skills")),
            (Engine::MvMz, f) => match f {
                Field::Name => "_name",
                Field::Nickname => "_nickname",
                Field::Class => "_classId",
                Field::Level => "_level",
                Field::Hp => "_hp",
                Field::Mp => "_mp",
                _ => "_tp",
            },
            (Engine::Lcf, f) => match f {
                Field::Name => "Name",
                Field::Nickname => "Title",
                Field::Class => "Class",
                Field::Level => "Level",
                Field::Exp => "EXP",
                Field::Hp => "HP",
                Field::Mp => "MP",
                Field::Skills => "Skills",
                Field::Tp => "TP",
            },
            (e, f) => match f {
                Field::Name => "@name",
                Field::Nickname => "@nickname",
                Field::Class => "@class_id",
                Field::Level => "@level",
                Field::Exp => "@exp",
                Field::Hp => "@hp",
                Field::Mp if e == Engine::Xp => "@sp",
                Field::Mp => "@mp",
                Field::Tp => "@tp",
                Field::Skills => "@skills",
            },
        };
        format!("{base}/{key}")
    }

    /// The stat bonuses of the character at `base`, as (name, pointer).
    pub fn bonuses(&self, root: &Value, base: &str) -> Vec<(&'static str, String)> {
        let at = |rows: &[(&'static str, &str)]| rows.iter().map(|(n, k)| (*n, format!("{base}/{k}"))).collect::<Vec<_>>();
        match self.engine {
            Engine::MvMz | Engine::Ace => {
                let key = if self.engine == Engine::Ace { "@param_plus" } else { "_paramPlus" };
                let p = list(root, &format!("{base}/{key}")).unwrap_or_else(|| format!("{base}/{key}"));
                PARAMS.iter().enumerate().map(|(i, n)| (*n, format!("{p}/{i}"))).collect()
            }
            Engine::Vx => at(&[("Max HP", "@maxhp_plus"), ("Max MP", "@maxmp_plus"), ("Attack", "@atk_plus"), ("Defense", "@def_plus"), ("Spirit", "@spi_plus"), ("Agility", "@agi_plus")]),
            Engine::Xp => at(&[("Max HP", "@maxhp_plus"), ("Max SP", "@maxsp_plus"), ("Strength", "@str_plus"), ("Dexterity", "@dex_plus"), ("Agility", "@agi_plus"), ("Intelligence", "@int_plus")]),
            Engine::Lcf => at(&[("Max HP", "Max HP +"), ("Max MP", "Max MP +"), ("Attack", "Attack +"), ("Defense", "Defense +"), ("Mind", "Mind +"), ("Agility", "Agility +")]),
        }
    }

    /// What the character at `base` wears.
    pub fn slots(&self, root: &Value, base: &str, db: Option<&Db>) -> Vec<Slot> {
        let armor = |i: i64, ptr: String| Slot { ptr, kind: Kind::Armor, part: Some(i) };
        // Only the game's data says who holds a second weapon in place of a shield.
        let two = || {
            let class = root.pointer(&self.field(root, base, Field::Class)).and_then(Value::as_i64).filter(|c| *c > 0 && self.engine == Engine::Lcf);
            let id = self.actors.iter().find(|a| a.base == base).map(|a| a.id);
            root.pointer(&format!("{base}/@two_swords_style")).and_then(Value::as_bool) == Some(true) || db.is_some_and(|d| class.and_then(|c| d.classes.get(&c)).or_else(|| d.actors.get(&id?)).is_some_and(|e| e.two_weapons))
        };
        match self.engine {
            Engine::Xp | Engine::Vx => {
                let mut out = vec![Slot { ptr: format!("{base}/@weapon_id"), kind: Kind::Weapon, part: None }];
                // The database numbers these four kinds of armor from 0.
                out.extend((1..=4).map(|i| armor(i - 1, format!("{base}/@armor{i}_id"))));
                out.retain(|s| root.pointer(&s.ptr).is_some());
                if self.engine == Engine::Vx && two() {
                    out.iter_mut().filter(|s| s.ptr.ends_with("/@armor1_id")).for_each(|s| (s.kind, s.part) = (Kind::Weapon, None));
                }
                // A game that wears a piece elsewhere numbers its places its own way.
                let own = |s: &Slot| root.pointer(&s.ptr).and_then(Value::as_i64).and_then(|id| db?.armors.get(&id)).is_some_and(|e| s.part.is_some_and(|p| p != e.kind));
                if out.iter().any(|s| s.kind == Kind::Armor && own(s)) {
                    out.iter_mut().for_each(|s| s.part = None);
                }
                out
            }
            Engine::Lcf => {
                let two = two();
                (0..5)
                    .map(|i| {
                        let ptr = format!("{base}/Equipment/{i}");
                        if i == 0 || (i == 1 && two) { Slot { ptr, kind: Kind::Weapon, part: Some(1) } } else { armor(i + 1, ptr) }
                    })
                    .filter(|s| root.pointer(&s.ptr).is_some())
                    .collect()
            }
            Engine::MvMz | Engine::Ace => {
                let (key, id) = if self.engine == Engine::Ace { ("@equips", "@item_id") } else { ("_equips", "_itemId") };
                let Some(p) = list(root, &format!("{base}/{key}")) else { return vec![] };
                let n = root.pointer(&p).and_then(Value::as_array).map_or(0, Vec::len);
                let mut out = vec![];
                for i in 0..n {
                    let at = format!("{p}/{i}");
                    let worn = root.pointer(&format!("{at}/{id}")).and_then(Value::as_i64).unwrap_or(0);
                    let kind = if self.engine == Engine::Ace {
                        match root.pointer(&format!("{at}/@class")).and_then(Value::as_str) {
                            Some("<class RPG::Weapon>") => Some(Kind::Weapon),
                            Some("<class RPG::Armor>") => Some(Kind::Armor),
                            _ => None,
                        }
                    } else {
                        match root.pointer(&format!("{at}/_dataClass")).and_then(Value::as_str) {
                            Some("weapon") => Some(Kind::Weapon),
                            Some("armor") => Some(Kind::Armor),
                            _ => None,
                        }
                    };
                    let Some(kind) = kind else { continue };
                    let part = match (kind, db.and_then(|d| d.armors.get(&worn)).filter(|_| worn > 0)) {
                        (Kind::Weapon, _) => None,
                        (_, Some(a)) => Some(a.kind),
                        (_, None) => Some(i as i64 + 1),
                    };
                    out.push((i, worn, Slot { ptr: format!("{at}/{id}"), kind, part }));
                }
                // A plugin can put the slots in another order: then an empty slot's part of the
                // body isn't known, and only what is worn says what may replace it.
                let usual = out.iter().all(|(i, worn, s)| *worn == 0 || s.kind == Kind::Weapon || s.part == Some(*i as i64 + 1));
                out.into_iter()
                    .map(|(_, worn, mut s)| {
                        if !usual && worn == 0 {
                            s.part = None;
                        }
                        s
                    })
                    .collect()
            }
        }
    }

    /// The first id kept at index 0 of the variables and switches lists.
    pub fn first_id(&self) -> i64 {
        i64::from(self.engine == Engine::Lcf)
    }
}

/// An array's pointer, whether it is written plainly or as `{"@a": [...]}` (MV).
pub fn list(root: &Value, base: &str) -> Option<String> {
    match root.pointer(base)? {
        Value::Array(_) => Some(base.to_string()),
        Value::Object(m) => m.get("@a").filter(|a| a.is_array()).map(|_| format!("{base}/@a")),
        _ => None,
    }
}

/// Where this save keeps things; `None` when it isn't an RPG Maker save.
pub fn locate(root: &Value) -> Option<Layout> {
    if root.pointer("/party").is_some_and(|p| p.get("_actors").is_some() || p.get("_gold").is_some()) && root.get("actors").is_some() {
        return mv(root);
    }
    if root.get(lcf::PARTY).is_some() && root.get(lcf::ACTORS).is_some() && root.get(lcf::VARIABLES).is_some() {
        return lcf_layout(root);
    }
    if root.get("Part 1").is_some() {
        return ruby(root);
    }
    None
}

fn mv(root: &Value) -> Option<Layout> {
    let data = list(root, "/actors/_data")?;
    let members = list(root, "/party/_actors")?;
    let party: Vec<i64> = root.pointer(&members)?.as_array()?.iter().filter_map(Value::as_i64).collect();
    let mut actors = from_array(root, &data, &party);
    in_party_order(&mut actors, &party);
    let some = |p: &str| root.pointer(p).map(|_| p.to_string());
    Some(Layout {
        engine: Engine::MvMz,
        gold: "/party/_gold".into(),
        steps: "/party/_steps".into(),
        frames: some("/system/_framesOnSave").map(|p| (p, 60.0)),
        members: Some(members),
        actors,
        items: "/party/_items".into(),
        weapons: some("/party/_weapons"),
        armors: some("/party/_armors"),
        variables: list(root, "/variables/_data"),
        switches: list(root, "/switches/_data"),
        self_switches: some("/selfSwitches/_data"),
        counters: counters(root, &[("Times saved", "/system/_saveCount"), (tx("Battles fought"), "/system/_battleCount"), ("Battles won", "/system/_winCount"), (tx("Battles escaped"), "/system/_escapeCount")]),
    })
}

fn from_array(root: &Value, data: &str, party: &[i64]) -> Vec<Actor> {
    let Some(Value::Array(all)) = root.pointer(data) else { return vec![] };
    (0..all.len()).filter(|&i| all[i].is_object()).map(|i| Actor { id: i as i64, base: format!("{data}/{i}"), copy: None, in_party: party.contains(&(i as i64)) }).collect()
}

/// Party members first, in the party's order.
fn in_party_order(actors: &mut [Actor], party: &[i64]) {
    actors.sort_by_key(|a| (party.iter().position(|p| *p == a.id).unwrap_or(usize::MAX), a.id));
}

fn lcf_layout(root: &Value) -> Option<Layout> {
    let party: Vec<i64> = root.pointer("/Party/Members")?.as_array()?.iter().filter_map(Value::as_i64).collect();
    let mut actors: Vec<Actor> = root
        .get(lcf::ACTORS)?
        .as_object()?
        .keys()
        .filter_map(|k| k.parse().ok())
        .map(|id: i64| Actor { id, base: format!("/{}/{id}", lcf::ACTORS), copy: None, in_party: party.contains(&id) })
        .collect();
    in_party_order(&mut actors, &party);
    Some(Layout {
        engine: Engine::Lcf,
        gold: "/Party/Gold".into(),
        steps: "/Party/Steps".into(),
        frames: Some((format!("/{}/Frames played", lcf::SYSTEM), 60.0)),
        members: Some("/Party/Members".into()),
        actors,
        items: "/Party/Items".into(),
        weapons: None,
        armors: None,
        variables: Some(format!("/{}", lcf::VARIABLES)),
        switches: Some(format!("/{}", lcf::SWITCHES)),
        self_switches: None,
        counters: counters(root, &[(tx("Battles fought"), "/Party/Battles"), ("Battles won", "/Party/Victories"), (tx("Battles lost"), "/Party/Defeats"), (tx("Battles escaped"), "/Party/Escapes")]),
    })
}

/// The ones of `list` this save has.
fn counters(root: &Value, list: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    list.iter().filter(|(_, p)| root.pointer(p).is_some_and(Value::is_number)).map(|(n, p)| (*n, p.to_string())).collect()
}

fn ruby(root: &Value) -> Option<Layout> {
    let class_of = |v: &Value| v.get("__class__").and_then(Value::as_str).map(str::to_string);
    let mut at: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in root.as_object()? {
        let part = crate::tree::child("", k);
        match class_of(v) {
            Some(c) => {
                at.entry(c).or_insert(part);
            }
            // VX Ace: one hash of everything.
            None => {
                for (k, v) in v.as_object().into_iter().flatten() {
                    if let Some(c) = class_of(v) {
                        at.entry(c).or_insert_with(|| crate::tree::child(&part, k));
                    }
                }
            }
        }
    }
    let party = at.get("Game_Party")?;
    let data = format!("{}/@data", at.get("Game_Actors")?);
    root.pointer(&format!("{party}/@gold"))?;
    let all = root.pointer(&data)?.as_array()?;
    let one = all.iter().find(|a| a.is_object());
    let engine = match one {
        Some(a) if a.get("@param_plus").is_some() => Engine::Ace,
        Some(a) if a.get("@sp").is_some() => Engine::Xp,
        Some(a) if a.get("@mp").is_some() => Engine::Vx,
        Some(_) => return None,
        // Nobody has joined yet: the shape of the file tells.
        None if root.get("Part 3").is_none() => Engine::Ace,
        None => Engine::Vx,
    };
    let members = format!("{party}/@actors");
    let list = root.pointer(&members).and_then(Value::as_array).cloned().unwrap_or_default();
    let ids: Vec<i64> = list.iter().filter_map(|m| m.as_i64().or_else(|| m.get("@actor_id")?.as_i64())).collect();
    let mut actors = from_array(root, &data, &ids);
    for a in &mut actors {
        a.copy = list.iter().position(|m| m.get("@actor_id").and_then(Value::as_i64) == Some(a.id)).map(|i| format!("{members}/{i}"));
    }
    in_party_order(&mut actors, &ids);
    let data_of = |class: &str| at.get(class).map(|p| format!("{p}/@data")).filter(|p| root.pointer(p).is_some());
    let frames = if engine == Engine::Ace {
        at.get("Game_System").map(|s| format!("{s}/@frames_on_save"))
    } else {
        Some("/Part 2".to_string())
    };
    Some(Layout {
        engine,
        gold: format!("{party}/@gold"),
        steps: format!("{party}/@steps"),
        frames: frames.filter(|p| root.pointer(p).is_some_and(Value::is_number)).map(|p| (p, if engine == Engine::Xp { 40.0 } else { 60.0 })),
        members: (engine != Engine::Xp && list.iter().all(Value::is_i64)).then_some(members),
        actors,
        items: format!("{party}/@items"),
        weapons: Some(format!("{party}/@weapons")),
        armors: Some(format!("{party}/@armors")),
        variables: data_of("Game_Variables"),
        switches: data_of("Game_Switches"),
        self_switches: data_of("Game_SelfSwitches"),
        counters: at
            .get("Game_System")
            .map(|s| [("Times saved", format!("{s}/@save_count")), (tx("Battles fought"), format!("{s}/@battle_count"))].into_iter().filter(|(_, p)| root.pointer(p).is_some_and(Value::is_number)).collect())
            .unwrap_or_default(),
    })
}

/// A map event's own switch, from its key ("3,4,A" or `[3,4,"A"]`): map, event, letter.
pub fn self_switch(key: &str) -> Option<(i64, i64, String)> {
    let mut parts = key.trim_start_matches('[').trim_end_matches(']').split(',').map(|p| p.trim().trim_matches('"'));
    let out = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.to_string());
    parts.next().is_none().then_some(out)
}

// ----------------------------------------------------------------- the game's data

/// One entry of the game's database.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Items: 1 is an ordinary item that is used up. Armor: the part of the body it goes on. In
    /// 2000 and 2003, the item's type.
    pub kind: i64,
    /// Characters and classes that hold a second weapon where the shield goes.
    pub two_weapons: bool,
    /// Characters: the highest level.
    pub max_level: i64,
    /// Classes (or characters): (level, skill) learned on the way up.
    pub learns: Vec<(i64, i64)>,
    /// What each level costs, in the engine's own four or three numbers.
    pub curve: Vec<f64>,
}

type Table = BTreeMap<i64, Entry>;

/// What the game's data files say, for the names on the screen.
#[derive(Clone, Debug, Default)]
pub struct Db {
    pub items: Table,
    pub weapons: Table,
    pub armors: Table,
    pub skills: Table,
    pub classes: Table,
    pub actors: Table,
    pub maps: Table,
    pub switches: BTreeMap<i64, String>,
    pub variables: BTreeMap<i64, String>,
    /// Parts of the body, by the number armor gives.
    pub parts: BTreeMap<i64, String>,
    /// 2003, whose characters level on another curve than 2000's.
    pub is_2003: bool,
    /// From an `RPG_RT.ldb`, where one numbering covers items, weapons and armor.
    pub is_lcf: bool,
}

/// Names a save carries itself: some games (In Stars and Time) keep their weapon and armor tables
/// in it, so those read by name without the game's folder.
pub fn in_save(root: &Value) -> Option<Db> {
    let table = |key: &str| -> Table {
        let list = root.get(key).map(|v| v.get("@a").unwrap_or(v));
        list.and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let name = e.get("name")?.as_str()?.to_string();
                let entry = Entry { name, kind: e.get("etypeId").and_then(Value::as_i64).unwrap_or(0), ..Entry::default() };
                Some((e.get("id")?.as_i64()?, entry))
            })
            .collect()
    };
    let (weapons, armors) = (table("weapons"), table("armors"));
    (!weapons.is_empty() || !armors.is_empty()).then(|| Db { weapons, armors, ..Db::default() })
}

impl Db {
    /// The name of a carried or worn thing.
    pub fn name(&self, kind: Kind, id: i64) -> Option<&str> {
        self.table(kind).get(&id).or_else(|| self.items.get(&id).filter(|_| self.is_lcf)).map(|e| e.name.as_str())
    }
    /// Whether item `id` is an ordinary one that is used up (never a key item).
    pub fn ordinary(&self, id: i64) -> bool {
        self.items.get(&id).is_some_and(|e| if self.is_lcf { matches!(e.kind, 6 | 8) } else { e.kind == 1 })
    }
    pub fn table(&self, kind: Kind) -> &Table {
        match kind {
            Kind::Item => &self.items,
            Kind::Weapon => &self.weapons,
            Kind::Armor => &self.armors,
        }
    }
}

/// Folders to look for the game's data in, for a save at `save` or a folder the player picked.
fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for up in dir.ancestors().take(3) {
        if up.as_os_str().is_empty() {
            break;
        }
        out.push(up.to_path_buf());
        for sub in ["data", "Data", "www/data"] {
            out.push(up.join(sub));
        }
    }
    out
}

/// The files that mark a data folder of `engine`.
fn mark(engine: Engine) -> &'static str {
    match engine {
        Engine::MvMz => "System.json",
        Engine::Xp => "System.rxdata",
        Engine::Vx => "System.rvdata",
        Engine::Ace => "System.rvdata2",
        Engine::Lcf => "RPG_RT.ldb",
    }
}

/// The data folder for a save, found from where the save is.
pub fn find_data(engine: Engine, save: &Path) -> Option<PathBuf> {
    folders(save.parent()?).into_iter().find(|d| d.join(mark(engine)).is_file())
}

/// The data folder in (or beside) a folder the player picked.
pub fn data_in(engine: Engine, picked: &Path) -> Option<PathBuf> {
    [picked.to_path_buf(), picked.join("data"), picked.join("Data"), picked.join("www").join("data")].into_iter().find(|d| d.join(mark(engine)).is_file())
}

/// Files bigger than this are not a database.
const MAX_DATA: u64 = 64 << 20;

fn read(path: &Path) -> Option<Vec<u8>> {
    if std::fs::metadata(path).ok()?.len() > MAX_DATA {
        return None;
    }
    std::fs::read(path).ok()
}

/// Reads the game's data files; files that are missing or can't be read leave their names out.
pub fn load(engine: Engine, dir: &Path) -> Db {
    if engine == Engine::Lcf {
        let (Some(db), map) = (read(&dir.join("RPG_RT.ldb")), read(&dir.join("RPG_RT.lmt"))) else { return Db::default() };
        return lcf::database(&db, map.as_deref());
    }
    let ext = mark(engine).rsplit('.').next().unwrap_or("");
    let file = |name: &str| -> Value {
        let Some(raw) = read(&dir.join(format!("{name}.{ext}"))) else { return Value::Null };
        if engine == Engine::MvMz {
            let text = String::from_utf8_lossy(&raw);
            return serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(Value::Null);
        }
        crate::fmt::marshal::parse(&raw).ok().and_then(|t| t.view.pointer("/Part 1").cloned()).unwrap_or(Value::Null)
    };
    let k = if engine == Engine::MvMz { "" } else { "@" };
    let get = |e: &Value, ruby: &str, js: &str| e.get(if k.is_empty() { js.to_string() } else { format!("@{ruby}") }).cloned().unwrap_or(Value::Null);
    let table = |name: &str| -> Table {
        let v = file(name);
        let name_is_items = name == "Items";
        let entries: Vec<(i64, &Value)> = match &v {
            Value::Array(a) => a.iter().enumerate().map(|(i, e)| (i as i64, e)).collect(),
            // Map names are kept by map number.
            Value::Object(m) => m.iter().filter_map(|(k, e)| Some((k.parse().ok()?, e))).collect(),
            _ => vec![],
        };
        let mut out = Table::new();
        for (i, e) in entries {
            let id = get(e, "id", "id").as_i64().filter(|n| *n > 0).unwrap_or(i);
            let name = get(e, "name", "name").as_str().unwrap_or("").trim().to_string();
            // An empty name written once and linked to from then on.
            if name.is_empty() || name.starts_with("<same object") {
                continue;
            }
            let mut kind = [("itype_id", "itypeId"), ("etype_id", "etypeId"), ("kind", "kind")].iter().find_map(|(r, j)| get(e, r, j).as_i64()).unwrap_or(0);
            // Only what is used up counts as an ordinary item: a map or a badge may matter to the story.
            if name_is_items && kind <= 1 {
                kind = if get(e, "consumable", "consumable").as_bool() == Some(true) { 1 } else { 2 };
            }
            let learns = get(e, "learnings", "learnings")
                .as_array()
                .map(|l| l.iter().filter_map(|x| Some((get(x, "level", "level").as_i64()?, get(x, "skill_id", "skillId").as_i64()?))).collect())
                .unwrap_or_default();
            let curve = get(e, "exp_params", "expParams").as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            let max_level = [("max_level", "maxLevel"), ("final_level", "finalLevel")].iter().find_map(|(r, j)| get(e, r, j).as_i64()).unwrap_or(0);
            let two_weapons = get(e, "two_swords_style", "").as_bool() == Some(true);
            out.insert(id, Entry { name, kind, two_weapons, max_level, learns, curve });
        }
        out
    };
    let system = file("System");
    let texts = |ruby: &str, js: &str| -> BTreeMap<i64, String> {
        get(&system, ruby, js)
            .as_array()
            .map(|a| {
                a.iter()
                    .enumerate()
                    .filter_map(|(i, s)| Some((i as i64, s.as_str()?.trim().to_string())))
                    .filter(|(i, s)| *i > 0 && !s.is_empty() && !s.starts_with("<same object"))
                    .collect()
            })
            .unwrap_or_default()
    };
    let terms = |keys: &[(i64, &str)]| -> BTreeMap<i64, String> {
        let words = get(&system, "words", "words");
        let words = if words.is_null() { get(&system, "terms", "words") } else { words };
        keys.iter().filter_map(|(i, k)| Some((*i, words.get(format!("@{k}"))?.as_str()?.to_string()))).filter(|(_, s)| !s.trim().is_empty() && !s.starts_with('<')).collect()
    };
    let parts = match engine {
        Engine::MvMz => texts("", "equipTypes"),
        Engine::Ace => get(&system, "terms", "terms").get("@etypes").and_then(Value::as_array).map(|a| a.iter().enumerate().filter_map(|(i, s)| Some((i as i64, s.as_str()?.to_string()))).filter(|(_, s)| !s.starts_with("<same object") && !s.is_empty()).collect()).unwrap_or_default(),
        Engine::Xp => terms(&[(0, "armor1"), (1, "armor2"), (2, "armor3"), (3, "armor4")]),
        _ => terms(&[(0, "armor1"), (1, "armor2"), (2, "armor3"), (3, "armor4")]),
    };
    Db {
        items: table("Items"),
        weapons: table("Weapons"),
        armors: table("Armors"),
        skills: table("Skills"),
        classes: table("Classes"),
        actors: table("Actors"),
        maps: table("MapInfos"),
        switches: texts("switches", "switches"),
        variables: texts("variables", "variables"),
        parts,
        is_2003: false,
        is_lcf: false,
    }
}

// ----------------------------------------------------------------- levels

/// The experience level `level` starts at, worked out as the game does. `None` when the game's
/// numbers aren't known, or when they don't fit the level and experience the save has now (a
/// plugin or script changed the curve).
pub fn exp_for(l: &Layout, root: &Value, a: &Actor, db: Option<&Db>, level: i64) -> Option<i64> {
    let int = |f: Field| root.pointer(&l.field(root, &a.base, f)).and_then(Value::as_i64);
    let (now, exp) = (int(Field::Level)?, int(Field::Exp)?);
    if !(1..=999).contains(&level) || !(1..=999).contains(&now) {
        return None;
    }
    let curve: Box<dyn Fn(i64) -> Option<i64>> = match l.engine {
        // These two keep the whole table in the save.
        Engine::Xp | Engine::Vx => {
            let list = root.pointer(&format!("{}/@exp_list", a.base))?.as_array()?.iter().map(Value::as_i64).collect::<Option<Vec<_>>>()?;
            Box::new(move |n| list.get(usize::try_from(n).ok()?).copied().filter(|e| n == 1 || *e > 0))
        }
        Engine::MvMz | Engine::Ace => {
            let c = db?.classes.get(&int(Field::Class)?)?.curve.clone();
            let [basis, extra, a, b] = <[f64; 4]>::try_from(c).ok()?;
            if b == 0.0 {
                return None;
            }
            Box::new(move |n| {
                let v = n as f64;
                let e = (basis * (v - 1.0).powf(0.9 + a / 250.0) * v * (v + 1.0) / (6.0 + v * v / 50.0 / b) + (v - 1.0) * extra).round();
                (e.is_finite() && e < 1e12).then_some(e as i64)
            })
        }
        Engine::Lcf => {
            let db = db?;
            let class = int(Field::Class).filter(|c| *c > 0).and_then(|c| db.classes.get(&c));
            let c = class.or_else(|| db.actors.get(&a.id))?.curve.clone();
            let [base, inflation, correction] = <[f64; 3]>::try_from(c).ok()?;
            let new = db.is_2003;
            Box::new(move |n| Some(lcf::exp_at(new, base, inflation, correction, n - 1)))
        }
    };
    let (lo, hi) = (curve(now)?, curve(now + 1));
    let fits = exp >= lo && hi.is_none_or(|h| exp < h || h <= lo);
    if !fits {
        return None;
    }
    curve(level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// MZ writes its lists plainly, MV wraps them: both are found.
    #[test]
    fn both_json_shapes_are_found() {
        let mz = json!({"system": {"_framesOnSave": 3600}, "switches": {"_data": [null, true]}, "variables": {"_data": [null, 5]}, "selfSwitches": {"_data": {"1,2,A": true}},
            "actors": {"_data": [null, {"_name": "A", "_classId": 2, "_skills": [1], "_exp": {"2": 7}, "_equips": [{"_dataClass": "weapon", "_itemId": 3}, {"_dataClass": "armor", "_itemId": 0}]}, {"_name": "B"}]},
            "party": {"_gold": 5, "_actors": [2, 1], "_items": {}, "_weapons": {}, "_armors": {}}});
        let l = locate(&mz).unwrap();
        assert_eq!(l.actors.iter().map(|a| a.id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(l.field(&mz, "/actors/_data/1", Field::Exp), "/actors/_data/1/_exp/2");
        assert_eq!(l.slots(&mz, "/actors/_data/1", None).len(), 2);
        let mv = json!({"switches": {"_data": {"@c": 1, "@a": []}}, "actors": {"_data": {"@a": [null, {"_name": "A", "_skills": {"@a": [4]}}]}}, "party": {"_gold": 5, "_actors": {"@a": [1]}, "_items": {}}});
        let l = locate(&mv).unwrap();
        assert_eq!(l.actors[0].base, "/actors/_data/@a/1");
        assert_eq!(l.field(&mv, &l.actors[0].base, Field::Skills), "/actors/_data/@a/1/_skills/@a");
        assert!(locate(&json!({"party": 3, "actors": 1})).is_none());
    }

    /// A character who holds two weapons keeps the second where others keep the shield.
    #[test]
    fn a_second_weapon_is_a_weapon() {
        let hero = json!({"@mp": 1, "@weapon_id": 3, "@armor1_id": 4, "@armor2_id": 5});
        let vx = json!({"Part 1": {"__class__": "Game_Party", "@gold": 1, "@actors": [1]}, "Part 2": {"__class__": "Game_Actors", "@data": [null, hero]}, "Part 3": 1});
        let l = locate(&vx).unwrap();
        let kinds = |two_weapons: bool| {
            let db = Db { actors: [(1, Entry { two_weapons, ..Entry::default() })].into(), ..Db::default() };
            l.slots(&vx, &l.actors[0].base, Some(&db)).iter().map(|s| s.kind).collect::<Vec<_>>()
        };
        assert_eq!(kinds(true), [Kind::Weapon, Kind::Weapon, Kind::Armor]);
        assert_eq!(kinds(false), [Kind::Weapon, Kind::Armor, Kind::Armor]);
        let ace = json!({"Part 1": {"party": {"__class__": "Game_Party", "@gold": 1, "@actors": [1]}, "actors": {"__class__": "Game_Actors", "@data": [null, {"@param_plus": [], "@equips": [{"@class": "<class RPG::Weapon>", "@item_id": 1}, {"@class": "<class RPG::Weapon>", "@item_id": 2}, {"@class": "<class RPG::Armor>", "@item_id": 1}]}]}}});
        let l = locate(&ace).unwrap();
        assert_eq!(l.slots(&ace, &l.actors[0].base, None).iter().map(|s| s.kind).collect::<Vec<_>>(), [Kind::Weapon, Kind::Weapon, Kind::Armor]);
    }

    /// XP keeps whole characters in the party: an empty party isn't a list of numbers.
    #[test]
    fn an_empty_xp_party_is_left_alone() {
        let xp = json!({"Part 1": {"__class__": "Game_Party", "@gold": 1, "@actors": []}, "Part 2": {"__class__": "Game_Actors", "@data": [null, {"@sp": 1}]}});
        assert!(locate(&xp).unwrap().members.is_none());
    }

    #[test]
    fn self_switch_keys() {
        assert_eq!(self_switch("3,4,A"), Some((3, 4, "A".into())));
        assert_eq!(self_switch("[3,4,\"B\"]"), Some((3, 4, "B".into())));
        assert_eq!(self_switch("x"), None);
    }

    /// MV's default class (30, 20, 30, 30) reaches level 2 at 50 experience, as the editor's
    /// own table shows, and a save that doesn't fit the curve gives no answer.
    #[test]
    fn levels_follow_the_class_curve() {
        let root = |lv: i64, exp: i64| json!({"party": {"_gold": 0, "_actors": [1]}, "actors": {"_data": [null, {"_classId": 1, "_level": lv, "_exp": {"1": exp}}]}});
        let db = Db { classes: [(1, Entry { curve: vec![30.0, 20.0, 30.0, 30.0], ..Entry::default() })].into(), ..Db::default() };
        let r = root(1, 0);
        let l = locate(&r).unwrap();
        assert_eq!(exp_for(&l, &r, &l.actors[0], Some(&db), 1), Some(0));
        let two = exp_for(&l, &r, &l.actors[0], Some(&db), 2).unwrap();
        assert_eq!(two, 50);
        assert_eq!(exp_for(&l, &r, &l.actors[0], None, 2), None);
        let off = root(1, two);
        assert_eq!(exp_for(&l, &off, &l.actors[0], Some(&db), 3), None);
    }
}
