//! Dead Island (Definitive Edition and Riptide) saves, once the gzip is off: a flat binary that
//! starts `FF FF FF FF 00 00 00 00 05 00 00 00`. The money, and the weapons, parts and supplies
//! carried or stored; every other byte is kept as it was. The words at 0x14, 0x18 and 0x1C are a
//! format number and two places in the file, not the character's level or health. Offsets follow the
//! layout notes of the public dead-island-definitive-save-editor project (facts only; the code here
//! is new).

use serde_json::{json, Value};
use super::bytes::u32_at;

fn wstr(d: &[u8], p: &mut usize) -> Option<()> {
    let n = u16::from_le_bytes(d.get(*p..*p + 2)?.try_into().ok()?) as usize;
    d.get(*p + 2..*p + 2 + n)?;
    *p += 2 + n;
    Some(())
}

/// Where the money is; the items follow it.
fn money_at(d: &[u8]) -> Option<usize> {
    if d.len() < 0x40 || u32_at(d, 0)? != u32::MAX || u32_at(d, 4)? != 0 || u32_at(d, 8)? != 5 {
        return None;
    }
    let mut p = 0x30;
    for _ in 0..3 {
        wstr(d, &mut p)?; // map, checkpoint, spawn point
    }
    p += 4;
    wstr(d, &mut p)?; // character key
    p += 4 + 8;
    wstr(d, &mut p)?; // second checkpoint
    p += 8; // two unknown values
    u32_at(d, p)?;
    (1..=200).contains(&u32_at(d, 0x14)?).then_some(p)
}

/// cap: the most of one thing, unless the save already holds more of it.
const MOST: u64 = 99;
/// cap: the most for a stack already above 99, as the Definitive Edition allows.
const BIG: u64 = 999;
/// cap: a workbench upgrades a weapon three times.
const UPGRADES: u64 = 3;
/// The bytes between two items are at most the headings of a new list.
const GAP: usize = 40;

/// Something carried or stored: its id, a blueprint, a number of its own, how many (or the rounds
/// loaded), the condition and the upgrades.
struct Item {
    id: String,
    /// Where the number of its own is.
    at: usize,
}

impl Item {
    fn count(&self) -> usize {
        self.at + 4
    }
    fn condition(&self) -> usize {
        self.at + 8
    }
    fn upgrades(&self) -> usize {
        self.at + 12
    }
    fn end(&self) -> usize {
        self.at + 16
    }
    fn list(&self) -> Option<&'static str> {
        let id = self.id.strip_prefix("zzz_").unwrap_or(&self.id);
        match id.split('_').next()? {
            "Melee" if id != "Melee_Fists" => Some(WEAPONS),
            "Firearm" => Some(GUNS),
            "CraftPart" | "Car Part" => Some(PARTS),
            "Medkit" | "Powerup" | "Throwable" | "Food" => Some(SUPPLIES),
            _ => None,
        }
    }
}

const WEAPONS: &str = "Melee weapons";
const GUNS: &str = "Firearms";
const PARTS: &str = "Crafting parts";
const SUPPLIES: &str = "Supplies";

/// A short printable text.
fn label(d: &[u8], p: &mut usize) -> Option<String> {
    let from = *p + 2;
    let mut q = *p;
    wstr(d, &mut q)?;
    let t = d.get(from..q)?;
    if !(3..=80).contains(&t.len()) || !t.iter().all(|b| (0x20..0x7F).contains(b)) {
        return None;
    }
    *p = q;
    Some(String::from_utf8_lossy(t).into_owned())
}

fn item_at(d: &[u8], p: usize) -> Option<Item> {
    let mut q = p;
    let id = label(d, &mut q)?;
    let plan = label(d, &mut q)?;
    let item = Item { id, at: q };
    (d.len() >= item.end() && (plan == "None" || plan.contains("raftplan"))).then_some(item)
}

/// The items, from the quick slots to the last one in storage.
fn items(d: &[u8], money: usize) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    let mut p = money + 4;
    let mut limit = p + 400;
    while p < d.len().min(limit) {
        match item_at(d, p) {
            Some(item) => {
                p = item.end();
                limit = p + GAP;
                out.push(item);
            }
            None => p += 1,
        }
    }
    out
}

