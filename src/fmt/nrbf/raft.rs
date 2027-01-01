//! Raft worlds: putting items into the free slots of a storage box and learning recipes. A box
//! saves only its used slots, so a new item is a new `RGD_Slot` object at the end of the message and
//! a reference to it at the end of the box's array, the way the game writes them. The learned
//! recipes are a plain list of item ids with some spare room at its end.

use super::{NrbfBackend, Obj, Prim, Val, P};
use crate::game_ui::raft;
use crate::tree::{Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

const EMPTY: &str = "Empty";
const SLOT: &str = "RGD_Slot";
/// A slot's values in the order the game writes them.
const FIELDS: [&str; 5] = ["SlotIndex", "ItemIndex", "ItemAmount", "ItemUses", "ExclusiveString"];

/// How many slots a storage box has, by its block: small, normal and large.
fn room(block: i64) -> Option<i64> {
    Some(match block {
        140 => 8,
        42 => 20,
        296 => 40,
        _ => return None,
    })
}

/// What can be added: "Empty", then every item by name.
fn names() -> &'static Arc<Vec<String>> {
    static NAMES: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut all: Vec<String> = raft::addable().map(|(_, n, _)| n.to_string()).collect();
        all.sort();
        all.insert(0, EMPTY.into());
        Arc::new(all)
    })
}

#[derive(Clone, Debug)]
struct StorageBox {
    /// Its place in `/Behaviours`.
    at: usize,
    /// Where its array keeps the number of slots, and where it ends.
    array: (usize, usize),
    free: Vec<i64>,
}

#[derive(Clone, Debug)]
pub(super) struct Boxes {
    list: Vec<StorageBox>,
    /// A slot's record from its class name to its first value.
    head: Vec<u8>,
    /// The end of the message, where new objects go.
    end: usize,
    learned: Option<Learned>,
}

/// The list of learned recipes.
#[derive(Clone, Copy, Debug)]
struct Learned {
    /// Where the array keeps its length, and where it ends.
    array: (usize, usize),
    /// Where the list keeps how much of the array is in use, and how much that is.
    size_at: usize,
    size: usize,
}

