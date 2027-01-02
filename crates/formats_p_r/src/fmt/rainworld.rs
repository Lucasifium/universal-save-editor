//! Rain World `sav`: a .NET DataContract `Hashtable` written as XML (UTF-8 with a byte order
//! mark, often padded with NUL bytes). The value under the key `save` is a 32-character MD5
//! checksum followed by the progression text, whose parts are split by `<progDivA>`,
//! `<svA>`/`<svB>` and `<dpA>`/`<dpB>` markers (escaped in the XML). The checksum is the MD5 of
//! the unescaped text and a salt. Layout and salt as published by the MIT rain-world-save-editor
//! (rostok); the code here is written fresh.
//!
//! Values are edited in place, flags (a name with nothing after it) are put in or taken out, and
//! the lists of unlocked tokens are written again. The checksum is made anew and the file keeps
//! its size (the NUL padding grows or shrinks to make up for it). What the parts mean follows
//! the MIT RainWorldSaveEditor (Marioalexsan, Vultumast).

use crate::tree::{child, f32_value, int_in, Backend, Patches, TreeDoc};
use md5::{Digest, Md5};
use crate::i18n::tx;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Rain World save";

/// The checksum salt (characters 64 to 160 of the string the game encrypts with).
const SALT: &str = "WY+Nhg+PuYNEz6WVOo9DpOoPZ11fT3DuTU9WigSP9yeKT8U+EQ/EghqPxKqbj8AAIA/pihwPzuncT9L2XI/In50PzpJdj9D4n";

const BOM: &[u8] = b"\xEF\xBB\xBF";

