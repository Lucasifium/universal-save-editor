//! Two Point Hospital and Two Point Campus. Every file has a head of MessagePack (what the load
//! menu shows) and one LZ4 block:
//!
//! - `tp`, the game's letter (`h`, `c`), the file's (`l` level, `m` career, `p` profile), a u32
//!   version, the head's size as a u64, the packed and the unpacked size as u32
//! - the head, the block, and in some files zeros left over from a longer save
//!
//! Campus keeps MessagePack in the block and Hospital JSON. A Hospital level nests deeper than a
//! JSON reader follows, so its values are found in the text and changed in place.

use super::spans::{finish, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use rmpv::Value as M;
use serde_json::{json, Value};
use std::ops::Range;

const HEAD: usize = 24;
pub const HOSPITAL: &str = "Two Point Hospital level";
pub const CAMPUS: &str = "Two Point Campus save";
/// Where Hospital's heads keep the value a file is about: a level's balance, a career's Kudosh.
const LEVEL_BALANCE: usize = 5;
const CAREER_KUDOSH: usize = 4;
/// The game counts money in whole numbers of 32 bits. This leaves room to earn more.
const MOST_MONEY: i64 = i32::MAX as i64;
const MOST_SALARY: i64 = i32::MAX as i64;
/// Staff start at 0 and are promoted four times.
const TOP_RANK: f64 = 4.0;

struct Parts {
    head: Range<usize>,
    /// Where the packed block ends.
    end: usize,
}

fn parts(d: &[u8]) -> Option<Parts> {
    if !matches!(d, [b't', b'p', b'c' | b'h', b'l' | b'm' | b'p', ..]) {
        return None;
    }
    let head = usize::try_from(u64::from_le_bytes(d.get(8..16)?.try_into().ok()?)).ok()?;
    let head = HEAD..HEAD.checked_add(head)?;
    let end = head.end.checked_add(u32_at(d, 16)? as usize)?;
    d.get(end..)?.iter().all(|b| *b == 0).then_some(Parts { head, end })
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let p = parts(d)?;
    let size = u32_at(d, 20)? as usize;
    super::lz4_block(&d[p.head.end..p.end], size).filter(|x| x.len() == size)
}

/// Writes the save back around `body`. `old` is the whole file as it was read.
pub fn pack(old: &[u8], body: &[u8]) -> Result<Vec<u8>, String> {
    let p = parts(old).ok_or(problem!(Damaged, "the head of the save can't be read"))?;
    if open(old).as_deref() == Some(body) {
        return Ok(old.to_vec());
    }
    let head = new_head(&old[p.head.clone()], old[2], old[3], body)?;
    let packed = lz4_flex::block::compress(body);
    let size = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| problem!(WontFit));
    let mut out = old[..8].to_vec();
    out.extend((head.len() as u64).to_le_bytes());
    out.extend(size(packed.len())?);
    out.extend(size(body.len())?);
    out.extend(head);
    out.extend(packed);
    // Files that had filling keep their size when the new save still fits.
    if p.end < old.len() && out.len() < old.len() {
        out.resize(old.len(), 0);
    }
    Ok(out)
}

/// The head with the balance or the Kudosh the body has now.
fn new_head(head: &[u8], game: u8, file: u8, body: &[u8]) -> Result<Vec<u8>, String> {
    let campus = game == b'c';
    let (name, place) = match file {
        b'l' if campus => ("Balance", 0),
        b'm' if campus => ("TotalKudosh", 0),
        b'l' => ("_balance", LEVEL_BALANCE),
        b'm' => ("_totalSilver", CAREER_KUDOSH),
        _ => return Ok(head.to_vec()),
    };
    let now = if campus {
        let v = super::msgpack::read(&mut &*body).map_err(|e| e.to_string())?;
        entry(&v, name).and_then(M::as_i64)
    } else if file == b'l' {
        level_balance(body)
    } else {
        number_after(body, name)
    };
    let now = now.ok_or(problem!(Damaged, "the save's money can't be read"))?;
    let mut v = super::msgpack::read(&mut &*head).map_err(|e| e.to_string())?;
    let slot = match &mut v {
        M::Array(a) if !campus => a.get_mut(place),
        v => head_entry(v, name),
    };
    match slot.filter(|s| s.is_i64() || s.is_u64()) {
        Some(s) if s.as_i64() == Some(now) => return Ok(head.to_vec()),
        Some(_) if !(-MOST_MONEY..=MOST_MONEY).contains(&now) => return Err(format!("the money must be at most {MOST_MONEY}")),
        Some(s) => *s = now.into(),
        None => return Err(problem!(Missing, "the head of the save has no money to change").into()),
    }
    let mut out = vec![];
    rmpv::encode::write_value(&mut out, &v).map_err(|e| e.to_string())?;
    Ok(out)
}