/// The storage boxes with free slots; `None` when this isn't a Raft world or its slots are
/// written in another way.
pub(super) fn boxes(p: &P, view: &Value) -> Option<Boxes> {
    view.get("ResearchTableWorld")?;
    let shown = view.get("Behaviours")?.as_array()?;
    let &(start, values) = p.heads.get(SLOT)?;
    let head = p.d.get(start..values)?;
    let meta = p.metas.get(&i32::from_le_bytes(head.get(1..5)?.try_into().ok()?))?;
    let shorts = meta.types.as_ref()?.iter().map(|t| t.0 == 0 && t.1 == 7).collect::<Vec<_>>();
    if head[0] != 5 || meta.names != FIELDS || shorts != [true, true, true, true, false] {
        return None;
    }
    let Obj::Class { members, .. } = p.objects.get(&p.root)? else { return None };
    let id = |v: &Val| if let Val::Ref(id) | Val::Back(id, _) = v { Some(*id) } else { None };
    let member = |id: i32, name: &str| match p.objects.get(&id)? {
        Obj::Class { members, .. } => members.iter().find(|m| super::member_name(&m.0) == name).map(|m| m.1.clone()),
        _ => None,
    };
    let list = members.iter().find(|m| super::member_name(&m.0) == "Behaviours").and_then(|m| id(&m.1))?;
    // The list is an object that holds its array.
    let list = member(list, "_items").as_ref().and_then(id).unwrap_or(list);
    let Obj::Array(behaviours) = p.objects.get(&list)? else { return None };
    // Growing something two places point to would change both.
    let mut uses: HashMap<i32, u32> = HashMap::new();
    for o in p.objects.values() {
        let mut count = |v: &Val| {
            if let Some(i) = id(v) {
                *uses.entry(i).or_default() += 1;
            }
        };
        match o {
            Obj::Class { members, .. } => members.iter().for_each(|m| count(&m.1)),
            Obj::Array(a) => a.iter().for_each(count),
            _ => {}
        }
    }
    let alone = |i: &i32| uses.get(i) == Some(&1);
    let mut out = vec![];
    for (at, b) in shown.iter().enumerate() {
        let (Some(block), Some(slots)) = (b.get("BlockIndex").and_then(Value::as_i64), b.get("Slots").and_then(Value::as_array)) else { continue };
        let Some(room) = room(block) else { continue };
        let array = behaviours.get(at).and_then(id).filter(alone).and_then(|b| member(b, "Slots")).as_ref().and_then(id).filter(alone).and_then(|s| p.arrays.get(&s));
        let used: Option<Vec<i64>> = slots.iter().map(|s| s.get("SlotIndex")?.as_i64()).collect();
        if let (Some(&array), Some(used)) = (array, used) {
            out.push(StorageBox { at, array, free: (0..room).filter(|n| !used.contains(n)).collect() });
        }
    }
    let learned = || {
        let table = members.iter().find(|m| super::member_name(&m.0) == "ResearchTableWorld").and_then(|m| id(&m.1))?;
        let list = member(table, "LearnedItems").as_ref().and_then(id)?;
        let array = *p.arrays.get(&member(list, "_items").as_ref().and_then(id).filter(alone)?)?;
        let Val::Prim(size, Some(leaf)) = member(list, "_size")? else { return None };
        if p.leaves[leaf].prim != Prim::I32 {
            return None;
        }
        let size = usize::try_from(size.as_u64()?).ok()?;
        // A type byte sits between the length and the numbers: 8 is a 32-bit whole number.
        (p.d.get(array.0 + 4) == Some(&8) && size <= array.1.checked_sub(array.0 + 5)? / 4).then_some(Learned { array, size_at: p.leaves[leaf].start, size })
    };
    Some(Boxes { learned: learned(), list: out, head: head[5..].to_vec(), end: p.pos.checked_sub(1)? })
}

pub(super) fn doc(mut view: Value, mut editable: HashMap<String, usize>, name: String, inner: NrbfBackend, boxes: Boxes) -> TreeDoc {
    let mut places = vec![];
    let mut new = Map::new();
    for (n, b) in boxes.list.iter().enumerate().filter(|(_, b)| !b.free.is_empty()) {
        let mut slots = Map::new();
        for &slot in &b.free {
            let key = (slot + 1).to_string();
            editable.insert(format!("/New items/{}/{key}", b.at), inner.leaves.len() + places.len());
            slots.insert(key, EMPTY.into());
            places.push((n, slot));
        }
        new.insert(b.at.to_string(), slots.into());
    }
    if let (Some(m), false) = (view.as_object_mut(), new.is_empty()) {
        m.insert("New items".into(), new.into());
    }
    let known: Vec<i64> = view.pointer("/ResearchTableWorld/LearnedItems").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let recipes: Vec<(i32, &str)> = raft::recipes().filter(|r| boxes.learned.is_some() && !known.contains(&r.0.into())).collect();
    let first = inner.leaves.len() + places.len();
    let mut open = Map::new();
    for (n, (_, name)) in recipes.iter().enumerate() {
        editable.insert(format!("/Recipes to learn/{}", crate::json_view::pointer_escape(name)), first + n);
        open.insert(name.to_string(), false.into());
    }
    if let (Some(m), false) = (view.as_object_mut(), open.is_empty()) {
        m.insert("Recipes to learn".into(), open.into());
    }
    TreeDoc::new(view, editable, name, Box::new(RaftBackend { inner, boxes, places, recipes }))
}