/// `CraftPart_BatteryLarge` reads as "Battery large".
fn name(id: &str) -> String {
    let id = id.strip_prefix("zzz_").unwrap_or(id);
    let id = id.split_once('_').map_or(id, |x| x.1);
    let id = id.strip_prefix("leg_").unwrap_or(id);
    let known = NAMES.iter().find(|(i, _)| *i == id).map(|n| n.1);
    known.map_or_else(|| super::uprops::spaced(id.strip_suffix("RwGen").or_else(|| id.strip_suffix("Gen")).unwrap_or(id)), str::to_string)
}

const NAMES: &[(&str, &str)] = &[
    ("AssassinsGreed", "Assassin's Greed"),
    ("BatteryLarge", "Large battery"),
    ("BouncersPal", "Bouncer's Pal"),
    ("DefenderOfTheMotherland", "Defender of the Motherland"),
    ("DeoBomb", "Deo-bomb"),
    ("DrawnedMeat", "Drowner meat"),
    ("DrugsUnit", "Drugs"),
    ("GabrielsSledgeHammer", "Gabriel's Sledgehammer"),
    ("GasForLighter", "Lighter gas"),
    ("HealthPackLarge", "Large medkit"),
    ("HealthPackMedium", "Medkit"),
    ("HealthPackSmall", "Small medkit"),
    ("Homerun", "Home Run"),
    ("IncendiaryGrenade", "Incendiary grenade"),
    ("Italianplumber", "Italian Plumber"),
    ("Lp4000Battery", "LP4000 battery"),
    ("Mccall9Mm", "McCall 9mm"),
    ("VikingOfTheSouth", "Viking of the South"),
    ("Zedsdemise", "Zed's Demise"),
];

pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    let money = money_at(data)?;
    let mut v = json!({ "Money": u32_at(data, money)? });
    for list in [WEAPONS, GUNS, PARTS, SUPPLIES] {
        v[list] = json!([]);
    }
    for item in items(data, money) {
        let Some(list) = item.list() else { continue };
        let mut one = json!({ "Name": name(&item.id) });
        if list == WEAPONS {
            let c = f32::from_bits(u32_at(data, item.condition())?);
            if (0.0..10_000.0).contains(&c) {
                one["Condition"] = crate::tree::f32_value(c);
            }
        } else {
            one[if list == GUNS { "Rounds loaded" } else { "Amount" }] = json!(u32_at(data, item.count())?);
        }
        if list == WEAPONS || list == GUNS {
            one["Upgrades"] = json!(u32_at(data, item.upgrades())?);
        }
        v[list].as_array_mut()?.push(one);
    }
    serde_json::to_vec_pretty(&v).ok()
}