pub fn looks(d: &[u8]) -> bool {
    let d = d.strip_prefix(BOM).unwrap_or(d);
    let head = &d[..d.len().min(600)];
    d.starts_with(b"<ArrayOfKeyValueOfanyTypeanyType")
        && (crate::fmt::find_bytes(head, b"System.Collections.Hashtable\"").is_some() || crate::fmt::find_bytes(head, b"<KeyValueOfanyTypeanyType>").is_some())
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let c = match ent {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|n| n.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn checksum(escaped_payload: &str) -> String {
    let mut h = Md5::new();
    h.update(unescape(escaped_payload).as_bytes());
    h.update(SALT.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The text of each `<anyType>` in the element `list` (`Keys` or `Values`), with where it is.
fn strings_in(text: &str, list: &str) -> Vec<(usize, usize)> {
    let open = format!("<{list} ");
    let close = format!("</{list}>");
    let Some(start) = text.find(&open) else { return vec![] };
    let Some(end) = text[start..].find(&close).map(|e| start + e) else { return vec![] };
    let mut out = vec![];
    let mut i = start;
    while let Some(at) = text[i..end].find("<anyType") {
        let tag = i + at;
        let Some(gt) = text[tag..end].find('>').map(|g| tag + g) else { break };
        if text[..gt].ends_with('/') {
            out.push((gt + 1, gt + 1));
            i = gt + 1;
            continue;
        }
        let Some(close) = text[gt..end].find("</anyType>").map(|c| gt + c) else { break };
        out.push((gt + 1, close));
        i = close + 10;
    }
    out
}

/// The (key text, value range) pairs of the file, in either layout the game has written: a
/// serialized `Hashtable` (`<Keys>` and `<Values>` lists) or `<KeyValueOfanyTypeanyType>` pairs.
fn pairs(text: &str) -> Vec<(String, (usize, usize))> {
    let keys = strings_in(text, "Keys");
    let values = strings_in(text, "Values");
    if !keys.is_empty() && keys.len() == values.len() {
        return keys.iter().zip(values).map(|(&(s, e), v)| (text[s..e].to_string(), v)).collect();
    }
    let mut out = vec![];
    let mut i = 0;
    while let Some(at) = text[i..].find("<KeyValueOfanyTypeanyType>") {
        let start = i + at;
        let Some(end) = text[start..].find("</KeyValueOfanyTypeanyType>").map(|e| start + e) else { break };
        let inner = |tag: &str| -> Option<(usize, usize)> {
            let open = text[start..end].find(&format!("<{tag} ")).or_else(|| text[start..end].find(&format!("<{tag}>")))? + start;
            let gt = text[open..end].find('>')? + open + 1;
            let close = text[gt..end].find(&format!("</{tag}>"))? + gt;
            Some((gt, close))
        };
        if let (Some((ks, ke)), Some(v)) = (inner("Key"), inner("Value")) {
            out.push((text[ks..ke].to_string(), v));
        }
        i = end;
    }
    out
}

/// How a value sits in the text (positions in the file).
#[derive(Clone, Debug)]
enum Slot {
    Int { start: usize, end: usize, min: i128, max: i128 },
    /// A liking, from -1 to 1.
    Float { start: usize, end: usize },
    /// One of a few texts at the same place, by the name the screen shows.
    Pick { start: usize, end: usize, texts: Vec<(&'static str, String)> },
    /// A flag that is there or not: `text` goes in at `start`, or `start..end` goes.
    Flag { start: usize, end: usize, text: String },
    /// A name in a list of unlocked tokens.
    Token { list: usize, name: &'static str },
}

/// A comma list of tokens: where its names are, or where the whole list goes when the save has none.
#[derive(Clone, Debug)]
struct Tokens {
    start: usize,
    end: usize,
    /// The list's own name in front, for a save without it.
    wrap: Option<&'static str>,
    names: Vec<String>,
}

#[derive(Clone, Debug)]
struct RwBackend {
    raw: Vec<u8>,
    /// Where the `save` value (checksum + text) starts and ends in `raw`.
    value: (usize, usize),
    slots: Vec<Slot>,
    lists: Vec<Tokens>,
}

impl RwBackend {
    /// The replacement for one changed value (tokens are done per list).
    fn patch(&self, leaf: usize, v: &Value) -> Result<Option<(usize, usize, String)>, String> {
        Ok(match self.slots.get(leaf).ok_or(problem!(NotInGame))? {
            Slot::Int { start, end, min, max } => Some((*start, *end, int_in(v, *min, *max, "this number")?.to_string())),
            Slot::Float { start, end } => {
                let n = v.as_f64().filter(|n| (-1.0..=1.0).contains(n)).ok_or("this must be a number from -1 to 1")?;
                Some((*start, *end, (n as f32).to_string()))
            }
            Slot::Pick { start, end, texts } => {
                let t = v.as_str().and_then(|v| texts.iter().find(|t| t.0 == v)).ok_or(problem!(PickOne))?;
                Some((*start, *end, t.1.clone()))
            }
            Slot::Flag { start, end, text } => {
                let on = v.as_bool().ok_or(problem!(OnOff))?;
                Some((*start, *end, if on { text.clone() } else { String::new() }))
            }
            Slot::Token { .. } => {
                v.as_bool().ok_or(problem!(OnOff))?;
                None
            }
        })
    }
}

impl Backend for RwBackend {
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if matches!(self.slots.get(leaf), Some(Slot::Float { .. })) { crate::tree::round_f32(v) } else { v }
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        // The game pads the file after the XML (NULs, spaces, a line break); the padding
        // grows or shrinks so the file keeps its size.
        let body_end = self.raw.iter().rposition(|&b| b == b'>').map_or(self.raw.len(), |i| i + 1);
        let (body, tail) = self.raw.split_at(body_end);
        let mut all = vec![];
        let mut lists: HashMap<usize, Vec<String>> = HashMap::new();
        for (leaf, v) in changes {
            if let Some(patch) = self.patch(*leaf, v)? {
                all.push(patch);
            } else if let Slot::Token { list, name } = &self.slots[*leaf] {
                let names = lists.entry(*list).or_insert_with(|| self.lists[*list].names.clone());
                names.retain(|n| n != name);
                if v.as_bool() == Some(true) {
                    names.push(name.to_string());
                }
            }
        }
        for (i, names) in lists {
            let t = &self.lists[i];
            let mut text = names.join(",");
            if let Some(key) = t.wrap.filter(|_| !names.is_empty()) {
                text = format!("{key}&lt;mpdB&gt;{text}&lt;mpdA&gt;");
            }
            all.push((t.start, t.end, text));
        }
        let mut p = Patches::default();
        let mut delta: isize = 0;
        for (start, end, text) in all {
            delta += text.len() as isize - (end - start) as isize;
            p.add(start, end, text.into_bytes());
        }
        let mut out = p.apply(body)?;
        let (vs, ve) = self.value;
        let ve = (ve as isize + delta) as usize;
        let text = std::str::from_utf8(out.get(vs + 32..ve).ok_or("the save text moved")?).map_err(|e| e.to_string())?;
        let sum = checksum(text);
        out[vs..vs + 32].copy_from_slice(sum.as_bytes());
        match tail.first() {
            Some(&fill) if fill == 0 || fill == b' ' => {
                let lead = tail.iter().take_while(|&&b| b == fill).count();
                if delta > 0 {
                    out.extend_from_slice(&tail[(delta as usize).min(lead)..]);
                } else {
                    out.extend(std::iter::repeat(fill).take(delta.unsigned_abs()));
                    out.extend_from_slice(tail);
                }
            }
            _ => out.extend_from_slice(tail),
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.patch(leaf, v).map(|_| ())
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        match self.slots.get(leaf)? {
            Slot::Pick { texts, .. } => Some(Arc::new(texts.iter().map(|t| t.0.to_string()).collect())),
            _ => None,
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// `NAME<b>VALUE` parts of `text` (escaped) split by `<a>`, with absolute offsets of each value.
fn fields<'a>(text: &'a str, base: usize, a: &str, b: &str) -> Vec<(&'a str, usize, usize)> {
    let sep_a = format!("&lt;{a}&gt;");
    let sep_b = format!("&lt;{b}&gt;");
    let mut out = vec![];
    let mut pos = 0;
    for part in text.split(sep_a.as_str()) {
        if let Some(i) = part.find(sep_b.as_str()) {
            let vstart = base + pos + i + sep_b.len();
            out.push((&part[..i], vstart, base + pos + part.len()));
        } else {
            out.push((part, base + pos + part.len(), base + pos + part.len()));
        }
        pos += part.len() + sep_a.len();
    }
    out
}

const CAMPAIGN: &[(&str, &str, i128, i128)] = &[
    ("CYCLENUM", "Cycle", 0, i32::MAX as i128),
    ("FOOD", "Food", 0, 20),
    ("TOTFOOD", "Food eaten", 0, i32::MAX as i128),
    ("TOTTIME", "Seconds alive", 0, i32::MAX as i128),
];
const PERSIST: &[(&str, &str, i128, i128)] = &[
    ("KARMA", "Karma (0 to 9)", 0, 9),
    ("KARMACAP", "Karma cap (0 to 9)", 0, 9),
    ("REINFORCEDKARMA", "Karma flower (0 or 1)", 0, 1),
    ("DEATHS", "Deaths", 0, i32::MAX as i128),
    ("SURVIVES", "Cycles survived", 0, i32::MAX as i128),
];

/// The slugcats' names; the save has short ones for some.
fn slugcat(id: &str) -> &str {
    match id {
        "White" => "Survivor",
        "Yellow" => "Monk",
        "Red" => "Hunter",
        "Spear" => "Spearmaster",
        "Night" => "Nightcat",
        _ => id,
    }
}

const REGIONS: &[(&str, &str)] = &[
    ("SU", "Outskirts"),
    ("HI", "Industrial Complex"),
    ("CC", "Chimney Canopy"),
    ("GW", "Garbage Wastes"),
    ("SH", "Shaded Citadel"),
    ("SL", "Shoreline"),
    ("SI", "Sky Islands"),
    ("LF", "Farm Arrays"),
    ("UW", "The Exterior"),
    ("SS", "Five Pebbles"),
    ("SB", "Subterranean"),
    ("DS", "Drainage System"),
    ("VS", "Pipeyard"),
    ("OE", "Outer Expanse"),
    ("MS", "Submerged Superstructure"),
    ("LM", "Waterfront Facility"),
    ("DM", "Looks to the Moon"),
    ("LC", "Metropolis"),
    ("RM", "The Rot"),
    ("CL", "Silent Construct"),
    ("UG", "Undergrowth"),
    ("HR", "Rubicon"),
];

fn region(id: &str) -> &str {
    REGIONS.iter().find(|r| r.0 == id).map_or(id, |r| r.1)
}

/// Creatures and things that can be unlocked for the sandbox.
const SANDBOX: &[(&str, &str)] = &[
    ("BigCentipede", "Large centipede"),
    ("BigEel", "Leviathan"),
    ("BigNeedleWorm", "Adult noodlefly"),
    ("BlackLizard", "Black lizard"),
    ("BlueLizard", "Blue lizard"),
    ("BrotherLongLegs", "Brother Long Legs"),
    ("Centiwing", "Centiwing"),
    ("CicadaA", "Squidcada"),
    ("CyanLizard", "Cyan lizard"),
    ("DandelionPeach", "Dandelion peach"),
    ("DangleFruit", "Blue fruit"),
    ("DropBug", "Dropwig"),
    ("EggBug", "Eggbug"),
    ("ElectricSpear", "Electric spear"),
    ("EnergyCell", "Rarefaction cell"),
    ("FireBug", "Firebug"),
    ("FireEgg", "Firebug egg"),
    ("FireSpear", "Explosive spear"),
    ("FirecrackerPlant", "Cherrybomb"),
    ("FlareBomb", "Flashbang"),
    ("FlyLure", "Batnip"),
    ("Hazer", "Hazer"),
    ("HellSpear", "Fire spear"),
    ("KingVulture", "King vulture"),
    ("LanternMouse", "Lantern mouse"),
    ("PoleMimic", "Pole plant"),
    ("PuffBall", "Spore puff"),
    ("Scavenger", "Scavenger"),
    ("ScavengerBomb", "Grenade"),
    ("SeaLeech", "Sea leech"),
    ("SlimeMold", "Slime mold"),
    ("SmallCentipede", "Baby centipede"),
    ("Snail", "Snail"),
    ("SpitLizard", "Caramel lizard"),
    ("SpitterSpider", "Spitter spider"),
    ("SporePlant", "Beehive"),
    ("TentaclePlant", "Monster kelp"),
    ("TubeWorm", "Grappling worm"),
    ("Vulture", "Vulture"),
    ("VultureGrub", "Vulture grub"),
    ("VultureMask", "Vulture mask"),
    ("WaterNut", "Bubble fruit"),
    ("WhiteLizard", "White lizard"),
    ("YellowLizard", "Yellow lizard"),
];

/// The lists of unlocked tokens: the save's name, the screen's, and the names the game has given
/// out (as found in saves). A list the Downpour expansion added is only offered where the save has it.
type TokenList = (&'static str, &'static str, &'static [&'static str], bool);
const TOKENS: &[TokenList] = &[
    ("LEVELTOKENS", tx("Arenas"), &["CC", "GW", "HI", "HR", "LF", "SH", "SL", "SU", "UG", "UW"], false),
    ("SAFARITOKENS", tx("Safari regions"), &["DS", "GW", "HI", "LC", "SB", "SH", "SI", "SL", "SS", "SU", "UW"], true),
];
/// Tokens only the Downpour expansion has.
const DOWNPOUR: &[&str] = &["HR", "UG", "ElectricSpear", "EnergyCell", "FireBug", "FireEgg", "HellSpear", "SpitLizard"];

/// Campaigns that were finished, in the numbers the Downpour expansion added: the place, the slugcat.
const FINISHED: &[(usize, &str)] = &[(3, "Spearmaster"), (4, "Artificer"), (5, "Gourmand"), (6, "Rivulet"), (7, "Saint"), (8, "Survivor"), (9, "Hunter")];

/// Passages: the save's name, the player's, and for those that only count up, the count that
/// completes them.
const PASSAGES: &[(&str, &str, Option<&str>)] = &[
    ("Survivor", "The Survivor", Some("5")),
    ("Hunter", "The Hunter", None),
    ("Saint", "The Saint", Some("12")),
    ("Monk", "The Monk", Some("12")),
    ("Outlaw", "The Outlaw", Some("7")),
    ("Chieftain", "The Chieftain", Some("1")),
    ("Traveller", "The Wanderer", None),
    ("DragonSlayer", "The Dragon Slayer", None),
    ("Scholar", "The Scholar", None),
    ("Friend", "The Friend", None),
    ("Nomad", "The Nomad", None),
    ("Martyr", "The Martyr", None),
    ("Pilgrim", "The Pilgrim", None),
    ("Mother", "The Mother", None),
];

/// What a passage can be set to. `used` and `progress` are what the save has.
fn passage_choices(used: &str, progress: &str, full: Option<&str>) -> (&'static str, Vec<(&'static str, String)>) {
    // Lists of ones and noughts are complete with every place at one.
    let ones = !progress.is_empty() && progress.ends_with('.') && progress.split_terminator('.').all(|p| p == "0" || p == "1");
    let full = full.map(str::to_string).or_else(|| ones.then(|| progress.replace('0', "1")));
    let text = |used: &str, progress: &str| format!("{used}&lt;egA&gt;{progress}");
    match full {
        Some(full) => {
            let now = if used == "1" {
                tx("Used")
            } else if full == progress {
                tx("Complete")
            } else {
                tx("In progress")
            };
            // What the save has now is always one of the choices, unchanged.
            let keep = |name: &str, other: String| if now == name { text(used, progress) } else { other };
            let mut list = vec![];
            if now == tx("In progress") {
                list.push((tx("In progress"), text(used, progress)));
            }
            list.push((tx("Complete"), keep(tx("Complete"), text("0", &full))));
            list.push((tx("Used"), keep(tx("Used"), text("1", &full))));
            (now, list)
        }
        None => {
            let now = if used == "1" { tx("Used") } else { tx("Not used") };
            (now, vec![(tx("Not used"), text("0", progress)), (tx("Used"), text("1", progress))])
        }
    }
}

const CREATURES: &[(&str, &str)] = &[
    ("Scavengers", "Scavengers"),
    ("Lizards", "Lizards"),
    ("Cicadas", "Squidcadas"),
    ("GarbageWorms", "Garbage worms"),
    ("Deer", "Rain deer"),
    ("JetFish", "Jetfish"),
];

/// Collects the values the screen gets, with how each is written.
#[derive(Default)]
struct Reader {
    editable: HashMap<String, usize>,
    slots: Vec<Slot>,
}

impl Reader {
    fn put(&mut self, obj: &mut Map<String, Value>, ptr: &str, label: &str, v: Value, slot: Slot) {
        self.editable.insert(child(ptr, label), self.slots.len());
        self.slots.push(slot);
        obj.insert(label.to_string(), v);
    }

    fn int(&mut self, obj: &mut Map<String, Value>, ptr: &str, text: &str, label: &str, (start, end): (usize, usize), (min, max): (i128, i128)) {
        if let Ok(n) = text[start..end].parse::<i64>() {
            self.put(obj, ptr, label, Value::from(n), Slot::Int { start, end, min, max });
        }
    }

    /// A flag of the `parts` split by `<sep>`; it goes in front of the part `before`.
    fn flag(&mut self, obj: &mut Map<String, Value>, ptr: &str, all: &str, parts: &[(&str, usize, usize)], label: &str, (key, sep, before): (&str, &str, &str)) {
        let text = format!("{key}&lt;{sep}&gt;");
        let slot = match parts.iter().find(|p| p.0 == key && p.1 == p.2) {
            Some(&(_, at, _)) => Slot::Flag { start: at - key.len(), end: at - key.len() + text.len(), text },
            None => {
                let Some(&(_, at, _)) = parts.iter().find(|p| p.0 == before) else { return };
                // `<svB>` and `<dpB>` are as long as the separator they stand for.
                let at = at - before.len() - text.len() + key.len();
                Slot::Flag { start: at, end: at, text }
            }
        };
        // The last part has no separator after it: such a flag is left alone.
        if matches!(&slot, Slot::Flag { start, end, text: t } if start != end && all.get(*start..*end) != Some(t.as_str())) {
            return;
        }
        let on = matches!(&slot, Slot::Flag { start, end, .. } if start != end);
        self.put(obj, ptr, label, Value::Bool(on), slot);
    }
}

/// Everything of one campaign that hangs on `<dpA>` parts.
fn persistent(r: &mut Reader, obj: &mut Map<String, Value>, ptr: &str, text: &str, (ds, de): (usize, usize)) {
    let dp = fields(&text[ds..de], ds, "dpA", "dpB");
    let find = |key: &str| dp.iter().find(|f| f.0 == key).map(|f| (f.1, f.2));
    for &(key, label, min, max) in PERSIST {
        if let Some(at) = find(key) {
            r.int(obj, ptr, text, label, at, (min, max));
        }
    }
    r.flag(obj, ptr, text, &dp, "Mark of communication", ("HASTHEMARK", "dpA", "KARMA"));
    if let Some((s, e)) = find("GHOSTS") {
        let (mut map, at) = (Map::new(), child(ptr, "Echoes"));
        let mut pos = s;
        for part in text[s..e].split(',') {
            let end = pos + part.len();
            if let Some((id, state)) = part.split_once(':').filter(|p| ["0", "1", "2"].contains(&p.1)) {
                const STATES: [&str; 3] = [tx("Not met"), tx("Visited"), tx("Met")];
                let now = STATES[state.parse::<usize>().unwrap_or(0)];
                let texts = STATES.iter().enumerate().map(|(i, s)| (*s, i.to_string())).collect();
                r.put(&mut map, &at, region(id), Value::from(now), Slot::Pick { start: end - 1, end, texts });
            }
            pos = end + 1;
        }
        if !map.is_empty() {
            obj.insert("Echoes".into(), Value::Object(map));
        }
    }
    if let Some((s, e)) = find("WINSTATE") {
        let (mut map, at) = (Map::new(), child(ptr, "Passages"));
        let sep = "&lt;egA&gt;";
        for (_, ps, pe) in pieces(&text[s..e], s, "&lt;wsA&gt;") {
            let part = &text[ps..pe];
            let mut bits = part.splitn(3, sep);
            let (Some(id), Some(used), Some(progress)) = (bits.next(), bits.next(), bits.next()) else { continue };
            let Some(&(_, name, full)) = PASSAGES.iter().find(|p| p.0 == id) else { continue };
            if !matches!(used, "0" | "1") || progress.contains("&lt;") {
                continue;
            }
            let (now, texts) = passage_choices(used, progress, full);
            r.put(&mut map, &at, name, Value::from(now), Slot::Pick { start: ps + id.len() + sep.len(), end: pe, texts });
        }
        if !map.is_empty() {
            obj.insert("Passages".into(), Value::Object(map));
        }
    }
}

/// The parts of `text` between `sep`, with where each starts and ends.
fn pieces<'a>(text: &'a str, base: usize, sep: &str) -> Vec<(&'a str, usize, usize)> {
    let mut pos = base;
    let mut out = vec![];
    for part in text.split(sep) {
        out.push((part, pos, pos + part.len()));
        pos += part.len() + sep.len();
    }
    out
}

/// How much each kind of creature likes the player, everywhere and by region.
fn reputation(r: &mut Reader, obj: &mut Map<String, Value>, ptr: &str, text: &str, (s, e): (usize, usize)) {
    let (mut all, ptr) = (Map::new(), child(ptr, "Reputation"));
    for (id, cs, ce) in fields(&text[s..e], s, "coA", "coB") {
        let Some(&(_, name)) = CREATURES.iter().find(|c| c.0 == id) else { continue };
        let (mut map, at) = (Map::new(), child(&ptr, name));
        for (part, ps, pe) in pieces(&text[cs..ce], cs, "|") {
            let Some((id, v)) = part.split_once(':') else { continue };
            let Some(v) = v.parse::<f32>().ok().filter(|v| (-1.0..=1.0).contains(v)) else { continue };
            let label = if id == "EVERY" { tx("Everywhere") } else { region(id) };
            r.put(&mut map, &at, label, f32_value(v), Slot::Float { start: ps + id.len() + 1, end: pe });
        }
        if !map.is_empty() {
            all.insert(name.into(), Value::Object(map));
        }
    }
    if !all.is_empty() {
        obj.insert("Reputation".into(), Value::Object(all));
    }
}

/// What is unlocked for good: tokens, and the campaigns finished.
fn unlocks(r: &mut Reader, lists: &mut Vec<Tokens>, text: &str, (s, e): (usize, usize)) -> Map<String, Value> {
    let parts = fields(&text[s..e], s, "mpdA", "mpdB");
    let find = |key: &str| parts.iter().find(|f| f.0 == key).map(|f| (f.1, f.2));
    let msc = find("INTEGERSMSC");
    let mut out = Map::new();
    let sandbox: Vec<&'static str> = SANDBOX.iter().map(|x| x.0).collect();
    let mut add = |r: &mut Reader, key: &'static str, title: &str, names: &[&'static str], shown: &dyn Fn(&'static str) -> &'static str, optional: bool| {
        let at = find(key);
        if at.is_none() && (optional || s == e) {
            return;
        }
        let have: Vec<String> = at.map(|(s, e)| text[s..e].split(',').filter(|n| !n.is_empty()).map(str::to_string).collect()).unwrap_or_default();
        // The first versions of the game kept these as a row of 0 and 1.
        if have.iter().any(|h| h.bytes().all(|b| b.is_ascii_digit())) {
            return;
        }
        let (start, end) = at.unwrap_or((s, s));
        let (mut map, ptr) = (Map::new(), child("/Unlocks", title));
        for &name in names {
            let on = have.iter().any(|h| h == name);
            // Without the expansion's own numbers in the save, its tokens stay out.
            if !on && msc.is_none() && DOWNPOUR.contains(&name) {
                continue;
            }
            r.put(&mut map, &ptr, shown(name), Value::Bool(on), Slot::Token { list: lists.len(), name });
        }
        lists.push(Tokens { start, end, wrap: at.is_none().then_some(key), names: have });
        out.insert(title.into(), Value::Object(map));
    };
    for &(key, title, names, optional) in TOKENS {
        add(r, key, title, names, &|id| REGIONS.iter().find(|r| r.0 == id).map_or(id, |r| r.1), optional);
    }
    add(r, "SANDBOXTOKENS", tx("Sandbox"), &sandbox, &|id| SANDBOX.iter().find(|r| r.0 == id).map_or(id, |r| r.1), false);
    if let Some((s, e)) = msc {
        let (mut map, ptr) = (Map::new(), "/Unlocks/Finished campaigns");
        let places = pieces(&text[s..e], s, ",");
        for &(i, name) in FINISHED {
            let Some(&(v, start, end)) = places.get(i) else { continue };
            // 2 is the other ending; taking the tick away and putting it back leaves that alone.
            if let "0" | "1" | "2" = v {
                let on = if v == "2" { "2" } else { "1" };
                r.put(&mut map, ptr, name, Value::from(if v == "0" { "No" } else { "Yes" }), Slot::Pick { start, end, texts: vec![("No", "0".into()), ("Yes", on.into())] });
            }
        }
        if !map.is_empty() {
            out.insert(tx("Finished campaigns").into(), Value::Object(map));
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Rain World save").into());
    }
    let text = std::str::from_utf8(d).map_err(|_| problem!(Encoding, "not UTF-8 text"))?;
    let (vs, ve) = pairs(text).into_iter().find(|(k, _)| k == "save").map(|p| p.1).ok_or(problem!(Missing, "no progression in this file"))?;
    let value = &text[vs..ve];
    if value.len() < 32 || !value.as_bytes()[..32].iter().all(|b| b.is_ascii_hexdigit()) {
        return Err(problem!(Missing, "no checksum in front of the progression").into());
    }
    let payload = &value[32..];
    let base = vs + 32;
    let mut r = Reader::default();
    let mut lists = vec![];
    let mut campaigns: Vec<Value> = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut current = None;
    let mut unlocked = Map::new();
    for (name, s, e) in fields(payload, base, "progDivA", "progDivB") {
        let body = &text[s..e];
        if name == "MISCPROG" {
            if let Some((_, cs, ce)) = fields(body, s, "mpdA", "mpdB").into_iter().find(|f| f.0 == "CURRENTSLUGCAT") {
                current = Some(text[cs..ce].split("&lt;").next().unwrap_or("").to_string());
            }
            if unlocked.is_empty() {
                unlocked = unlocks(&mut r, &mut lists, text, (s, e));
            }
            continue;
        }
        if name != "SAVE STATE" {
            continue;
        }
        let parts = fields(body, s, "svA", "svB");
        let find = |key: &str| parts.iter().find(|f| f.0 == key).map(|f| (f.1, f.2));
        let Some((ns, ne)) = find("SAV STATE NUMBER") else { continue };
        let id = &text[ns..ne];
        if !seen.insert(id.to_string()) {
            continue;
        }
        let ptr = child("/Campaigns", &campaigns.len().to_string());
        let mut obj = Map::new();
        obj.insert("Slugcat".into(), Value::from(slugcat(id)));
        for &(key, label, min, max) in CAMPAIGN {
            if let Some(at) = find(key) {
                r.int(&mut obj, &ptr, text, label, at, (min, max));
            }
        }
        if let Some((fs, fe)) = find("DENPOS") {
            obj.insert("Shelter".into(), Value::from(&text[fs..fe]));
        }
        r.flag(&mut obj, &ptr, text, &parts, "Neuron glow", ("HASTHEGLOW", "svA", "CYCLENUM"));
        if id == "Artificer" {
            r.flag(&mut obj, &ptr, text, &parts, "Citizen ID drone", ("HASROBO", "svA", "FOOD"));
        }
        if let Some(at) = find("DEATHPERSISTENTSAVEDATA") {
            persistent(&mut r, &mut obj, &ptr, text, at);
        }
        if let Some(at) = find("COMMUNITIES") {
            reputation(&mut r, &mut obj, &ptr, text, at);
        }
        campaigns.push(Value::Object(obj));
    }
    if campaigns.is_empty() {
        return Err(problem!(Missing, "no campaign in this save").into());
    }
    let mut root = Map::new();
    if let Some(c) = current {
        root.insert("Current slugcat".into(), Value::from(slugcat(&c)));
    }
    root.insert("Campaigns".into(), Value::Array(campaigns));
    if !unlocked.is_empty() {
        root.insert("Unlocks".into(), Value::Object(unlocked));
    }
    let backend = RwBackend { raw: d.to_vec(), value: (vs, ve), slots: r.slots, lists };
    // A checksum that doesn't match is not refused: saving writes a correct one.
    Ok(TreeDoc::new(Value::Object(root), r.editable, KIND, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn esc(s: &str) -> String {
        s.replace('<', "&lt;").replace('>', "&gt;")
    }

    fn file(payload: &str, pad: usize) -> Vec<u8> {
        let sum = {
            let mut h = Md5::new();
            h.update(payload.as_bytes());
            h.update(SALT.as_bytes());
            h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>()
        };
        let mut v = BOM.to_vec();
        v.extend_from_slice(format!(r#"<ArrayOfKeyValueOfanyTypeanyType xmlns:i="x" z:Id="1" z:Type="System.Collections.Hashtable" z:Assembly="0"><Keys z:Id="5" z:Size="2" xmlns=""><anyType i:type="x:string" z:Id="6">save__Backup</anyType><anyType i:type="x:string" z:Id="7">save</anyType></Keys><Values z:Id="8" z:Size="2" xmlns=""><anyType i:type="x:string" z:Id="9">{sum}{p}</anyType><anyType i:type="x:string" z:Id="10">{sum}{p}</anyType></Values></ArrayOfKeyValueOfanyTypeanyType>"#, p = esc(payload)).as_bytes());
        v.resize(v.len() + pad, 0);
        v
    }

    fn sum_ok(d: &[u8]) -> bool {
        let t = std::str::from_utf8(d).unwrap();
        let (s, e) = strings_in(t, "Values")[1];
        t[s..s + 32] == checksum(&t[s + 32..e])
    }

    const PAYLOAD: &str = "MISCPROG<progDivB>CURRENTSLUGCAT<mpdB>White<mpdA>OTHER<mpdB>1<progDivA>SAVE STATE<progDivB>SAV STATE NUMBER<svB>White<svA>SEED<svB>3037<svA>DENPOS<svB>SB_S01<svA>CYCLENUM<svB>145<svA>FOOD<svB>3<svA>HASTHEGLOW<svA>DEATHPERSISTENTSAVEDATA<svB>ASCENDED<dpA>REINFORCEDKARMA<dpB>0<dpA>KARMA<dpB>4<dpA>KARMACAP<dpB>6<dpA>HASTHEMARK<svA>TOTFOOD<svB>9<svA><progDivA>";

    #[test]
    fn reads_and_writes_the_campaign() {
        let d = file(PAYLOAD, 64);
        let mut doc = parse(&d).unwrap();
        assert!(sum_ok(&d));
        assert_eq!(doc.view.pointer("/Current slugcat"), Some(&Value::from("Survivor")));
        assert_eq!(doc.view.pointer("/Campaigns/0/Cycle"), Some(&Value::from(145)));
        assert_eq!(doc.view.pointer("/Campaigns/0/Karma (0 to 9)"), Some(&Value::from(4)));
        assert_eq!(doc.view.pointer("/Campaigns/0/Shelter"), Some(&Value::from("SB_S01")));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Campaigns/0/Karma (0 to 9)", Value::from(10)).is_err());
        doc.set("/Campaigns/0/Karma (0 to 9)", Value::from(9)).unwrap();
        doc.set("/Campaigns/0/Karma cap (0 to 9)", Value::from(9)).unwrap();
        doc.set("/Campaigns/0/Cycle", Value::from(1000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len(), "the padding keeps the size");
        let want = file(&PAYLOAD.replace("KARMA<dpB>4", "KARMA<dpB>9").replace("KARMACAP<dpB>6", "KARMACAP<dpB>9").replace("CYCLENUM<svB>145", "CYCLENUM<svB>1000"), 63);
        // Only the main copy changes; the backup keeps the old text.
        let back = parse(&out).unwrap();
        assert!(sum_ok(&out), "the checksum was made again");
        assert_eq!(back.view.pointer("/Campaigns/0/Cycle"), Some(&Value::from(1000)));
        assert_eq!(back.view.pointer("/Campaigns/0/Karma cap (0 to 9)"), Some(&Value::from(9)));
        let text = String::from_utf8_lossy(&out);
        let want_text = String::from_utf8_lossy(&want);
        let main = |t: &str| t.rsplit_once("z:Id=\"10\">").map(|x| x.1.split("</anyType>").next().unwrap().to_string()).unwrap();
        assert_eq!(main(&text), main(&want_text));
    }

    /// Flags are parts that are there or not, tokens are names in a list, and the rest is kept in place.
    #[test]
    fn progress_and_unlocks_are_edited() {
        let unlocks = "<mpdA>LEVELTOKENS<mpdB>SU,HI<mpdA>SANDBOXTOKENS<mpdB><progDivA>SAVE STATE";
        let more = "KARMACAP<dpB>6<dpA>HASTHEMARK<dpA>GHOSTS<dpB>CC:0,SI:2<dpA>WINSTATE<dpB>Survivor<egA>0<egA>3<wsA>Hunter<egA>1<egA>12";
        let liked = "TOTFOOD<svB>9<svA>COMMUNITIES<svB>Scavengers<coB>EVERY:0|SU:-0.5<svA>";
        let text = PAYLOAD.replace("<progDivA>SAVE STATE", unlocks).replace("KARMACAP<dpB>6<dpA>HASTHEMARK", more).replace("TOTFOOD<svB>9<svA>", liked);
        let d = file(&text, 64);
        let mut doc = parse(&d).unwrap();
        let campaign = &doc.view["Campaigns"][0];
        assert_eq!((&campaign["Neuron glow"], &campaign["Mark of communication"]), (&true.into(), &true.into()));
        assert_eq!((&campaign["Echoes"]["Chimney Canopy"], &campaign["Echoes"]["Sky Islands"]), (&"Not met".into(), &"Met".into()));
        assert_eq!((&campaign["Passages"]["The Survivor"], &campaign["Passages"]["The Hunter"]), (&"In progress".into(), &"Used".into()));
        assert_eq!(campaign["Reputation"]["Scavengers"]["Outskirts"], -0.5);
        assert_eq!((&doc.view["Unlocks"]["Arenas"]["Outskirts"], &doc.view["Unlocks"]["Arenas"]["Shoreline"]), (&true.into(), &false.into()));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Campaigns/0/Reputation/Scavengers/Outskirts", 2.into()).is_err());
        for (at, v) in [
            ("/Campaigns/0/Neuron glow", Value::from(false)),
            ("/Campaigns/0/Echoes/Sky Islands", "Not met".into()),
            ("/Campaigns/0/Passages/The Survivor", "Complete".into()),
            ("/Campaigns/0/Reputation/Scavengers/Outskirts", 1.0.into()),
            ("/Unlocks/Arenas/Outskirts", false.into()),
            ("/Unlocks/Arenas/Shoreline", true.into()),
        ] {
            doc.set(at, v).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert!(sum_ok(&out));
        assert_eq!(out.len(), d.len(), "the padding keeps the size");
        let text = std::str::from_utf8(&out).unwrap();
        let main = text.rsplit_once("z:Id=\"10\">").unwrap().1.replace("&lt;", "<").replace("&gt;", ">");
        assert!(!main.contains("HASTHEGLOW"));
        for part in ["GHOSTS<dpB>CC:0,SI:0<dpA>", "Survivor<egA>0<egA>5<wsA>Hunter<egA>1<egA>12<svA>", "SU:1<svA>", "LEVELTOKENS<mpdB>HI,SL<mpdA>"] {
            assert!(main.contains(part), "{part}");
        }
        assert_eq!(parse(&out).unwrap().view, doc.view);
        crate::edit_fuzz::edits_hold("file", &d, 30);
    }

    #[test]
    fn the_pair_layout_is_read_too() {
        let p = esc(PAYLOAD);
        let sum = file(PAYLOAD, 0);
        let sum = std::str::from_utf8(&sum).unwrap();
        let sum = &sum[sum.find("z:Id=\"10\">").unwrap() + 10..][..32];
        let mut d = BOM.to_vec();
        d.extend_from_slice(format!(r#"<ArrayOfKeyValueOfanyTypeanyType xmlns:i="x"><KeyValueOfanyTypeanyType><Key i:type="d3p1:string">save</Key><Value i:type="d3p1:string">{sum}{p}</Value></KeyValueOfanyTypeanyType></ArrayOfKeyValueOfanyTypeanyType>   "#).as_bytes());
        let mut doc = parse(&d[3..]).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), &d[3..]);
        doc.set("/Campaigns/0/Food", Value::from(7)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() - 3);
        assert!(out.ends_with(b"ArrayOfKeyValueOfanyTypeanyType>   "));
        assert_eq!(parse(&out).unwrap().view.pointer("/Campaigns/0/Food"), Some(&Value::from(7)));
    }

    #[test]
    fn other_hashtables_are_left_alone() {
        let d = file("MISCPROG<progDivB>CURRENTSLUGCAT<mpdB>White<progDivA>", 0);
        assert!(looks(&d));
        assert!(parse(&d).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("file", &file(PAYLOAD, 64), 30);
        crate::edit_fuzz::edits_hold("file", &file(PAYLOAD, 0), 30);
    }
}