#[derive(Clone, Debug)]
struct RaftBackend {
    inner: NrbfBackend,
    boxes: Boxes,
    /// The free slots that can be filled, after the file's own values: (box, slot).
    places: Vec<(usize, i64)>,
    /// The recipes still to learn, after those.
    recipes: Vec<(i32, &'static str)>,
}

fn item(v: &Value) -> Option<(i32, &'static str, i32)> {
    raft::addable().find(|i| Some(i.1) == v.as_str())
}

impl RaftBackend {
    fn place(&self, leaf: usize) -> Option<(usize, i64)> {
        self.places.get(leaf.checked_sub(self.inner.leaves.len())?).copied()
    }

    fn recipe(&self, leaf: usize) -> Option<i32> {
        self.recipes.get(leaf.checked_sub(self.inner.leaves.len() + self.places.len())?).map(|r| r.0)
    }
}

impl Backend for RaftBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let (mut new, old): (Vec<_>, Vec<_>) = changes.iter().cloned().partition(|(l, _)| *l >= self.inner.leaves.len());
        // These come before the edits of the file's own values that start at the same place.
        let mut p = Patches::default();
        new.sort_by_key(|c| c.0);
        // The edited texts may have taken a number each.
        let mut id = self.inner.top_id.checked_add(old.len() as i32).ok_or(problem!(Lost, "the file has no object numbers left"))?;
        let mut next = || {
            id = id.checked_add(1).ok_or(problem!(Lost, "the file has no object numbers left"))?;
            Ok::<i32, String>(id)
        };
        let mut added: Vec<Vec<u8>> = vec![vec![]; self.boxes.list.len()];
        let mut objects = vec![];
        for (leaf, v) in &new {
            let (Some((n, slot)), Some((item, _, stack))) = (self.place(*leaf), item(v)) else { continue };
            let slot_id = next()?;
            added[n].push(9);
            added[n].extend(slot_id.to_le_bytes());
            objects.push(5);
            objects.extend(slot_id.to_le_bytes());
            objects.extend(&self.boxes.head);
            for x in [slot, item.into(), stack.into(), 1] {
                objects.extend(i16::try_from(x).map_err(|_| problem!(OutOfRange))?.to_le_bytes());
            }
            objects.extend(super::string_record(next()?, ""));
        }
        for (b, refs) in self.boxes.list.iter().zip(added).filter(|(_, r)| !r.is_empty()) {
            let (len_at, end) = b.array;
            let len = self.inner.raw.get(len_at..len_at + 4).and_then(|l| l.try_into().ok()).map(i32::from_le_bytes).ok_or(problem!(Damaged, "bad slot list"))?;
            p.add(len_at, len_at + 4, (len + (refs.len() / 5) as i32).to_le_bytes().to_vec());
            p.add(end, end, refs);
        }
        let learn: Vec<u8> = new.iter().filter(|c| c.1 == true).filter_map(|c| self.recipe(c.0)).flat_map(i32::to_le_bytes).collect();
        if let (Some(l), false) = (self.boxes.learned, learn.is_empty()) {
            let used = l.array.0 + 5 + l.size * 4;
            let size = i32::try_from(l.size + learn.len() / 4).map_err(|_| problem!(Damaged, "bad recipe list"))?.to_le_bytes();
            // The spare room goes; the list then fills its array exactly.
            p.add(l.array.0, l.array.0 + 4, size.to_vec());
            p.add(used, l.array.1, learn);
            p.add(l.size_at, l.size_at + 4, size.to_vec());
        }
        if !objects.is_empty() {
            p.add(self.boxes.end, self.boxes.end, objects);
        }
        p.append(self.inner.patches(&old)?);
        p.apply(&self.inner.raw)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if leaf >= self.inner.leaves.len() { v } else { self.inner.normalize(leaf, v) }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.place(leaf) {
            Some(_) if v == EMPTY || item(v).is_some() => Ok(()),
            Some(_) => Err(problem!(PickOne).into()),
            None if self.recipe(leaf).is_some() => v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into()),
            None => self.inner.check(leaf, v),
        }
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        self.place(leaf).map(|_| names().clone())
    }

    /// Any edit: what a box holds and which recipes are known decide what is on offer, and
    /// `agrees` compares everything else.
    fn reshapes(&self, _leaf: usize) -> bool {
        true
    }

    /// Everything as edited, with the added items at the end of their boxes and the new recipes at
    /// the end of theirs.
    fn agrees(&self, view: &Value, _changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        let (mut want, mut got) = (view.clone(), other.clone());
        for (n, slot) in &self.places {
            let at = self.boxes.list[*n].at;
            let Some((id, _, stack)) = view.pointer(&format!("/New items/{at}/{}", slot + 1)).and_then(item) else { continue };
            let slots = want.pointer_mut(&format!("/Behaviours/{at}/Slots")).and_then(Value::as_array_mut)?;
            slots.push(json!({"SlotIndex": slot, "ItemIndex": id, "ItemAmount": stack, "ItemUses": 1, "ExclusiveString": ""}));
        }
        for (id, name) in &self.recipes {
            if view["Recipes to learn"][*name] == true {
                want.pointer_mut("/ResearchTableWorld/LearnedItems").and_then(Value::as_array_mut)?.push((*id).into());
            }
        }
        for v in [&mut want, &mut got] {
            v.as_object_mut()?.shift_remove("New items");
            v.as_object_mut()?.shift_remove("Recipes to learn");
        }
        Some(want == got)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::super::lps_bytes;
    use super::super::tests::{back, save};
    use super::*;

    fn class(id: i32, name: &str, members: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut d = [&[2][..], &id.to_le_bytes(), &lps_bytes(name), &(members.len() as i32).to_le_bytes()].concat();
        members.iter().for_each(|m| d.extend(lps_bytes(m.0)));
        members.iter().for_each(|m| d.extend(&m.1));
        d
    }

    fn int(n: i32) -> Vec<u8> {
        [&[8, 8][..], &n.to_le_bytes()].concat()
    }

    /// A list of objects: record 7, id, shape, dimensions, length, kind (any object), references.
    fn list(id: i32, of: &[i32]) -> Vec<u8> {
        let head = [&[7][..], &id.to_le_bytes(), &[0], &1i32.to_le_bytes(), &(of.len() as i32).to_le_bytes(), &[2]].concat();
        [head, of.iter().flat_map(|&i| back(i)).collect()].concat()
    }

    /// Two small boxes, the first with 5 planks in its first slot, and one learned recipe.
    /// `second` is the list the other box keeps its slots in.
    fn world(second: i32) -> Vec<u8> {
        let learned = [&[15][..], &5i32.to_le_bytes(), &4i32.to_le_bytes(), &[8], &[32i32, 0, 0, 0].map(i32::to_le_bytes).concat()].concat();
        let slot = [
            &[12][..], &90i32.to_le_bytes(), &lps_bytes("Assembly"),
            &[5], &20i32.to_le_bytes(), &lps_bytes(SLOT), &5i32.to_le_bytes(),
            &FIELDS.iter().flat_map(|f| lps_bytes(f)).collect::<Vec<u8>>(),
            &[0, 0, 0, 0, 1, 7, 7, 7, 7], &90i32.to_le_bytes(),
            &[0i16, 21, 5, 1].map(i16::to_le_bytes).concat(), &super::super::string_record(21, ""),
        ].concat();
        let block = |id, slots| class(id, "RGD_Storage", &[("BlockIndex", int(140)), ("Slots", back(slots))]);
        save(&["ResearchTableWorld", "Behaviours"], &[
            back(3), back(10),
            class(3, "RGD_ResearchTable", &[("LearnedItems", back(4))]), class(4, "System.Collections.Generic.List`1[[System.Int32]]", &[("_items", back(5)), ("_size", int(1))]), learned,
            list(10, &[11, 12]), block(11, 13), block(12, second), list(13, &[20]), list(14, &[]), slot,
        ].concat())
    }

    #[test]
    fn items_and_recipes_are_added() {
        let d = world(14);
        let mut t = super::super::parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["New items"]["0"].as_object().unwrap().len(), 7);
        assert_eq!(t.view["New items"]["1"].as_object().unwrap().len(), 8);
        let (id, recipe) = raft::recipes().find(|r| r.0 != 32).unwrap();
        t.set("/New items/0/3", json!("Plank")).unwrap();
        t.set("/New items/1/1", json!("Plank")).unwrap();
        t.set(&format!("/Recipes to learn/{recipe}"), json!(true)).unwrap();
        let out = super::super::parse(&t.to_bytes().unwrap()).unwrap();
        assert!(t.agrees_with(&out));
        let (first, second) = (&out.view["Behaviours"][0]["Slots"], &out.view["Behaviours"][1]["Slots"]);
        assert_eq!((first[0]["ItemAmount"].as_i64(), first[1]["SlotIndex"].as_i64(), first[1]["ItemAmount"].as_i64()), (Some(5), Some(2), Some(20)));
        assert_eq!((second.as_array().unwrap().len(), second[0]["SlotIndex"].as_i64()), (1, Some(0)));
        assert_eq!(out.view["ResearchTableWorld"]["LearnedItems"], json!([32, id]));
    }

    /// The slot an item left is on offer once the file is read back, and the one it took isn't.
    #[test]
    fn an_item_moved_to_another_slot_is_kept() {
        let mut t = super::super::parse(&world(14)).unwrap();
        t.set("/Behaviours/0/Slots/0/SlotIndex", json!(4)).unwrap();
        let mut out = super::super::parse(&t.to_bytes().unwrap()).unwrap();
        assert!(out.view != t.view && t.agrees_with(&out));
        out.set_plain("/Behaviours/0/Slots/0/ItemAmount", json!(6));
        assert!(!t.agrees_with(&out));
    }

    #[test]
    fn boxes_that_share_their_slots_are_left_alone() {
        let t = super::super::parse(&world(13)).unwrap();
        assert!(t.view.get("New items").is_none());
        assert!(t.view.get("Recipes to learn").is_some());
    }

    /// Real worlds: `RAFT_SAVES=<folder> cargo test --lib raft_boxes_real -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn raft_boxes_real() {
        for f in std::fs::read_dir(std::env::var("RAFT_SAVES").unwrap()).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let mut t = super::super::parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            let boxes = t.view["New items"].as_object().cloned().unwrap_or_default();
            println!("{:?}: {} boxes with room, {} recipes to learn", f.file_name(), boxes.len(), t.view["Recipes to learn"].as_object().map_or(0, |m| m.len()));
            let mut want = 0;
            for (b, slots) in &boxes {
                for (n, slot) in slots.as_object().unwrap().keys().enumerate().take(3) {
                    t.set(&format!("/New items/{b}/{slot}"), json!(["Plank", "Titanium ingot", "Cooked shark"][n])).unwrap();
                    want += 1;
                }
            }
            let open: Vec<String> = t.view["Recipes to learn"].as_object().into_iter().flat_map(|m| m.keys().cloned()).collect();
            for r in &open {
                t.set(&format!("/Recipes to learn/{r}"), json!(true)).unwrap();
            }
            t.set("/WorldName", json!("Renamed")).unwrap();
            let out = t.to_bytes().unwrap();
            let back = super::super::parse(&out).unwrap();
            assert!(t.agrees_with(&back));
            let slots = |t: &TreeDoc| t.view["Behaviours"].as_array().unwrap().iter().filter_map(|b| b["Slots"].as_array()).map(Vec::len).sum::<usize>();
            assert_eq!(slots(&back), slots(&t) + want);
            assert!(open.is_empty() || back.view.get("Recipes to learn").is_none());
            if let Ok(o) = std::env::var("RAFT_OUT") {
                std::fs::write(std::path::Path::new(&o).join(f.file_name()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("world", &world(2), 30);
    }
}
