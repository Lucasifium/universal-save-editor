//! Saves of older games on the Diesel engine: PAYDAY: The Heist (`save<number>.sav`), Terminator
//! Salvation and the 2009 Bionic Commando. The data is a tree of marked values where every
//! number is a 32-bit float, so all edits are made in place. The first two wrap the tree in three
//! blocks that each end in an MD5, with another over the whole file at its end.

use md5::{Digest, Md5};

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const PAYDAY: &str = "PAYDAY: The Heist save";
pub const TERMINATOR: &str = "Terminator Salvation save";
pub const BIONIC: &str = "Bionic Commando save";

const DICT: [u8; 4] = [0xde, 0xe1, 0xb9, 0xaa];
const TEXT: [u8; 4] = [0xe0, 0xff, 0x5c, 0xb4];
const NUMBER: [u8; 4] = [0x8a, 0x24, 0xbc, 0xb1];
const TRUTH: [u8; 4] = [0x4f, 0xc6, 0xe2, 0x84];
/// What follows the tree in a file without blocks.
const END: [u8; 8] = [0, 0, 0, 0, 0x26, 0x6b, 0x84, 0xf2];
const HEAD: usize = 1301;
const DEEPEST: usize = 32;
const MOST_COUNT: i64 = 99_999;

enum Node<'a> {
    Dict(Vec<(String, Node<'a>)>),
    Text(&'a [u8]),
    /// Where the float is.
    Number(usize),
    Truth,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn four(&mut self) -> Option<[u8; 4]> {
        let v = self.d.get(self.at..self.at + 4)?.try_into().ok()?;
        self.at += 4;
        Some(v)
    }

    fn node(&mut self, depth: usize) -> Option<Node<'a>> {
        match self.four()? {
            DICT if depth < DEEPEST => {
                let n = u32::from_le_bytes(self.four()?) as usize;
                let mut rows = Vec::new();
                for _ in 0..n {
                    let key = match self.node(depth + 1)? {
                        Node::Text(t) => String::from_utf8_lossy(t).into_owned(),
                        Node::Number(at) => float(self.d, at).to_string(),
                        _ => return None,
                    };
                    rows.push((key, self.node(depth + 1)?));
                }
                Some(Node::Dict(rows))
            }
            TEXT => {
                let rest = self.d.get(self.at..)?;
                let end = rest.iter().position(|c| *c == 0)?;
                self.at += end + 1;
                Some(Node::Text(&rest[..end]))
            }
            NUMBER => {
                let at = self.at;
                self.four().map(|_| Node::Number(at))
            }
            TRUTH => {
                self.at += 1;
                (*self.d.get(self.at - 1)? <= 1).then_some(Node::Truth)
            }
            _ => None,
        }
    }
}

impl<'a> Node<'a> {
    fn get(&self, path: &[&str]) -> Option<&Node<'a>> {
        path.iter().try_fold(self, |n, key| n.rows().iter().find(|(k, _)| k == key).map(|(_, v)| v))
    }

    fn rows(&self) -> &[(String, Node<'a>)] {
        match self {
            Node::Dict(rows) => rows,
            _ => &[],
        }
    }

    fn number(&self) -> Option<usize> {
        match self {
            Node::Number(at) => Some(*at),
            _ => None,
        }
    }

    fn text(&self) -> Option<String> {
        match self {
            Node::Text(t) if !t.is_empty() => Some(String::from_utf8_lossy(t).into_owned()),
            _ => None,
        }
    }
}

fn float(d: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn long(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn md5(d: &[u8]) -> [u8; 16] {
    Md5::digest(d).into()
}

/// The data of the three blocks and where the last one ends. A block is a size, the version, the
/// data and the MD5 of the data.
fn blocks(d: &[u8]) -> Option<([std::ops::Range<usize>; 3], usize)> {
    let version = long(d, 0).filter(|v| [3, 5].contains(v))?;
    let mut at = 4;
    let mut out: [std::ops::Range<usize>; 3] = Default::default();
    for b in &mut out {
        let size = long(d, at)?;
        let end = at.checked_add(4)?.checked_add(size)?;
        if size < 20 || end > d.len() || long(d, at + 4)? != version {
            return None;
        }
        *b = at + 8..end - 16;
        at = end;
    }
    Some((out, at))
}

fn sums_right(d: &[u8]) -> bool {
    let Some((all, end)) = blocks(d) else { return false };
    all.iter().all(|b| md5(&d[b.clone()]) == d[b.end..b.end + 16]) && (d.len() != end + 32 || md5(&d[..end + 16]) == d[end + 16..])
}

/// Is the end of the file the MD5 of everything before it?
fn whole_sum(d: &[u8]) -> bool {
    d.len().checked_sub(16).is_some_and(|n| md5(&d[..n]) == d[n..])
}

/// `before` is the file as it was opened: Terminator Salvation fills its file up to 512 KiB before
/// the sum of the whole.
fn seal(d: &mut Vec<u8>, before: &[u8]) {
    let Some((all, end)) = blocks(d) else { return };
    for b in all {
        let sum = md5(&d[b.clone()]);
        d[b.end..b.end + 16].copy_from_slice(&sum);
    }
    if d.len() == end + 32 || d.len() > end + 32 && whole_sum(before) {
        let n = d.len() - 16;
        let sum = md5(&d[..n]);
        d[n..].copy_from_slice(&sum);
    }
}

pub fn looks(d: &[u8]) -> bool {
    if d.starts_with(&DICT) {
        return d.ends_with(&END);
    }
    d.len() > HEAD && long(d, 0).is_some_and(|v| [3, 5].contains(&v)) && blocks(d).is_some_and(|(b, _)| d[b[1].clone()].starts_with(&DICT))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| "This save has a layout that is not known yet.".into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    if d.starts_with(&DICT) {
        let mut r = Reader { d, at: 0 };
        let root = r.node(0)?;
        return (d[r.at..] == END).then(|| bionic(d, &root))?;
    }
    if !sums_right(d) {
        return None;
    }
    let at = blocks(d)?.0[1].start;
    let mut r = Reader { d, at };
    let root = r.node(0)?;
    if root.get(&["levels"]).is_some() {
        terminator(d, &root)
    } else {
        payday(d, &root)
    }
}

/// Only a whole number in the range can be edited.
fn count(b: &mut Builder, path: &[&str], n: Option<&Node>, most: i64) {
    let Some(at) = n.and_then(Node::number) else { return };
    let v = float(b.d, at);
    if v.fract() == 0.0 && (0.0..=most as f32).contains(&v) {
        b.ranged(path, at, Kind::F32, 0, most);
    } else {
        b.info(path, v);
    }
}

fn payday(d: &[u8], root: &Node) -> Option<TreeDoc> {
    // The other files of the folder (settings) hold no experience.
    let earned = root.get(&["ExperienceManager", "total"])?;
    let mut b = Builder::new(d);
    // Four trees of 48, 48, 49 and 48 levels make the game's highest reputation of 193.
    for (key, name, most) in [("1", tx("Assault"), 48), ("2", tx("Sharpshooter"), 48), ("3", tx("Support"), 49), ("4", tx("Technician"), 48)] {
        count(&mut b, &["Levels", name], root.get(&["UpgradesManager", "progress", key]), most);
    }
    count(&mut b, &["Crew", tx("Total earned")], Some(earned), 16_000_000);
    let next = root.get(&["ExperienceManager", "next_level_data"]);
    let of = |key| next.and_then(|n| n.get(&[key]));
    if let Some(at) = of("points").and_then(Node::number) {
        let need = float(d, at);
        if need >= 1.0 && need.fract() == 0.0 && need < 1e7 {
            count(&mut b, &["Crew", tx("Earned towards the next level")], of("current_points"), need as i64);
            b.info(&["Crew", tx("Needed for the next level")], need);
        }
    }
    let stats = root.get(&["StatisticsManager"]);
    for (key, name) in [("bleed_out", tx("Times downed")), ("death", tx("Times in custody"))] {
        count(&mut b, &["Crew", name], stats.and_then(|s| s.get(&["downed", key])), MOST_COUNT);
    }
    for (key, row) in stats.and_then(|s| s.get(&["killed_by_weapon"])).map_or(&[][..], Node::rows) {
        for (part, name) in [("count", tx("Kills")), ("headshots", tx("Headshots"))] {
            count(&mut b, &["Weapons", weapon(key), name], row.get(&[part]), MOST_COUNT);
        }
    }
    for (key, row) in stats.and_then(|s| s.get(&["sessions", "levels"])).map_or(&[][..], Node::rows) {
        let Some(heist) = heist(key) else { continue };
        for (part, name) in [("started", tx("Started")), ("completed", tx("Completed"))] {
            count(&mut b, &["Heists", heist, name], row.get(&[part]), MOST_COUNT);
        }
    }
    Some(b.finish(PAYDAY, Checksum::Against(seal)))
}

fn weapon(key: &str) -> &str {
    match key {
        "glock" => "STRYK",
        "raging_bull" => "Bronco .44",
        "hk21" => "Brenner 21",
        "m14" => "M308",
        "mossberg" => "Locomotive 12G",
        "r870_shotgun" => "Reinbeck",
        "c45" => "Crosskill .45",
        "m79" => "GL40",
        "sentry_gun" => tx("Sentry gun"),
        "beretta92" => "B9-S",
        "m4" => "AMCAR-4",
        "ak47" => "AK",
        "mp5" => "Compact-5",
        "mac11" => "Mark 11",
        "trip_mine" => tx("Trip mine"),
        _ => key,
    }
}

/// The heists of the game. A save also counts levels that never came out.
fn heist(key: &str) -> Option<&'static str> {
    Some(match key {
        "bank" => "First World Bank",
        "heat_street" => "Heat Street",
        "apartment" => "Panic Room",
        "bridge" => "Green Bridge",
        "diamond_heist" => "Diamond Heist",
        "slaughter_house" => "Slaughterhouse",
        "suburbia" => "Counterfeit",
        "secret_stash" => "Undercover",
        "hospital" => "No Mercy",
        _ => return None,
    })
}

const TERMINATOR_AMMO: i64 = 999;

fn terminator(d: &[u8], root: &Node) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    let difficulty = root.get(&["difficulty_level"]).and_then(Node::number).map(|at| float(d, at));
    b.info(&["Progress", tx("Difficulty")], difficulty.and_then(|n| [tx("Easy"), tx("Medium"), tx("Hard")].into_iter().nth((n as usize).checked_sub(1)?)).unwrap_or("?"));
    let mut reached = 0;
    for (level, row) in root.get(&["levels"])?.rows() {
        for (point, at) in row.get(&["checkpoints"]).map_or(&[][..], Node::rows) {
            let carried: Vec<_> = at.get(&["inventory", "items"]).map_or(&[][..], Node::rows).iter().filter_map(|(_, i)| Some((i.get(&["name"])?.text()?, i.get(&["ammo"])?))).collect();
            reached += usize::from(!carried.is_empty());
            for (name, ammo) in carried {
                count(&mut b, &["Checkpoints", &format!("{level}-{point}"), terminator_weapon(&name)], Some(ammo), TERMINATOR_AMMO);
            }
        }
    }
    b.info(&["Progress", tx("Checkpoints with weapons")], reached);
    (reached > 0).then(|| b.finish(TERMINATOR, Checksum::Against(seal)))
}

fn terminator_weapon(key: &str) -> &str {
    match key {
        "m4_carbine" => "M4 Carbine",
        "m249_machinegun" => "M249",
        "r870_shotgun" => tx("Shotgun"),
        "m67_grenade" => tx("Grenades"),
        "pipebomb" => tx("Pipe bombs"),
        "rpg7_grenadelauncher_onfoot" => "RPG-7",
        _ => key,
    }
}

fn bionic(d: &[u8], root: &Node) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    if let Some(zone) = root.get(&["zone"])?.text() {
        b.info(&["Spencer", tx("Zone")], zone);
    }
    let counters = root.get(&["ChallengeManager", "counter_initializers"])?.rows();
    for (key, n) in counters {
        count(&mut b, &["Challenges", &plain(key)], Some(n), MOST_COUNT);
    }
    for (key, n) in root.get(&["PlayerManager", "features"])?.rows() {
        if let Some(at) = n.number() {
            b.info(&["Upgrades", &plain(key.trim_end_matches("_level"))], float(d, at));
        }
    }
    (!counters.is_empty()).then(|| b.finish(BIONIC, Checksum::None))
}