fn entry<'a>(v: &'a M, name: &str) -> Option<&'a M> {
    v.as_map()?.iter().find(|(k, _)| k.as_str() == Some(name)).map(|(_, v)| v)
}

/// A value of Campus's head, which is a map or a map behind two numbers.
fn head_entry<'a>(v: &'a mut M, name: &str) -> Option<&'a mut M> {
    let map = match v {
        M::Map(m) => m,
        M::Array(a) => match a.last_mut()? {
            M::Map(m) => m,
            _ => return None,
        },
        _ => return None,
    };
    map.iter_mut().find(|(k, _)| k.as_str() == Some(name)).map(|(_, v)| v)
}

/// The number behind the only `"name":` of the text.
fn number_after(text: &[u8], name: &str) -> Option<i64> {
    let key = format!("\"{name}\":");
    let mut found = memchr::memmem::find_iter(text, &key);
    let at = found.next()? + key.len();
    if found.next().is_some() {
        return None;
    }
    let end = text[at..].iter().position(|b| !matches!(b, b'0'..=b'9' | b'-'))? + at;
    std::str::from_utf8(&text[at..end]).ok()?.parse().ok()
}

/// The money of a hospital's level, found the way the screen finds it.
fn level_balance(d: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(d).ok()?;
    let mut all = vec![];
    each_object(text, |o| all.extend(o.balance()))?;
    let [at] = &all[..] else { return None };
    text[at.clone()].parse().ok()
}

/// An object or a list that is still open, with the values found right inside it. An inner
/// object's `value` is kept under its own name and `value`, as in `XP._value`.
struct Open<'a> {
    object: bool,
    /// Its name in the object around it.
    name: &'a str,
    /// The name read last, whose value comes next.
    next: Option<&'a str>,
    kept: Vec<(&'a str, &'a str, Range<usize>)>,
}

impl Open<'_> {
    fn get(&self, name: &str) -> Option<Range<usize>> {
        self.inner("", name)
    }

    fn is_staff(&self) -> bool {
        self.get("Rank").is_some() && self.get("_salary").is_some()
    }

    fn is_loan(&self) -> bool {
        self.get("_outstandingBalance").is_some() && self.get("_loanAmount").is_some()
    }

    /// The hospital's own money, not a value of the same name in a staff member or a loan.
    fn balance(&self) -> Option<Range<usize>> {
        self.get("_balance").filter(|_| !self.is_staff() && !self.is_loan())
    }

    fn inner(&self, object: &str, name: &str) -> Option<Range<usize>> {
        self.kept.iter().find(|(o, n, _)| *o == object && *n == name).map(|(.., r)| r.clone())
    }
}

/// The names a level's screen needs. Everything else is passed over.
const KEPT: [&str; 11] = [
    "$ref",
    "Active",
    "Rank",
    "_balance",
    "_loanAmount",
    "_max",
    "_outstandingBalance",
    "_remainingMonths",
    "_salary",
    "_userSpecifiedName",
    "_value",
];
/// The objects whose values are kept for the object around them.
const INNER: [&str; 5] = ["Definition", "Energy", "Happiness", "XP", "_name"];