pub fn pack(original: &[u8], json: &[u8]) -> Result<Vec<u8>, String> {
    let money = money_at(original).ok_or("The Dead Island save this was opened from is not valid")?;
    let read = |b: &[u8]| serde_json::from_slice::<Value>(b).map_err(|e| e.to_string());
    let v = read(json)?;
    let was = read(&open(original).ok_or("The Dead Island save this was opened from is not valid")?)?;
    let mut out = original.to_vec();
    let n = v.get("Money").and_then(Value::as_u64).filter(|n| *n <= u32::MAX as u64).ok_or("Money: this must be a whole number")?;
    out[money..money + 4].copy_from_slice(&(n as u32).to_le_bytes());
    for list in [WEAPONS, GUNS, PARTS, SUPPLIES] {
        let held: Vec<Item> = items(original, money).into_iter().filter(|i| i.list() == Some(list)).collect();
        let now = v.get(list).and_then(Value::as_array).filter(|a| a.len() == held.len()).ok_or(problem!(CantAdd, "Items can't be added or removed here"))?;
        for (i, (item, one)) in held.iter().zip(now).enumerate() {
            let old = &was[list][i];
            if one.as_object().map(|o| o.keys().collect::<Vec<_>>()) != old.as_object().map(|o| o.keys().collect()) || one["Name"] != old["Name"] {
                return Err("An item can't be turned into another one here".into());
            }
            for (key, at, most) in [("Amount", item.count(), MOST), ("Rounds loaded", item.count(), MOST), ("Upgrades", item.upgrades(), UPGRADES)] {
                if one[key] == old[key] {
                    continue;
                }
                let held = old[key].as_u64().unwrap_or(0);
                let most = if key == "Amount" && held > most { held.max(BIG) } else { most };
                let n = one[key].as_u64().filter(|n| *n <= most).ok_or(format!("{key}: this must be a number from 0 to {most}"))?;
                out[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
            }
            if one["Condition"] != old["Condition"] {
                let c = one["Condition"].as_f64().filter(|c| (0.0..=1000.0).contains(c)).ok_or("Condition: this must be a number from 0 to 1000")?;
                out[item.condition()..item.condition() + 4].copy_from_slice(&(c as f32).to_le_bytes());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0xFF; 4];
        d.extend([0, 0, 0, 0, 5, 0, 0, 0, 12, 0, 0, 0, 5, 0, 0, 0]);
        d.extend([101u32, 171, 167, 0, 2, 12, 3].iter().flat_map(|n| n.to_le_bytes()));
        for s in ["ACT1A", "Hub", "Spawn"] {
            d.extend((s.len() as u16).to_le_bytes());
            d.extend(s.as_bytes());
        }
        d.extend([4, 0, 0, 0]);
        d.extend([9, 0]);
        d.extend(b"Type;SamB");
        d.extend([0u8; 12]);
        d.extend([3, 0]);
        d.extend(b"abc");
        d.extend([0u8; 8]);
        d.extend(1234u32.to_le_bytes());
        d.extend([0u8; 40]);
        for (id, plan, own, n, c, up) in [("Medkit_HealthPackLarge", "None", 0u32, 5u32, -1.0f32, 0u32), ("Firearm_M9Gen", "Craftplan_Pridegun", 7, 15, -1.0, 3), ("Melee_leg_Zedsdemise", "None", 9, 1, 67.5, 2), ("CraftPart_Nails", "None", 0, 12, -1.0, 0)] {
            for t in [id, plan] {
                d.extend((t.len() as u16).to_le_bytes());
                d.extend(t.as_bytes());
            }
            for n in [own, n, c.to_bits(), up] {
                d.extend(n.to_le_bytes());
            }
            d.push(0);
        }
        d.extend([0u8; 40]);
        d
    }

    #[test]
    fn a_stack_above_99_can_still_be_raised() {
        let mut d = sample();
        let nails = items(&d, money_at(&d).unwrap()).into_iter().find(|i| i.list() == Some(PARTS)).unwrap().count();
        d[nails..nails + 4].copy_from_slice(&658u32.to_le_bytes());
        let mut v: Value = serde_json::from_slice(&open(&d).unwrap()).unwrap();
        v[PARTS][0]["Amount"] = json!(999);
        let out = pack(&d, &serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(u32_at(&out, nails), Some(999));
        v[PARTS][0]["Amount"] = json!(1000);
        assert!(pack(&d, &serde_json::to_vec(&v).unwrap()).is_err());
    }

    #[test]
    fn edits_items_in_place() {
        let d = sample();
        let mut v: Value = serde_json::from_slice(&open(&d).unwrap()).unwrap();
        assert_eq!(v[PARTS], json!([{"Name": "Nails", "Amount": 12}]));
        assert_eq!(v[WEAPONS], json!([{"Name": "Zed's Demise", "Condition": 67.5, "Upgrades": 2}]));
        v[PARTS][0]["Amount"] = json!(99);
        v[WEAPONS][0]["Condition"] = json!(100.0);
        v[GUNS][0]["Upgrades"] = json!(1);
        let out = pack(&d, &serde_json::to_vec(&v).unwrap()).unwrap();
        let again: Value = serde_json::from_slice(&open(&out).unwrap()).unwrap();
        assert_eq!(again, v);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
        v[PARTS][0]["Amount"] = json!(100);
        assert!(pack(&d, &serde_json::to_vec(&v).unwrap()).is_err());
        v[PARTS] = json!([]);
        assert!(pack(&d, &serde_json::to_vec(&v).unwrap()).is_err());
    }

    #[test]
    fn edits_money_in_place() {
        let d = sample();
        let json = open(&d).unwrap();
        let mut v: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v["Money"], 1234);
        v["Money"] = json!(99);
        let out = pack(&d, &serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(out.len(), d.len());
        let v2: Value = serde_json::from_slice(&open(&out).unwrap()).unwrap();
        assert_eq!(v2["Money"], 99);
        // The header words are left alone.
        assert_eq!(out[..0x30], d[..0x30]);
        assert!(v2.get("Level").is_none() && v2.get("Health").is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