/// `throw_enemy_kill` reads as "Throw enemy kill".
fn plain(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut c = words.chars();
    c.next().map_or(String::new(), |first| first.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    enum V {
        N(f32),
        T(&'static str),
        D(Vec<(&'static str, V)>),
    }
    use V::{D, N, T};

    fn text(out: &mut Vec<u8>, s: &str) {
        out.extend(TEXT);
        out.extend(s.bytes().chain([0]));
    }

    fn put(out: &mut Vec<u8>, v: &V) {
        match v {
            N(n) => {
                out.extend(NUMBER);
                out.extend(n.to_le_bytes());
            }
            T(s) => text(out, s),
            D(rows) => {
                out.extend(DICT);
                out.extend((rows.len() as u32).to_le_bytes());
                for (k, v) in rows {
                    match k.parse::<f32>() {
                        Ok(n) => put(out, &N(n)),
                        Err(_) => text(out, k),
                    }
                    put(out, v);
                }
            }
        }
    }

    fn wrapped(v: &V, version: u32, tail: usize) -> Vec<u8> {
        let mut tree = Vec::new();
        put(&mut tree, v);
        let mut d = version.to_le_bytes().to_vec();
        for b in [&vec![0; HEAD], &tree, &Vec::new()] {
            d.extend((b.len() as u32 + 20).to_le_bytes());
            d.extend(version.to_le_bytes());
            d.extend(b);
            d.extend([0; 16]);
        }
        d.resize(d.len() + tail, 0);
        let filled = d.clone();
        seal(&mut d, &filled);
        d
    }

    #[test]
    fn payday_levels_and_earnings_change_and_the_sums_follow() {
        let v = D(vec![
            ("ExperienceManager", D(vec![("next_level_data", D(vec![("current_points", N(10.0)), ("points", N(16000.0))])), ("total", N(5000.0))])),
            ("UpgradesManager", D(vec![("progress", D(vec![("1", N(3.0)), ("2", N(0.0)), ("3", N(0.0)), ("4", N(0.0))]))])),
            ("StatisticsManager", D(vec![("killed_by_weapon", D(vec![("m4", D(vec![("count", N(7.0)), ("headshots", N(2.0))]))]))])),
        ]);
        let d = wrapped(&v, 5, 32);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, PAYDAY);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Levels/Support", 49.into()).unwrap();
        assert!(doc.set("/Levels/Assault", 49.into()).is_err());
        doc.set("/Crew/Total earned", 1_000_000.into()).unwrap();
        doc.set("/Weapons/AMCAR-4/Kills", 8.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(sums_right(&out) && out[out.len() - 16..] != d[d.len() - 16..]);
        let again = parse(&out).unwrap();
        assert_eq!((again.view["Levels"]["Support"].as_f64(), again.view["Weapons"]["AMCAR-4"]["Kills"].as_f64()), (Some(49.0), Some(8.0)));
        let mut broken = out;
        broken[HEAD + 60] ^= 1;
        assert!(parse(&broken).is_err());
    }

    #[test]
    fn terminator_ammo_of_a_checkpoint_changes() {
        let item = D(vec![("name", T("m4_carbine")), ("ammo", N(120.0))]);
        let empty = D(vec![("name", T(""))]);
        let point = D(vec![("inventory", D(vec![("items", D(vec![("1", item), ("2", empty)]))]))]);
        let v = D(vec![("difficulty_level", N(1.0)), ("levels", D(vec![("9", D(vec![("checkpoints", D(vec![("2", point)]))]))]))]);
        // The rest of the fixed-size file stays empty.
        let d = wrapped(&v, 3, 4096);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, TERMINATOR);
        doc.set("/Checkpoints/9-2/M4 Carbine", 999.into()).unwrap();
        assert!(doc.set("/Checkpoints/9-2/M4 Carbine", 1000.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(sums_right(&out));
        assert_eq!(out.len(), d.len());
        assert_eq!(out[out.len() - 4096..], d[d.len() - 4096..]);
    }

    #[test]
    fn terminator_keeps_the_sum_of_the_whole_file() {
        let point = D(vec![("inventory", D(vec![("items", D(vec![("1", D(vec![("name", T("m4_carbine")), ("ammo", N(120.0))]))]))]))]);
        let v = D(vec![("difficulty_level", N(1.0)), ("levels", D(vec![("9", D(vec![("checkpoints", D(vec![("2", point)]))]))]))]);
        let mut d = wrapped(&v, 3, 4096);
        let sum = md5(&d);
        d.extend(sum);
        let mut doc = parse(&d).unwrap();
        doc.set("/Checkpoints/9-2/M4 Carbine", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(whole_sum(&out) && sums_right(&out));
    }

    #[test]
    fn bionic_challenge_counts_change_in_place() {
        let v = D(vec![
            ("zone", T("vault")),
            ("ChallengeManager", D(vec![("counter_initializers", D(vec![("zip_kick", N(4.0))]))])),
            ("PlayerManager", D(vec![("features", D(vec![("swing_level", N(1.0))]))])),
        ]);
        let mut d = Vec::new();
        put(&mut d, &v);
        d.extend(END);
        let mut doc = parse(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.view["Upgrades"]["Swing"].as_f64()), (BIONIC, Some(1.0)));
        doc.set("/Challenges/Zip kick", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Challenges"]["Zip kick"].as_f64(), Some(50.0));
        d.truncate(d.len() - 9);
        assert!(!looks(&d));
    }
}