/// Every object of the text that holds one of the kept names, inner objects first.
fn each_object<'a>(text: &'a str, mut found: impl FnMut(&Open<'a>)) -> Option<()> {
    let d = text.as_bytes();
    let mut open: Vec<Open> = vec![];
    let mut at = 0;
    while let Some(b) = d.get(at) {
        let start = at;
        match b {
            b if b.is_ascii_whitespace() || matches!(b, b',' | b':') => at += 1,
            b'{' | b'[' => {
                let name = open.last_mut().and_then(|o| o.next.take()).unwrap_or("");
                open.push(Open { object: *b == b'{', name, next: None, kept: vec![] });
                at += 1;
            }
            b'}' | b']' => {
                at += 1;
                let done = open.pop().filter(|o| o.object == (*b == b'}') && o.next.is_none())?;
                if !done.kept.is_empty() {
                    found(&done);
                }
                match open.last_mut() {
                    None => return d[at..].trim_ascii().is_empty().then_some(()),
                    Some(o) if INNER.contains(&done.name) => {
                        o.kept.extend(done.kept.into_iter().filter(|(o, ..)| o.is_empty()).map(|(_, n, r)| (done.name, n, r)));
                    }
                    Some(_) => {}
                }
            }
            _ => {
                let value = if *b == b'"' {
                    at += 1;
                    while *d.get(at)? != b'"' {
                        at += if d[at] == b'\\' { 2 } else { 1 };
                    }
                    at += 1;
                    start + 1..at - 1
                } else {
                    at += d[at..].iter().position(|b| matches!(b, b',' | b'}' | b']') || b.is_ascii_whitespace())?;
                    start..at
                };
                let o = open.last_mut()?;
                match o.next.take() {
                    Some(name) if KEPT.contains(&name) => o.kept.push(("", name, value)),
                    None if o.object && *b == b'"' => o.next = Some(text.get(value)?),
                    _ => {}
                }
            }
        }
    }
    None
}

/// The game keeps one entry for each kind of staff, and its saves point to it by this number.
fn job(id: &str) -> &'static str {
    match id {
        "-1220828955" => "Doctor",
        "-410667657" => "Nurse",
        "-488533971" => "Assistant",
        "-2008619133" => "Janitor",
        _ => "Staff",
    }
}

fn campus_looks(d: &[u8]) -> bool {
    // A MessagePack map of 16 or more entries that starts with the game's version.
    matches!(d, [0xDE, _, _, 0xA7, ..]) && d[4..].starts_with(b"Version")
}

pub fn looks(d: &[u8]) -> bool {
    campus_looks(d) || d.starts_with(b"{\"Level\":{") && memchr::memmem::find(d, b"\"$type\":\"TH20.").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if campus_looks(d) {
        campus(d)
    } else {
        read(d).ok_or_else(|| problem!(Damaged, "the hospital could not be read").into())
    }
}

