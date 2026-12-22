//! Chernobylite saves (`SaveGameFile.sav`, `Day29.sav` and the like): an Unreal save that keeps each
//! part of the game packed into a byte array under its name. What Igor carries is a list of stacks,
//! each with the item, the amount, its place in the grid and the parts fitted to it.

use crate::i18n::tx;
use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, props4, text, u32_at};
use crate::tree::TreeDoc;

pub const KIND: &str = "Chernobylite save";
const CLASS: &[u8] = b"/Script/ChernobylGame.CustomSaveGame\0";

/// The item, where it is listed, its name and how many make a full stack.
const ITEMS: [(&str, &str, &str, i64); 17] = [
    ("Chemicals", MATERIALS, "Chemicals", 30),
    ("ElectronicalParts", MATERIALS, tx("Electronic parts"), 30),
    ("Flammable", MATERIALS, tx("Flammable materials"), 30),
    ("MechanicalParts", MATERIALS, tx("Mechanical parts"), 30),
    ("Adrenaline", SUPPLIES, "Adrenaline", 2),
    (tx("Alcohol"), SUPPLIES, tx("Alcohol"), 2),
    ("AmmoBlaster", SUPPLIES, tx("Blaster ammo"), 3),
    ("AntiRad", SUPPLIES, tx("Anti-radiation medicine"), 3),
    ("CeramicPlate", SUPPLIES, tx("Ceramic plates"), 5),
    ("Flare", SUPPLIES, "Flares", 3),
    ("FoodRation", SUPPLIES, tx("Food rations"), 2),
    ("GasMaskFilter", SUPPLIES, tx("Gas mask filters"), 5),
    ("Lockpick", SUPPLIES, "Lockpicks", 5),
    ("medicine", SUPPLIES, "Medicine", 3),
    ("WeakPsycho", SUPPLIES, tx("Weak psychotropics"), 3),
    ("Ammo3", SUPPLIES, tx("Ammo (type 3)"), 10),
    ("Ammo5", SUPPLIES, tx("Ammo (type 5)"), 10),
];
const MATERIALS: &str = "Crafting materials";
const SUPPLIES: &str = "Supplies";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(&d[..d.len().min(16 << 10)], CLASS).is_some()
}

/// Where the bytes packed under `name` start and end.
fn packed(d: &[u8], name: &str) -> Option<(usize, usize)> {
    let mut key = (name.len() as u32 + 1).to_le_bytes().to_vec();
    key.extend(name.bytes().chain([0]));
    // The names of the packed values themselves are written the same way, with another type behind.
    memchr::memmem::find_iter(d, &key).find_map(|at| {
        let from = at + key.len();
        if !d[from..].starts_with(b"\x05\0\0\0Data\0") {
            return None;
        }
        let list = props4(d, from)?.0;
        let data = get(&list, "Data").filter(|p| p.ty == "ArrayProperty")?;
        (u32_at(d, data.at)?.checked_add(4)? == data.end - data.at).then_some((data.at + 4, data.end))
    })
}

struct Stack {
    item: String,
    amount: usize,
}

fn stacks(d: &[u8]) -> Option<Vec<Stack>> {
    let (at, end) = packed(d, "InventoryItems")?;
    let count = u32_at(d, at)?;
    // The list describes its struct first: name, type, size, struct name and id.
    let at = text(d, text(d, at + 4)?.1)?.1;
    let mut at = text(d, at + 8)?.1 + 17;
    let mut out = vec![];
    for _ in 0..count {
        let (item, next) = text(d, at)?;
        let amount = text(d, next)?.1;
        let parts = u32_at(d, amount + 16)?;
        at = amount + 20;
        for _ in 0..parts {
            at = text(d, at)?.1;
        }
        if at > end {
            return None;
        }
        out.push(Stack { item, amount });
    }
    (at == end).then_some(out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This is not a Chernobylite save.".into());
    }
    let stacks = stacks(d).ok_or("The inventory in this Chernobylite save can't be read.")?;
    let mut b = Builder::new(d);
    b.info(&["Save", "Stacks carried"], stacks.len());
    if let Some((at, _)) = packed(d, "SkillPoints").filter(|p| p.1 - p.0 == 4) {
        b.ranged(&["Igor", "Skill points"], at, Kind::I32, 0, 99);
    }
    let mut seen = [0; ITEMS.len()];
    for s in &stacks {
        let Some(i) = ITEMS.iter().position(|x| x.0 == s.item) else { continue };
        let (_, group, name, most) = ITEMS[i];
        seen[i] += 1;
        let label = if seen[i] == 1 { name.to_string() } else { format!("{name} {}", seen[i]) };
        b.ranged(&[group, &label], s.amount, Kind::F32, 1, most);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as u32 + 1).to_le_bytes());
        d.extend(s.bytes().chain([0]));
    }

    fn pack(d: &mut Vec<u8>, key: &str, data: &[u8]) {
        for s in [key, "Data", "ArrayProperty"] {
            name(d, s);
        }
        d.extend((data.len() as u64 + 4).to_le_bytes());
        name(d, "ByteProperty");
        d.push(0);
        d.extend((data.len() as u32).to_le_bytes());
        d.extend(data);
        name(d, "None");
    }

    fn save() -> Vec<u8> {
        let mut d = b"GVAS".to_vec();
        name(&mut d, "/Script/ChernobylGame.CustomSaveGame");
        pack(&mut d, "SkillPoints", &5u32.to_le_bytes());
        let mut list = 3u32.to_le_bytes().to_vec();
        name(&mut list, "InventoryItems");
        name(&mut list, "StructProperty");
        list.extend([0; 8]);
        name(&mut list, "InventoryEntry");
        list.extend([0; 17]);
        for (item, amount, parts) in [("Chemicals", 30f32, &[][..]), ("AK47", 1.0, &["barrel_silencer"]), ("Chemicals", 4.5, &[])] {
            name(&mut list, item);
            name(&mut list, item);
            list.extend(amount.to_le_bytes());
            list.extend([0; 12]);
            list.extend((parts.len() as u32).to_le_bytes());
            for p in parts {
                name(&mut list, p);
            }
        }
        pack(&mut d, "InventoryItems", &list);
        d
    }

    #[test]
    fn stacks_and_skill_points_change() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Crafting materials/Chemicals 2", 31.into()).is_err());
        doc.set("/Crafting materials/Chemicals 2", 30.into()).unwrap();
        doc.set("/Igor/Skill points", 9.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Crafting materials/Chemicals 2").unwrap().as_f64(), Some(30.0));
        assert_eq!(again.view.pointer("/Igor/Skill points").unwrap(), 9);
    }

    #[test]
    fn cut_files_are_refused() {
        let d = save();
        for n in 0..d.len() - 10 {
            let _ = parse(&d[..n]);
        }
        assert!(parse(&d[..d.len() - 40]).is_err());
    }
}
