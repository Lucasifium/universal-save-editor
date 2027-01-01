//! X4: Foundations saves. A late-game save is a 150 MB text, so it isn't opened as an XML tree:
//! one pass finds the numbers the game screen shows (credits, faction standing, the pilot's
//! inventory, the crew's skills), and an edit rewrites just those in the file's text.
//!
//! Credits are kept in the save's info line, the player faction's account and the `money_player`
//! statistic, and the ship being flown can carry the same account (same id) again; such a line
//! is written too when its amount is the same. Standing is a `relation` from -1 to 1 in each faction's own record;
//! the game shows it as -30 to 30: ten times the logarithm of a thousand times the number, and in
//! a straight line below 5 (Egosoft's wiki, "Reputation Effects"). A faction without a line is
//! neutral. Crew skills go up to 15 (five stars); an old save writes each as its own element, a
//! newer one as attributes of `skills`. A skill that isn't written is 0.
//! Element names and limits checked against X4SaveEditor (MIT).

use crate::tree::{int_in, Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

pub const KIND: &str = "X4: Foundations save";

/// Credits the screen accepts (the game keeps them as a 64-bit number; the screen's box stops here too).
pub const MAX_CREDITS: i64 = i64::MAX / 4;
/// The most of one item the screen accepts.
const MAX_ITEMS: i128 = i32::MAX as i128;
/// Five stars.
pub const MAX_SKILL: i128 = 15;

/// Factions with a standing the player can earn, by id. Xenon, Kha'ak and the criminals are left out.
const FACTIONS: &[(&str, &str)] = &[
    ("alliance", "Alliance of the Word"),
    ("antigone", "Antigone Republic"),
    ("argon", "Argon Federation"),
    ("boron", "Queendom of Boron"),
    ("buccaneers", "Duke's Buccaneers"),
    ("court", "Court of Curbs"),
    ("fallensplit", "Fallen Families"),
    ("freesplit", "Free Families"),
    ("hatikvah", "Hatikvah Free League"),
    ("holyorder", "Holy Order of the Pontifex"),
    ("loanshark", "Vigor Syndicate"),
    ("ministry", "Ministry of Finance"),
    ("paranid", "Godrealm of the Paranid"),
    ("pioneers", "Segaris Pioneers"),
    ("scaleplate", "Scale Plate Pact"),
    ("scavenger", "Riptide Rakers"),
    ("split", "Zyarth Patriarchy"),
    ("teladi", "Teladi Company"),
    ("terran", "Terran Protectorate"),
    ("trinity", "Realm of the Trinity"),
    ("yaki", "Yaki"),
];

/// Crafting parts and trade goods the pilot can carry. Those the save already knows are offered
/// even when the pilot has none.
const ITEMS: &[(&str, &str)] = &[
    ("inv_advancedtargetingmodule", "Advanced Targeting Module"),
    ("inv_algaescrubber", "Algae Scrubber"),
    ("inv_bandages", "Bandages"),
    ("inv_carbonfilter", "Carbon Filter"),
    ("inv_crystalbit", "Crystal Bit"),
    ("inv_decryptionmodule", "Decryption Module"),
    ("inv_digitalseminar_boarding", "Digital Seminar: Boarding"),
    ("inv_digitalseminar_engineering", "Digital Seminar: Engineering"),
    ("inv_digitalseminar_management", "Digital Seminar: Management"),
    ("inv_digitalseminar_morale", "Digital Seminar: Morale"),
    ("inv_digitalseminar_piloting", "Digital Seminar: Piloting"),
    ("inv_hallucinogenics", "Hallucinogenics"),
    ("inv_herbicide", "Herbicide"),
    ("inv_hydraulicpump", "Hydraulic Pump"),
    ("inv_interfaceunit", "Interface Unit"),
    ("inv_magneticmaterial", "Magnetic Material"),
    ("inv_majaglit", "Majaglit"),
    ("inv_microgimble", "Micro Gimbal"),
    ("inv_micromotor", "Micromotor"),
    ("inv_modulartrigger", "Modular Trigger"),
    ("inv_needle", "Needle"),
    ("inv_programmablefieldarray", "Programmable Field Array"),
    ("inv_rapidsandfilter", "Rapid Sand Filter"),
    ("inv_rarespices", "Rare Spices"),
    ("inv_remotedetonator", "Remote Detonator"),
    ("inv_securitybypasssystem", "Security Bypass System"),
    ("inv_securitydecryptionsystem", "Security Decryption System"),
    ("inv_securityslicer", "Security Slicer"),
    ("inv_sedative", "Sedative"),
    ("inv_spaceflyeggs", "Spacefly Eggs"),
    ("inv_unstablecrystal", "Unstable Crystal"),
    ("modpart_enginefuelinjector_t1", "Engine Fuel Injector (basic)"),
    ("modpart_enginefuelinjector_t2", "Engine Fuel Injector (enhanced)"),
    ("modpart_enginefuelinjector_t3", "Engine Fuel Injector (exceptional)"),
    ("modpart_extendedfuelcontainer", "Extended Fuel Container"),
    ("modpart_highenergycatalyst", "High Energy Catalyst"),
    ("modpart_nividiumcrystallite", "Nividium Crystallite"),
    ("modpart_nividiumoxide", "Nividium Oxide"),
    ("modpart_shieldgeneratorcoil_t1", "Shield Generator Coil (basic)"),
    ("modpart_shieldgeneratorcoil_t2", "Shield Generator Coil (enhanced)"),
    ("modpart_shieldgeneratorcoil_t3", "Shield Generator Coil (exceptional)"),
    ("modpart_shipnanoweave_t1", "Ship Nanoweave (basic)"),
    ("modpart_shipnanoweave_t2", "Ship Nanoweave (enhanced)"),
    ("modpart_shipnanoweave_t3", "Ship Nanoweave (exceptional)"),
    ("modpart_tuningsoftware", "Tuning Software"),
    ("modpart_weaponchamber_t1", "Weapon Chamber (basic)"),
    ("modpart_weaponchamber_t2", "Weapon Chamber (enhanced)"),
    ("modpart_weaponchamber_t3", "Weapon Chamber (exceptional)"),
];

/// The five skills, by the save's own name (in the order the save writes them) and the screen's.
pub const SKILLS: [(&str, &str); 5] = [("boarding", "Boarding"), ("engineering", "Engineering"), ("management", "Management"), ("morale", "Morale"), ("piloting", "Piloting")];

type Span = (usize, usize);

fn find(b: &[u8], what: &[u8], from: usize, to: usize) -> Option<usize> {
    let to = to.min(b.len());
    (from < to).then_some(())?;
    memchr::memmem::find(&b[from..to], what).map(|p| p + from)
}

/// The value of attribute `name` in the tag starting at `tag`: (start, end) of the text inside the quotes.
fn attr(b: &[u8], tag: usize, name: &str) -> Option<Span> {
    let end = find(b, b">", tag, tag + 4096)?;
    let key = format!(" {name}=\"");
    let s = find(b, key.as_bytes(), tag, end)? + key.len();
    let e = find(b, b"\"", s, end)?;
    Some((s, e))
}

fn is(b: &[u8], tag: usize, name: &str, value: &str) -> bool {
    attr(b, tag, name).is_some_and(|(s, e)| &b[s..e] == value.as_bytes())
}

/// The start and end of what is inside the element whose tag starts at `tag`; `None` for an empty one (`<a/>`).
fn inside(b: &[u8], tag: usize, close: &[u8], to: usize) -> Option<Span> {
    let s = find(b, b">", tag, to)?;
    (b[s - 1] != b'/').then_some(())?;
    let s = s + 1 + usize::from(b.get(s + 1) == Some(&b'\n'));
    Some((s, find(b, close, s, to)?))
}

fn plain(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    super::xml::unescape(&text).unwrap_or_default().into_owned()
}

pub fn looks(text: &str) -> bool {
    let head = &text.as_bytes()[..text.len().min(4096)];
    head.starts_with(b"<?xml") && find(head, b"<savegame>", 0, head.len()).is_some() && find(head, b"<game id=\"X4\"", 0, head.len()).is_some()
}

/// The standing the game shows for a relation.
fn shown(relation: f64) -> i64 {
    let r = relation.abs();
    let n = if r < 0.0032 { r / 0.00064 } else { 10.0 * (r * 1000.0).log10() };
    (n.min(30.0) * relation.signum()).round() as i64
}

/// The relation behind a standing, as the save writes it.
fn relation(shown: i64) -> String {
    let n = shown.abs() as f64;
    let r = if n <= 5.0 { n * 0.00064 } else { 10f64.powf(n / 10.0) / 1000.0 };
    let r = (r * 1e7).round() / 1e7;
    if shown < 0 { format!("-{r}") } else { r.to_string() }
}

/// Where a number goes in the text.
#[derive(Clone, Debug)]
enum Place {
    /// Every place the number stands, and where an account at 0 gets its amount (the save
    /// leaves it out).
    Credits(Vec<Span>, Vec<usize>),
    /// The faction's own line about the player, or where one goes; the player's line about the
    /// faction if there is one; and the passing bonuses on top, which an edit clears.
    Standing { line: Result<Span, usize>, back: Option<Span>, boosts: Vec<Span> },
    Item(Span),
    /// An item written without an amount is one of it: where the amount goes.
    One(usize),
    /// Where a line for this item goes.
    NewItem(usize, &'static str),
    Skill(Span),
    /// Where an element for this skill goes.
    NewSkill(usize, &'static str),
    /// Where an attribute for this skill goes, and whether the `skills` element is still to be made.
    NewSkillAttr(usize, &'static str, bool),
}

#[derive(Clone, Debug)]
struct Text {
    raw: Vec<u8>,
    places: Vec<Place>,
}

impl Backend for Text {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        // New text by place: several things can go in at the same one.
        let mut new: BTreeMap<usize, String> = BTreeMap::new();
        let mut made: BTreeMap<usize, String> = BTreeMap::new();
        let mut changes: Vec<&(usize, Value)> = changes.iter().collect();
        // A person's skills were found last to first; new ones are written in order.
        changes.sort_by_key(|c| std::cmp::Reverse(c.0));
        for (leaf, v) in changes {
            let n = v.as_i64().ok_or(problem!(Whole))?;
            let text = n.to_string();
            match &self.places[*leaf] {
                Place::Credits(spans, amount) => {
                    spans.iter().for_each(|&(s, e)| p.add(s, e, text.clone().into_bytes()));
                    for at in amount {
                        new.entry(*at).or_default().push_str(&format!(" amount=\"{text}\""));
                    }
                }
                Place::Standing { line, back, boosts } => {
                    let text = relation(n);
                    match line {
                        Ok((s, e)) => p.add(*s, *e, text.clone().into_bytes()),
                        Err(at) => new.entry(*at).or_default().push_str(&format!("<relation faction=\"player\" relation=\"{text}\"/>\n")),
                    }
                    if let Some((s, e)) = back {
                        p.add(*s, *e, text.into_bytes());
                    }
                    boosts.iter().for_each(|&(s, e)| p.add(s, e, b"0".to_vec()));
                }
                Place::Item((s, e)) | Place::Skill((s, e)) => p.add(*s, *e, text.into_bytes()),
                Place::One(at) => new.entry(*at).or_default().push_str(&format!(" amount=\"{text}\"")),
                Place::NewItem(at, id) if n > 0 => new.entry(*at).or_default().push_str(&format!("<ware ware=\"{id}\" amount=\"{text}\"/>\n")),
                Place::NewSkill(at, id) if n > 0 => new.entry(*at).or_default().push_str(&format!("<skill type=\"{id}\" value=\"{text}\"/>\n")),
                Place::NewSkillAttr(at, id, make) if n > 0 => {
                    let to = if *make { &mut made } else { &mut new };
                    to.entry(*at).or_default().push_str(&format!(" {id}=\"{text}\""));
                }
                Place::NewItem(..) | Place::NewSkill(..) | Place::NewSkillAttr(..) => {}
            }
        }
        for (at, attrs) in made {
            new.entry(at).or_default().push_str(&format!("<skills{attrs}/>\n"));
        }
        for (at, text) in new {
            p.add(at, at, text.into_bytes());
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (lo, hi, what) = match &self.places[leaf] {
            Place::Credits(..) => (0, i128::from(MAX_CREDITS), "credits"),
            Place::Standing { .. } => (-30, 30, "standing"),
            Place::Item(_) | Place::One(_) => (1, MAX_ITEMS, "amount"),
            Place::NewItem(..) => (0, MAX_ITEMS, "amount"),
            Place::Skill(_) | Place::NewSkill(..) | Place::NewSkillAttr(..) => (0, MAX_SKILL, "skill"),
        };
        int_in(v, lo, hi, what).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Someone who works for the player: the name and the skills' part of the text.
struct Hand {
    name: String,
    area: Span,
}

/// What one pass over the ships, stations and people finds.
#[derive(Default)]
struct Found {
    /// The inside of the pilot's inventory.
    bag: Option<Span>,
    hands: Vec<Hand>,
    /// Items of `ITEMS` that anyone in the save has (so this version of the game knows them).
    known: Vec<&'static str>,
}

fn walk(b: &[u8], from: usize) -> Found {
    let mut found = Found::default();
    // Tags of the components we are inside of.
    let mut open: Vec<usize> = vec![];
    let mut mates: HashMap<usize, usize> = HashMap::new();
    let word = |at: Option<Span>| at.map(|(s, e)| plain(&b[s..e])).unwrap_or_default();
    // The ship or station around a component: its code, or the name the player gave it.
    let home = |open: &[usize]| {
        let ship = open.iter().rev().find(|&&t| attr(b, t, "class").is_some_and(|(s, e)| b[s..e].starts_with(b"ship") || b[s..e].starts_with(b"station")));
        ship.map(|&t| [word(attr(b, t, "name")), word(attr(b, t, "code"))].iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" ")).unwrap_or_default()
    };
    let mut at = from;
    while let Some(tag) = find(b, b"<", at, b.len()) {
        at = tag + 1;
        let rest = &b[tag..];
        if rest.starts_with(b"<component ") {
            let Some(end) = find(b, b">", tag, b.len()) else { break };
            if b[end - 1] != b'/' {
                open.push(tag);
            }
            at = end;
        } else if rest.starts_with(b"</component>") {
            open.pop();
        } else if rest.starts_with(b"<inventory>") {
            if found.bag.is_none() && open.last().is_some_and(|&t| is(b, t, "class", "player")) {
                found.bag = inside(b, tag, b"</inventory>", b.len());
            }
        } else if let Some(id) = rest.strip_prefix(b"<ware ware=\"") {
            if !(id.starts_with(b"inv_") || id.starts_with(b"modpart_")) {
                continue;
            }
            let id = &id[..id.iter().take(64).position(|&c| c == b'"').unwrap_or(0)];
            if let Some((id, _)) = ITEMS.iter().find(|i| i.0.as_bytes() == id) {
                if !found.known.contains(id) {
                    found.known.push(id);
                }
            }
        } else if rest.starts_with(b"<traits ") || rest.starts_with(b"<traits>") {
            // A named member of the crew: a captain or a manager.
            let Some(&npc) = open.last() else { continue };
            if !is(b, npc, "class", "npc") || !is(b, npc, "owner", "player") {
                continue;
            }
            let Some(area) = inside(b, tag, b"</traits>", b.len()) else { continue };
            // Up to the next person or thing.
            let end = [&b"<component "[..], b"</component>"].iter().filter_map(|t| find(b, t, area.1, b.len())).min().unwrap_or(b.len());
            let Some(post) = find(b, b"<entity ", area.1, end).and_then(|e| attr(b, e, "post")) else { continue };
            let post = match &b[post.0..post.1] {
                b"aipilot" => "captain",
                b"manager" => "manager",
                b"shiptrader" => "ship trader",
                b"engineer" => "engineer",
                _ => continue,
            };
            found.hands.push(Hand { name: format!("{}, {post}, {}", word(attr(b, npc, "name")), home(&open)), area });
        } else if rest.starts_with(b"<person ") {
            let Some(&ship) = open.last() else { continue };
            if !is(b, ship, "owner", "player") {
                continue;
            }
            let role = match attr(b, tag, "role").map(|(s, e)| &b[s..e]) {
                Some(b"service") => "crew",
                Some(b"marine") => "marine",
                _ => continue,
            };
            let Some(area) = inside(b, tag, b"</person>", b.len()) else { continue };
            let n = mates.entry(ship).or_default();
            *n += 1;
            found.hands.push(Hand { name: format!("{}, {role} {n}", home(&open)), area });
            at = area.1;
        }
    }
    found
}

/// The view and where its numbers are, while they are put together.
struct Reader<'a> {
    b: &'a [u8],
    places: Vec<Place>,
    editable: HashMap<String, usize>,
}

impl Reader<'_> {
    fn num(&self, (s, e): Span) -> Option<i64> {
        std::str::from_utf8(&self.b[s..e]).ok()?.parse().ok()
    }

    fn add(&mut self, ptr: String, place: Place) {
        self.editable.insert(ptr, self.places.len());
        self.places.push(place);
    }

    fn standing(&mut self, from: usize) -> Map<String, Value> {
        let b = self.b;
        let mut out = Map::new();
        let Some(end) = find(b, b"</factions>", from, b.len()) else { return out };
        let faction = |id: &str| {
            let tag = find(b, format!("<faction id=\"{id}\"").as_bytes(), from, end)?;
            let (s, e) = inside(b, tag, b"</faction>", end)?;
            let rel = find(b, b"<relations", s, e)?;
            let locked = is(b, rel, "locked", "1");
            Some((inside(b, rel, b"</relations>", e)?, locked))
        };
        // The number of an element about `who` (a lasting relation, or a passing booster).
        let line = |(s, e): Span, tag: &str, who: &str| attr(b, find(b, format!("<{tag} faction=\"{who}\"").as_bytes(), s, e)?, "relation");
        let me = faction("player").map(|f| f.0);
        for &(id, name) in FACTIONS {
            let Some((area, false)) = faction(id) else { continue };
            let own = line(area, "relation", "player");
            let back = me.and_then(|m| line(m, "relation", id));
            let now = own.or(back).and_then(|(s, e)| std::str::from_utf8(&b[s..e]).ok()?.parse::<f64>().ok()).filter(|r| r.abs() <= 1.0);
            if own.is_some() && now.is_none() {
                continue;
            }
            let boosts = [line(area, "booster", "player"), me.and_then(|m| line(m, "booster", id))].into_iter().flatten().collect();
            self.add(format!("/Standing/{name}"), Place::Standing { line: own.ok_or(area.0), back, boosts });
            out.insert(name.into(), shown(now.unwrap_or(0.0)).into());
        }
        out
    }

    fn bag(&mut self, area: Span, known: &[&str]) -> Map<String, Value> {
        let b = self.b;
        let mut out = Map::new();
        let mut seen = vec![];
        let mut at = area.0;
        while let Some(tag) = find(b, b"<ware ", at, area.1) {
            at = tag + 1;
            let Some((s, e)) = attr(b, tag, "ware") else { continue };
            let id = String::from_utf8_lossy(&b[s..e]);
            let Some(name) = ITEMS.iter().find(|i| i.0 == id).map(|i| i.1.to_string()).or_else(|| (id.starts_with("inv_") || id.starts_with("modpart_")).then(|| id.to_string())) else { continue };
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            let (place, n) = match attr(b, tag, "amount") {
                Some(at) => match self.num(at) {
                    Some(n) => (Place::Item(at), n),
                    None => continue,
                },
                None => (Place::One(e + 1), 1),
            };
            self.add(format!("/Inventory/{}", crate::tree::esc(&name)), place);
            out.insert(name, n.into());
        }
        for &(id, name) in ITEMS {
            if !seen.iter().any(|s| s == name) && known.contains(&id) {
                self.add(format!("/Inventory/{name}"), Place::NewItem(area.1, id));
                out.insert(name.into(), 0.into());
            }
        }
        out
    }

    fn crew(&mut self, hands: Vec<Hand>) -> Vec<Value> {
        let b = self.b;
        // Newer saves write the skills as attributes of one element.
        let newer = !hands.is_empty() && find(b, b"<skills ", 0, b.len()).is_some();
        let mut out = vec![];
        for (i, Hand { name, area }) in hands.into_iter().enumerate() {
            let has = |tag: &[u8]| find(b, tag, area.0, area.1).is_some();
            let together = has(b"<skills") || newer && !has(b"<skill ");
            let mut row = Map::new();
            row.insert("Name".into(), name.into());
            let all = if together { find(b, b"<skills", area.0, area.1) } else { None };
            // Where a new skill's element goes: they are kept in the order of their names.
            let mut next = area.1;
            for &(id, label) in SKILLS.iter().rev() {
                let ptr = format!("/Crew/{i}/{label}");
                let have = if together {
                    all.and_then(|t| attr(b, t, id))
                } else {
                    let line = find(b, format!("<skill type=\"{id}\"").as_bytes(), area.0, area.1);
                    next = line.unwrap_or(next);
                    line.and_then(|t| attr(b, t, "value"))
                };
                let (place, n) = match have {
                    Some(at) => match self.num(at) {
                        Some(n) => (Place::Skill(at), n),
                        None => continue,
                    },
                    None if !together => (Place::NewSkill(next, id), 0),
                    None => (all.map_or(Place::NewSkillAttr(area.1, id, true), |t| Place::NewSkillAttr(t + "<skills".len(), id, false)), 0),
                };
                self.add(ptr, place);
                row.insert(label.into(), n.into());
            }
            out.push(Value::Object(row));
        }
        out
    }
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    if !looks(text) {
        return Err(problem!(OtherFile, "not an X4: Foundations save").into());
    }
    let b = text.as_bytes();
    let bad = || "unexpected X4: Foundations save layout".to_string();
    let info = find(b, b"<info>", 0, 4096).ok_or_else(bad)?;
    let info_end = find(b, b"</info>", info, info + 65536).ok_or_else(bad)?;
    let tag = |name: &[u8]| find(b, name, info, info_end);
    let text_at = |(s, e): Span| plain(&b[s..e]);
    let mut r = Reader { b, places: vec![], editable: HashMap::new() };

    let mut root = Map::new();
    let player = tag(b"<player ").ok_or_else(bad)?;
    root.insert("Pilot".into(), attr(b, player, "name").map(text_at).unwrap_or_default().into());
    root.insert("Save".into(), tag(b"<save ").and_then(|t| attr(b, t, "name")).map(text_at).unwrap_or_default().into());
    root.insert("Game version".into(), tag(b"<game ").and_then(|t| attr(b, t, "version")).map(text_at).unwrap_or_default().into());

    let line = attr(b, player, "money").ok_or_else(bad)?;
    let mut credits = vec![line];
    let factions = find(b, b"<factions>", info_end, b.len());
    let me = factions.and_then(|f| find(b, b"<faction id=\"player\"", f, b.len())).and_then(|t| inside(b, t, b"</faction>", b.len()));
    let tag = me.and_then(|(s, e)| find(b, b"<account ", s, e));
    let account = tag.and_then(|t| attr(b, t, "amount"));
    let mut no_amount: Vec<usize> = tag.filter(|_| account.is_none()).map(|t| t + "<account".len()).into_iter().collect();
    let stat = find(b, b"<stat id=\"money_player\" ", info_end, b.len()).and_then(|t| attr(b, t, "value"));
    // An account the save writes in a way we don't know must not be left behind.
    for at in [account, stat].into_iter().flatten() {
        r.num(at).ok_or_else(bad)?;
        credits.push(at);
    }
    let shown = r.num(account.unwrap_or(line)).ok_or_else(bad)?;
    // The same account written again elsewhere (on the ship being flown).
    if let Some((t, (s, e))) = tag.and_then(|t| Some((t, attr(b, t, "id")?))) {
        let again = [&b"<account id=\""[..], &b[s..e], b"\""].concat();
        for other in memchr::memmem::find_iter(b, &again).filter(|&o| o != t) {
            match attr(b, other, "amount") {
                Some(at) if r.num(at) == Some(shown) => credits.push(at),
                None if shown == 0 => no_amount.push(other + "<account".len()),
                _ => {}
            }
        }
    }
    root.insert("Credits".into(), shown.into());
    r.add("/Credits".into(), Place::Credits(credits, no_amount));

    if let Some(at) = factions {
        let standing = r.standing(at);
        root.insert("Standing".into(), standing.into());
    }
    let found = walk(b, info_end);
    if let Some(area) = found.bag {
        let bag = r.bag(area, &found.known);
        root.insert("Inventory".into(), bag.into());
    }
    let crew = r.crew(found.hands);
    if !crew.is_empty() {
        root.insert("Crew".into(), crew.into());
    }
    let Reader { places, editable, .. } = r;
    Ok(TreeDoc::new(json!(root), editable, KIND, Box::new(Text { raw: b.to_vec(), places })))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<savegame>\n<info>\n<save name=\"Quick\" date=\"1\"/>\n<game id=\"X4\" version=\"120\" build=\"323307\"/>\n<player name=\"Pilot\" location=\"{1,2}\" money=\"1000\"/>\n</info>\n";
    const FACTIONS_TEXT: &str = "<universe>\n<factions>\n<faction id=\"argon\">\n<relations>\n<relation faction=\"player\" relation=\"0.1\"/>\n<booster faction=\"player\" relation=\"0.004\" time=\"7\"/>\n</relations>\n<account id=\"[0x1]\" amount=\"5\"/>\n</faction>\n<faction id=\"teladi\">\n<relations>\n<relation faction=\"argon\" relation=\"0.1\"/>\n</relations>\n</faction>\n<faction id=\"yaki\">\n<relations locked=\"1\">\n<relation faction=\"player\" relation=\"-1\"/>\n</relations>\n</faction>\n<faction id=\"player\">\n<relations>\n<relation faction=\"scaleplate\" relation=\"-0.0032\"/>\n<booster faction=\"argon\" relation=\"0.004\" time=\"7\"/>\n</relations>\n<account id=\"[0x256]\" amount=\"1000\"/>\n</faction>\n</factions>\n";
    const SHIP: &str = "<component class=\"ship_s\" code=\"ABC-123\" owner=\"player\" id=\"1\">\n<component class=\"npc\" name=\"Ann\" owner=\"player\">\n<traits flags=\"x\">\n<skill type=\"morale\" value=\"2\"/>\n</traits>\n<entity type=\"officer\" post=\"aipilot\"/>\n</component>\n<component class=\"npc\" name=\"Shop\" owner=\"player\">\n<traits flags=\"x\">\n<skill type=\"morale\" value=\"2\"/>\n</traits>\n<entity type=\"crowd\"/>\n</component>\n<component class=\"player\" name=\"P\" owner=\"player\">\n<inventory>\n<ware ware=\"software_a\"/>\n<ware ware=\"inv_unstablecrystal\"/>\n<ware ware=\"inv_spaceflyeggs\" amount=\"8\"/>\n</inventory>\n</component>\n<people>\n<person macro=\"m\" role=\"marine\">\n<npcseed seed=\"9\"/>\n<skill type=\"boarding\" value=\"5\"/>\n<skill type=\"piloting\" value=\"3\"/>\n</person>\n</people>\n</component>\n<component class=\"ship_s\" code=\"XYZ-999\" owner=\"argon\">\n<component class=\"cockpit\"/>\n<component class=\"npc\" owner=\"argon\">\n<inventory>\n<ware ware=\"inv_securityslicer\" amount=\"2\"/>\n</inventory>\n</component>\n<people>\n<person macro=\"m\" role=\"service\">\n<skill type=\"morale\" value=\"1\"/>\n</person>\n</people>\n</component>\n</universe>\n";
    const TAIL: &str = "<stats>\n<stat id=\"money_player\" value=\"1000\"/>\n</stats>\n</savegame>\n";

    fn save() -> String {
        [HEAD, FACTIONS_TEXT, SHIP, TAIL].concat()
    }

    fn edited(text: &str, edits: &[(&str, i64)]) -> String {
        let mut doc = parse(text).unwrap();
        for &(p, v) in edits {
            doc.set(p, v.into()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        out
    }

    #[test]
    fn only_the_edited_numbers_change() {
        let save = save();
        assert!(looks(&save));
        let doc = parse(&save).unwrap();
        assert!(matches!(crate::game_ui::detect(KIND, &doc.view), Some(crate::game_ui::Game::Simple(i)) if crate::game_ui::simple::game_name(i) == "X4: Foundations"));
        assert_eq!(doc.to_bytes().unwrap(), save.as_bytes());
        assert_eq!(doc.view["Credits"], 1000);
        assert_eq!(doc.view["Standing"], json!({"Argon Federation": 20, "Teladi Company": 0}), "a locked faction is left out");
        assert_eq!(doc.view["Inventory"], json!({"Unstable Crystal": 1, "Spacefly Eggs": 8, "Security Slicer": 0}));
        assert_eq!(doc.view["Crew"], json!([
            {"Name": "Ann, captain, ABC-123", "Piloting": 0, "Morale": 2, "Management": 0, "Engineering": 0, "Boarding": 0},
            {"Name": "ABC-123, marine 1", "Piloting": 3, "Morale": 0, "Management": 0, "Engineering": 0, "Boarding": 5},
        ]));
        let out = edited(&save, &[("/Credits", 77), ("/Standing/Argon Federation", 30), ("/Standing/Teladi Company", -5), ("/Inventory/Unstable Crystal", 4), ("/Inventory/Spacefly Eggs", 9), ("/Inventory/Security Slicer", 3)]);
        let want = save
            .replace("money=\"1000\"", "money=\"77\"")
            .replace("amount=\"1000\"", "amount=\"77\"")
            .replace("value=\"1000\"", "value=\"77\"")
            .replacen("faction=\"player\" relation=\"0.1\"", "faction=\"player\" relation=\"1\"", 1)
            .replace("relation=\"0.004\"", "relation=\"0\"")
            .replace("<relations>\n<relation faction=\"argon\" relation=\"0.1\"/>", "<relations>\n<relation faction=\"player\" relation=\"-0.0032\"/>\n<relation faction=\"argon\" relation=\"0.1\"/>")
            .replace("\"inv_unstablecrystal\"", "\"inv_unstablecrystal\" amount=\"4\"")
            .replace("<ware ware=\"inv_spaceflyeggs\" amount=\"8\"/>\n", "<ware ware=\"inv_spaceflyeggs\" amount=\"9\"/>\n<ware ware=\"inv_securityslicer\" amount=\"3\"/>\n");
        assert_eq!(out, want);
    }

    #[test]
    fn a_skill_that_is_not_written_yet_goes_in_its_place() {
        let out = edited(&save(), &[("/Crew/0/Boarding", 15), ("/Crew/0/Engineering", 14), ("/Crew/0/Morale", 13), ("/Crew/0/Piloting", 12), ("/Crew/1/Management", 11)]);
        assert!(out.contains("<traits flags=\"x\">\n<skill type=\"boarding\" value=\"15\"/>\n<skill type=\"engineering\" value=\"14\"/>\n<skill type=\"morale\" value=\"13\"/>\n<skill type=\"piloting\" value=\"12\"/>\n</traits>\n<entity type=\"officer\""), "{out}");
        assert!(out.contains("<skill type=\"boarding\" value=\"5\"/>\n<skill type=\"management\" value=\"11\"/>\n<skill type=\"piloting\" value=\"3\"/>"));
        assert!(parse(&save()).unwrap().set("/Crew/0/Piloting", 16.into()).is_err());
    }

    #[test]
    fn newer_saves_keep_the_skills_in_one_element() {
        let newer = save().replace("<skill type=\"boarding\" value=\"5\"/>\n<skill type=\"piloting\" value=\"3\"/>", "<skills boarding=\"5\" piloting=\"3\"/>").replace("<skill type=\"morale\" value=\"2\"/>\n", "");
        let out = edited(&newer, &[("/Crew/0/Piloting", 9), ("/Crew/0/Morale", 8), ("/Crew/1/Piloting", 7), ("/Crew/1/Morale", 6)]);
        assert!(out.contains("<traits flags=\"x\">\n<skills morale=\"8\" piloting=\"9\"/>\n</traits>\n<entity type=\"officer\""), "{out}");
        assert!(out.contains("<skills morale=\"6\" boarding=\"5\" piloting=\"7\"/>"), "{out}");
    }

    #[test]
    fn standing_reads_back_as_set() {
        for n in -30..=30 {
            assert_eq!(shown(relation(n).parse().unwrap()), n);
        }
        assert_eq!((shown(0.7), shown(1.0), shown(0.01), shown(-0.0032), relation(20)), (28, 30, 10, -5, "0.1".to_string()));
    }

    /// What an account at 0 looks like, an amount nobody could have, and things in the traits' way.
    #[test]
    fn odd_places_are_handled() {
        let odd = save()
            .replace("<account id=\"[0x256]\" amount=\"1000\"/>", "<account id=\"[0x256]\"/>")
            .replace("\"inv_spaceflyeggs\" amount=\"8\"", "\"inv_spaceflyeggs\" amount=\"x\"")
            .replace("</traits>\n<entity type=\"officer\"", "</traits>\n<value type=\"component\"/>\n<entity type=\"officer\"");
        let doc = parse(&odd).unwrap();
        assert_eq!(doc.view["Inventory"].get("Spacefly Eggs"), None);
        assert_eq!(doc.view["Crew"][0]["Name"], "Ann, captain, ABC-123");
        assert!(edited(&odd, &[("/Credits", 9)]).contains("<account amount=\"9\" id=\"[0x256]\"/>"));
    }

    #[test]
    fn a_cut_save_never_crashes() {
        let save = save();
        assert!(!looks("<?xml version=\"1.0\"?>\n<savegame>\n<info>\n<game id=\"X3\"/>"));
        for n in 0..save.len() {
            let _ = parse(&save[..n]);
        }
    }

    #[test]
    fn the_account_on_the_ship_follows_when_it_agrees() {
        let ship = |amount: &str| save().replace("<people>\n<person macro=\"m\" role=\"marine\">", &format!("<account id=\"[0x256]\"{amount}/>\n<people>\n<person macro=\"m\" role=\"marine\">"));
        assert!(edited(&ship(" amount=\"1000\""), &[("/Credits", 77)]).contains("<account id=\"[0x256]\" amount=\"77\"/>\n<people>"));
        assert!(edited(&ship(" amount=\"40\""), &[("/Credits", 77)]).contains("<account id=\"[0x256]\" amount=\"40\"/>"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", save().as_bytes(), 30);
    }
}