/// A Campus level or career, with the game's own limits on what the screen edits.
fn campus(d: &[u8]) -> Result<TreeDoc, String> {
    let mut t = super::msgpack::parse(d)?;
    let one = |p: &str| vec![p.to_owned()];
    if t.view.get("TotalKudosh").is_some() {
        t.limit(&[one("/TotalKudosh"), one("/TotalCumulativeKudosh")].concat(), 0, MOST_MONEY);
    } else if t.view.get("UniversityLevel").is_some() && t.view.get("Balance").is_some() {
        // A list is kept as its kind, its number and then its entries.
        let len = |v: Option<&Value>| v.and_then(|v| v.get(2)).and_then(Value::as_array).map_or(0, Vec::len);
        let staff = len(t.view.get("Staff"));
        let people = len(t.view.get("Characters"));
        let loans: Vec<i64> = t.view.pointer("/LoansSaveData/Loans/2").and_then(Value::as_array).into_iter().flatten().map(|l| l["Amount"].as_i64().unwrap_or(0)).collect();
        t.limit(&one("/Balance"), -MOST_MONEY, MOST_MONEY);
        t.limit(&(0..staff).map(|i| format!("/Staff/2/{i}/Salary")).collect::<Vec<_>>(), 0, MOST_SALARY);
        let needs = |need| (0..people).map(move |i| format!("/Characters/2/{i}/Attributes/{need}/Value"));
        t.limit(&needs("Energy").chain(needs("Happiness")).collect::<Vec<_>>(), 0, 100);
        for (i, amount) in loans.into_iter().enumerate() {
            t.limit(&one(&format!("/LoansSaveData/Loans/2/{i}/OutstandingBalance")), 0, amount);
        }
    } else {
        return Err(problem!(OtherFile, "not a level or a career of the campus").into());
    }
    t.kind_name = CAMPUS.into();
    Ok(t.with_note(crate::i18n::tx("Close the game first.")))
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let text = std::str::from_utf8(d).ok()?;
    let (mut balance, mut staff, mut loans) = (vec![], vec![], vec![]);
    let mut spans = vec![];
    // Adds a value with its limits and gives back what it holds now.
    let mut put = |path: String, at: Range<usize>, most: i64| -> Option<Value> {
        let now: Value = serde_json::from_str(&text[at.clone()]).ok().filter(Value::is_number)?;
        let kind = if now.is_f64() { Kind::Real(0.0, most as f64) } else { Kind::Number(if path == "/Balance" { -most } else { 0 }, most) };
        spans.push((path, Span { at: vec![at], lengths: vec![], kind }));
        Some(now)
    };
    let mut kinds: std::collections::HashMap<&str, usize> = Default::default();
    each_object(text, |o| {
        let number = |r: Option<Range<usize>>| text[r?].parse::<f64>().ok();
        if let (Some(rank), Some(salary)) = (o.get("Rank"), o.get("_salary")) {
            let job = o.inner("Definition", "$ref").map_or("Staff", |r| job(&text[r]));
            let nth = kinds.entry(job).or_default();
            *nth += 1;
            let own = o.inner("_name", "_userSpecifiedName").map(|r| &text[r]).filter(|n| *n != "null" && !n.contains('\\'));
            let name = own.map_or_else(|| format!("{job} {nth}"), |n| format!("{job} {nth} ({n})"));
            let mut row = serde_json::Map::from_iter([("Name".to_owned(), Value::from(name))]);
            let at = format!("/Staff/{}", staff.len());
            let mut add = |name: &str, r: Option<Range<usize>>, most: Option<f64>| {
                if let (Some(r), Some(most)) = (r, most) {
                    if let Some(v) = put(format!("{at}/{name}"), r, most as i64) {
                        row.insert(name.into(), v);
                    }
                }
            };
            add("Rank", Some(rank), Some(TOP_RANK));
            add("XP", o.inner("XP", "_value"), number(o.inner("XP", "_max")));
            add("Salary", Some(salary), Some(MOST_SALARY as f64));
            add("Energy", o.inner("Energy", "_value"), number(o.inner("Energy", "_max")));
            add("Happiness", o.inner("Happiness", "_value"), number(o.inner("Happiness", "_max")));
            staff.push(Value::from(row));
        } else if let (Some(left), Some(amount)) = (o.get("_outstandingBalance"), number(o.get("_loanAmount"))) {
            // A loan that isn't running keeps its old balance, which is no longer collected.
            if o.get("Active").is_some_and(|r| &text[r] == "false") {
                return;
            }
            let at = format!("/Loans/{}", loans.len());
            if let Some(v) = put(format!("{at}/Left to pay"), left, amount as i64) {
                loans.push(json!({"Loan": format!("Loan of {amount}"), "Left to pay": v}));
            }
        }
        balance.extend(o.balance());
    })?;
    let [at] = &balance[..] else { return None };
    let balance = put("/Balance".into(), at.clone(), MOST_MONEY)?;
    let view = json!({"Balance": balance, "Staff": staff, "Loans": loans});
    Some(finish(d, view, spans, HOSPITAL))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn file(kind: &[u8; 4], head: &M, body: &[u8], filling: usize) -> Vec<u8> {
        let mut h = vec![];
        rmpv::encode::write_value(&mut h, head).unwrap();
        let packed = lz4_flex::block::compress(body);
        let mut d = kind.to_vec();
        d.extend(1u32.to_le_bytes());
        d.extend((h.len() as u64).to_le_bytes());
        d.extend((packed.len() as u32).to_le_bytes());
        d.extend((body.len() as u32).to_le_bytes());
        d.extend(h);
        d.extend(packed);
        d.resize(d.len() + filling, 0);
        d
    }

    fn head_of(d: &[u8]) -> M {
        rmpv::decode::read_value(&mut &d[parts(d).unwrap().head]).unwrap()
    }

    fn hospital() -> Vec<u8> {
        let person = |id: &str, own: &str| {
            format!(
                r#"{{"Definition":{{"$ref":"{id}"}},"Rank":2,"XP":{{"_modifiers":null,"_value":300.0,"_max":600.0}},"Energy":{{"_value":30.3247,"_max":100.0}},"StaffRecord":{{"CurrentRecord":{{"XP":0}}}},"_salary":9402,"Happiness":{{"_modifiers":[],"_value":41.5,"_max":100.0}},"_name":{{"FirstName":{{"_term":"a"}},"_userSpecifiedName":{own}}}}}"#
            )
        };
        let mut s = format!(
            r#"{{"Level":{{"_financeManager":{{"_balance":530588,"$type":"TH20.X"}},"_offers":[{{"Active":false,"_loanAmount":100000,"_outstandingBalance":29773}},{{"Active":true,"_loanAmount":50000,"_outstandingBalance":5}}],"_staff":[{},{}],"Deep":"#,
            person("-1220828955", "null"),
            person("-410667657", "\"Joy\"")
        );
        s.push_str(&"[".repeat(200));
        s.push_str(&"]".repeat(200));
        s.push_str("}}");
        s.into_bytes()
    }

    #[test]
    fn edits_a_hospital_in_place() {
        let body = hospital();
        assert!(looks(&body));
        let mut t = parse(&body).unwrap();
        assert_eq!(t.view["Staff"][1]["Name"], "Nurse 1 (Joy)");
        assert_eq!(t.view["Loans"][0]["Loan"], "Loan of 50000");
        assert_eq!(t.view["Loans"].as_array().unwrap().len(), 1);
        t.set("/Balance", json!(1_000_000)).unwrap();
        t.set("/Staff/0/XP", json!(600.0)).unwrap();
        t.set("/Staff/1/Rank", json!(4)).unwrap();
        t.set("/Loans/0/Left to pay", json!(0)).unwrap();
        assert!(t.set("/Staff/0/XP", json!(601.0)).is_err());
        assert!(t.set("/Staff/0/Rank", json!(5)).is_err());
        let new = t.to_bytes().unwrap();
        let expected = String::from_utf8(body)
            .unwrap()
            .replacen("300.0", "600.0", 1)
            .replace(":530588,", ":1000000,")
            .replace(r#""_outstandingBalance":5}"#, r#""_outstandingBalance":0}"#);
        let last = expected.rfind(r#""Rank":2"#).unwrap();
        assert_eq!(String::from_utf8(new).unwrap(), format!("{}{}{}", &expected[..last], r#""Rank":4"#, &expected[last + 8..]));
    }

    #[test]
    fn odd_white_space_is_passed_over() {
        assert_eq!(level_balance(b"{\"a\":{\"_balance\":\x0C 5}}"), Some(5));
        assert_eq!(level_balance(b"{\"a\":{\"_balance\":5},\"b\":{\"_balance\":{}}}"), Some(5));
    }

    #[test]
    fn refuses_a_broken_hospital() {
        let body = hospital();
        assert!(parse(&body[..body.len() - 1]).is_err());
        assert!(parse(&[&body[..], b"}"].concat()).is_err());
        for n in (0..body.len()).step_by(7) {
            assert!(parse(&body[..n]).is_err());
        }
    }

    #[test]
    fn keeps_the_money_of_the_head_in_step() {
        let head = M::Array(vec![1.into(), "913".into(), M::Nil, M::Nil, M::Nil, 530588.into(), M::F32(0.5)]);
        let old = file(b"tphl", &head, &hospital(), 0);
        let body = open(&old).unwrap();
        assert_eq!(pack(&old, &body).unwrap(), old);
        let new = pack(&old, &String::from_utf8(body).unwrap().replace("530588", "77").into_bytes()).unwrap();
        assert_eq!(head_of(&new)[5], M::from(77));
        assert!(open(&new).unwrap().windows(13).any(|w| w == br#""_balance":77"#));

        // A career's head has the stars before the Kudosh.
        let head = M::Array(vec![1.into(), "1".into(), "Uni".into(), 21.into(), 3465.into(), M::Nil, M::Nil, false.into()]);
        let old = file(b"tphm", &head, br#"{"Metagame":{"_totalSilver":3465}}"#, 0);
        let new = pack(&old, br#"{"Metagame":{"_totalSilver":99}}"#).unwrap();
        assert_eq!((&head_of(&new)[3], &head_of(&new)[4]), (&M::from(21), &M::from(99)));

        let map = |n: i64| M::Map(vec![("Balance".into(), n.into()), ("Name".into(), "Uni".into())]);
        let bytes = |v: &M| {
            let mut b = vec![];
            rmpv::encode::write_value(&mut b, v).unwrap();
            b
        };
        let old = file(b"tpcl", &M::Array(vec![2.into(), 0.into(), map(141_269)]), &bytes(&map(141_269)), 500);
        let new = pack(&old, &bytes(&map(9))).unwrap();
        assert_eq!(new.len(), old.len());
        assert_eq!(head_of(&new)[2], map(9));
        assert!(pack(&old, &bytes(&map(3_000_000_000))).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("hospital", &hospital(), 30);
    }
}
