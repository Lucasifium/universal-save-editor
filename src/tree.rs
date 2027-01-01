//! Generic editable tree documents.
//!
//! Every structured binary/text format works the same way: a format reader builds a
//! friendly display tree (`serde_json::Value`) and registers each editable scalar as a
//! numbered *leaf* that the format's `Backend` knows how to rewrite. Saving hands the
//! backend only the leaves that changed, so anything the editor doesn't understand is
//! written back untouched.

use crate::formats::same_json;
use crate::pointers::PtrMap;
use serde_json::{Map, Number, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

mod texts;

pub trait Backend: std::fmt::Debug + Send + Sync {
    /// Produce the file bytes with `changes` (leaf id, new value) applied.
    /// With no changes this must reproduce the original data.
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String>;
    /// Adjust a new value to what the format can actually store (e.g. round to the
    /// nearest 32-bit float), so the screen shows exactly what gets saved.
    fn normalize(&self, _leaf: usize, v: Value) -> Value {
        v
    }
    /// Validate a new value before it's accepted (ranges, types).
    fn check(&self, _leaf: usize, _v: &Value) -> Result<(), String> {
        Ok(())
    }
    /// Like `check`, with the current view, for values whose limit depends on other values
    /// (e.g. attributes that add up to a level).
    fn check_with(&self, leaf: usize, v: &Value, _view: &Value) -> Result<(), String> {
        self.check(leaf, v)
    }
    /// Why this value can't go in even if it's the one the file held (it no longer fits the
    /// other values).
    fn refuses(&self, _leaf: usize, _v: &Value, _view: &Value) -> Option<String> {
        None
    }
    /// Number of extra places kept in sync with a leaf (e.g. Ren'Py rollback history).
    fn linked(&self, _leaf: usize) -> usize {
        0
    }
    /// Other values that follow from a change (e.g. a Pokémon's experience and stats
    /// after its level is edited), as (pointer, new value). `view` already holds the
    /// new value of `leaf`.
    fn derived(&self, _leaf: usize, _view: &Value) -> Vec<(String, Value)> {
        vec![]
    }
    /// A fixed list of allowed values (shown as a drop-down), if the field has one.
    fn choices(&self, _leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        None
    }
    /// Does changing this leaf change the file's layout (e.g. add an item)? Then the saved
    /// file reads back as a different tree, and is checked with `TreeDoc::agrees_with`.
    fn reshapes(&self, _leaf: usize) -> bool {
        false
    }
    /// Is this a number whose highest value in the game isn't known?
    fn no_known_limit(&self, _leaf: usize) -> bool {
        false
    }
    /// Of the leaves that `reshapes`: does this one only change which choices the screen offers?
    /// Then it and every other value must still be there in the file read back.
    fn offers(&self, _leaf: usize) -> bool {
        false
    }
    /// Does writing keep this value in step with others (a total, a weapon's ammunition)? Then
    /// the file read back may hold another one, unless the player edited it as well.
    fn follows(&self, _leaf: usize) -> bool {
        false
    }
    /// The groups of the view that list what could be added to the file. Which things are in them
    /// depends on what the file has, so renaming an item it has puts one back.
    fn offered(&self) -> Vec<String> {
        vec![]
    }
    /// What the editable values should read back as, where writing changes one that was edited (an
    /// amount added on top of a count). `None` when that is what `view` says.
    fn expected(&self, _view: &Value) -> Option<Value> {
        None
    }
    /// Are the values that can't be edited worked out from the ones that can (a total, the name of
    /// what is in a slot)? Then only the editable ones are compared with the file read back.
    fn sums_up(&self) -> bool {
        false
    }
    /// After a layout-changing save: is `other` (the file read back) what `changes` should have
    /// made of it? `None` when the format leaves that to the comparison in `TreeDoc`.
    fn agrees(&self, _view: &Value, _changes: &[(usize, Value)], _other: &Value) -> Option<bool> {
        None
    }
    /// Extra decoded data a game screen draws from (e.g. a Terraria world's tile grid),
    /// too big for the value tree.
    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        None
    }
    /// Why a value that isn't editable can't be, when the format knows (shown on hover).
    fn read_only_reason(&self, _view: &Value, _ptr: &str) -> Option<String> {
        None
    }
    fn clone_box(&self) -> Box<dyn Backend>;
}

impl Clone for Box<dyn Backend> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// A format's own backend, with some of its numbers held to a range the game keeps, or extra
/// data handed to its screen (`TreeDoc::attach`).
#[derive(Debug)]
struct Limited {
    inner: Arc<dyn Backend>,
    leaves: std::collections::HashSet<usize>,
    lo: i64,
    hi: i64,
    extra: Option<Arc<dyn std::any::Any + Send + Sync>>,
}

impl Backend for Limited {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        self.inner.write(view, changes)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        self.inner.normalize(leaf, v)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let within = match v.as_i64() {
            Some(n) => (self.lo..=self.hi).contains(&n),
            None => v.as_f64().is_some_and(|n| (self.lo as f64..=self.hi as f64).contains(&n)),
        };
        if self.leaves.contains(&leaf) && !within {
            return Err(format!("this must be a number from {} to {}", self.lo, self.hi));
        }
        self.inner.check(leaf, v)
    }
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        if self.leaves.contains(&leaf) {
            return self.check(leaf, v);
        }
        self.inner.check_with(leaf, v, view)
    }
    fn refuses(&self, leaf: usize, v: &Value, view: &Value) -> Option<String> {
        self.inner.refuses(leaf, v, view)
    }
    fn linked(&self, leaf: usize) -> usize {
        self.inner.linked(leaf)
    }
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        self.inner.derived(leaf, view)
    }
    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        self.inner.choices(leaf, view)
    }
    fn reshapes(&self, leaf: usize) -> bool {
        self.inner.reshapes(leaf)
    }
    fn offers(&self, leaf: usize) -> bool {
        self.inner.offers(leaf)
    }
    fn no_known_limit(&self, leaf: usize) -> bool {
        self.inner.no_known_limit(leaf)
    }
    fn follows(&self, leaf: usize) -> bool {
        self.inner.follows(leaf)
    }
    fn sums_up(&self) -> bool {
        self.inner.sums_up()
    }
    fn offered(&self) -> Vec<String> {
        self.inner.offered()
    }
    fn expected(&self, view: &Value) -> Option<Value> {
        self.inner.expected(view)
    }
    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        self.inner.agrees(view, changes, other)
    }
    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.extra.clone().or_else(|| self.inner.attachment())
    }
    fn read_only_reason(&self, view: &Value, ptr: &str) -> Option<String> {
        self.inner.read_only_reason(view, ptr)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(Limited { inner: self.inner.clone(), leaves: self.leaves.clone(), lo: self.lo, hi: self.hi, extra: self.extra.clone() })
    }
}

/// A format's own backend, plus one shown value that is worked out from an edited one.
#[derive(Debug)]
struct Follows {
    inner: Arc<dyn Backend>,
    leaf: usize,
    source: String,
    target: String,
    rule: fn(i64) -> i64,
}

impl Backend for Follows {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        self.inner.write(view, changes)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        self.inner.normalize(leaf, v)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.inner.check(leaf, v)
    }
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.inner.check_with(leaf, v, view)
    }
    fn refuses(&self, leaf: usize, v: &Value, view: &Value) -> Option<String> {
        self.inner.refuses(leaf, v, view)
    }
    fn linked(&self, leaf: usize) -> usize {
        self.inner.linked(leaf)
    }
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let mut out = self.inner.derived(leaf, view);
        if leaf == self.leaf {
            if let Some(n) = view.pointer(&self.source).and_then(Value::as_i64) {
                out.push((self.target.clone(), Value::from((self.rule)(n))));
            }
        }
        out
    }
    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        self.inner.choices(leaf, view)
    }
    fn reshapes(&self, leaf: usize) -> bool {
        self.inner.reshapes(leaf)
    }
    fn offers(&self, leaf: usize) -> bool {
        self.inner.offers(leaf)
    }
    fn no_known_limit(&self, leaf: usize) -> bool {
        self.inner.no_known_limit(leaf)
    }
    fn follows(&self, leaf: usize) -> bool {
        self.inner.follows(leaf)
    }
    fn sums_up(&self) -> bool {
        self.inner.sums_up()
    }
    fn offered(&self) -> Vec<String> {
        self.inner.offered()
    }
    fn expected(&self, view: &Value) -> Option<Value> {
        self.inner.expected(view)
    }
    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        self.inner.agrees(view, changes, other)
    }
    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.inner.attachment()
    }
    fn read_only_reason(&self, view: &Value, ptr: &str) -> Option<String> {
        self.inner.read_only_reason(view, ptr)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(Follows { inner: self.inner.clone(), leaf: self.leaf, source: self.source.clone(), target: self.target.clone(), rule: self.rule })
    }
}

/// How the values of one format depend on each other, by pointer (see `TreeDoc::rule`).
pub trait Rules: std::fmt::Debug + Send + Sync {
    /// Like `Backend::derived`, for the value at `ptr`.
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)>;
    /// Like `Backend::check_with`; the format's own check has already passed.
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String>;
}

/// Values that can't pass another one (health and its maximum), as pointers: (value, most). A
/// value past the most is refused, and lowering the most brings the value down with it.
#[derive(Debug)]
pub struct Within(pub Vec<(String, String)>);

impl Rules for Within {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let n = |p: &str| view.pointer(p).and_then(Value::as_i64);
        self.0.iter().filter(|(v, most)| most == ptr && n(v) > n(most)).filter_map(|(v, most)| Some((v.clone(), Value::from(n(most)?)))).collect()
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        for most in self.0.iter().filter(|(p, _)| p == ptr).filter_map(|(_, most)| view.pointer(most).and_then(Value::as_i64)) {
            if v.as_i64().is_some_and(|n| n > most) {
                return Err(format!("this must be a whole number from 0 to {most}"));
            }
        }
        Ok(())
    }
}

/// Slots of an item and how many of it: an empty slot has no count to change.
#[derive(Debug)]
pub struct ItemFirst {
    /// Where the item of the count at a pointer is.
    pub item: fn(&str) -> Option<String>,
    /// What an empty slot is called.
    pub empty: &'static str,
}

impl Rules for ItemFirst {
    fn derived(&self, _ptr: &str, _view: &Value) -> Vec<(String, Value)> {
        vec![]
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let item = (self.item)(ptr).and_then(|p| view.pointer(&p));
        if item.is_some_and(|i| i == self.empty) && v.as_i64().is_some_and(|n| n > 0) {
            return Err(crate::i18n::tx("Choose an item for this slot before its count").into());
        }
        Ok(())
    }
}

/// The same value, where 5 and 5.0 are one number.
fn same_number(a: &Value, b: &Value) -> bool {
    a == b || a.is_f64() != b.is_f64() && a.is_number() && a.as_f64() == b.as_f64()
}

/// A format's own backend, plus rules that link its values.
#[derive(Debug)]
struct Ruled {
    inner: Arc<dyn Backend>,
    pointers: Arc<HashMap<usize, String>>,
    rules: Arc<dyn Rules>,
}

impl Backend for Ruled {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        self.inner.write(view, changes)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        self.inner.normalize(leaf, v)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.inner.check(leaf, v)
    }
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.inner.check_with(leaf, v, view)?;
        self.pointers.get(&leaf).map_or(Ok(()), |p| self.rules.check(p, v, view))
    }
    fn refuses(&self, leaf: usize, v: &Value, view: &Value) -> Option<String> {
        self.pointers.get(&leaf).and_then(|p| self.rules.check(p, v, view).err()).or_else(|| self.inner.refuses(leaf, v, view))
    }
    fn linked(&self, leaf: usize) -> usize {
        self.inner.linked(leaf)
    }
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let mut out = self.inner.derived(leaf, view);
        if let Some(p) = self.pointers.get(&leaf) {
            out.extend(self.rules.derived(p, view));
        }
        out
    }
    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        self.inner.choices(leaf, view)
    }
    fn reshapes(&self, leaf: usize) -> bool {
        self.inner.reshapes(leaf)
    }
    fn offers(&self, leaf: usize) -> bool {
        self.inner.offers(leaf)
    }
    fn no_known_limit(&self, leaf: usize) -> bool {
        self.inner.no_known_limit(leaf)
    }
    fn follows(&self, leaf: usize) -> bool {
        self.inner.follows(leaf)
    }
    fn sums_up(&self) -> bool {
        self.inner.sums_up()
    }
    fn offered(&self) -> Vec<String> {
        self.inner.offered()
    }
    fn expected(&self, view: &Value) -> Option<Value> {
        self.inner.expected(view)
    }
    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        self.inner.agrees(view, changes, other)
    }
    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.inner.attachment()
    }
    fn read_only_reason(&self, view: &Value, ptr: &str) -> Option<String> {
        self.inner.read_only_reason(view, ptr)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(Ruled { inner: self.inner.clone(), pointers: self.pointers.clone(), rules: self.rules.clone() })
    }
}

/// Things a file doesn't hold yet and can take (an item to add): each is a value of its own in
/// the tree, numbered from 0 (see `TreeDoc::offer`).
pub trait Additions: std::fmt::Debug + Send + Sync {
    /// Is `v` right for value `n`?
    fn check(&self, n: usize, v: &Value) -> Result<(), String>;
    /// Puts the changed values into the file, which already has every other change.
    fn write(&self, file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String>;
    /// Is `other` (the file read back) what `changes` should have made of `view`?
    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool;
}

/// A format's own backend, plus things to add. Their leaves are numbered from `first`.
#[derive(Debug)]
struct Offers {
    inner: Arc<dyn Backend>,
    groups: Vec<String>,
    first: usize,
    adds: Arc<dyn Additions>,
}

impl Offers {
    /// The changes to the format's own values, and to the things to add.
    fn split(&self, changes: &[(usize, Value)]) -> (Vec<(usize, Value)>, Vec<(usize, Value)>) {
        let (own, new): (Vec<_>, Vec<_>) = changes.iter().cloned().partition(|c| c.0 < self.first);
        (own, new.into_iter().map(|(l, v)| (l - self.first, v)).collect())
    }
}

impl Backend for Offers {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let (own, new) = self.split(changes);
        let file = self.inner.write(view, &own)?;
        if new.is_empty() { Ok(file) } else { self.adds.write(file, &new) }
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if leaf < self.first { self.inner.normalize(leaf, v) } else { v }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if leaf < self.first { self.inner.check(leaf, v) } else { self.adds.check(leaf - self.first, v) }
    }
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        if leaf < self.first { self.inner.check_with(leaf, v, view) } else { self.adds.check(leaf - self.first, v) }
    }
    fn refuses(&self, leaf: usize, v: &Value, view: &Value) -> Option<String> {
        (leaf < self.first).then(|| self.inner.refuses(leaf, v, view)).flatten()
    }
    fn linked(&self, leaf: usize) -> usize {
        if leaf < self.first { self.inner.linked(leaf) } else { 0 }
    }
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        if leaf < self.first { self.inner.derived(leaf, view) } else { vec![] }
    }
    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        (leaf < self.first).then(|| self.inner.choices(leaf, view)).flatten()
    }
    fn reshapes(&self, leaf: usize) -> bool {
        leaf >= self.first || self.inner.reshapes(leaf)
    }
    fn offers(&self, leaf: usize) -> bool {
        leaf < self.first && self.inner.offers(leaf)
    }
    fn no_known_limit(&self, leaf: usize) -> bool {
        leaf < self.first && self.inner.no_known_limit(leaf)
    }
    fn follows(&self, leaf: usize) -> bool {
        leaf < self.first && self.inner.follows(leaf)
    }
    fn sums_up(&self) -> bool {
        self.inner.sums_up()
    }
    fn offered(&self) -> Vec<String> {
        self.groups.clone()
    }
    fn expected(&self, view: &Value) -> Option<Value> {
        self.inner.expected(view)
    }
    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        let (own, new) = self.split(changes);
        if new.is_empty() { self.inner.agrees(view, &own, other) } else { Some(self.adds.agrees(view, &new, other)) }
    }
    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.inner.attachment()
    }
    fn read_only_reason(&self, view: &Value, ptr: &str) -> Option<String> {
        self.inner.read_only_reason(view, ptr)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(Offers { inner: self.inner.clone(), groups: self.groups.clone(), first: self.first, adds: self.adds.clone() })
    }
}

/// A value tree that copies share until one of them is changed: the first change copies the
/// tree. A document is kept three times over (as shown, as read, and as saved last), and the
/// tree of a big save is hundreds of megabytes.
#[derive(Clone, Debug, Default)]
pub struct Shared(Arc<Value>);

impl std::ops::Deref for Shared {
    type Target = Value;
    fn deref(&self) -> &Value {
        &self.0
    }
}

impl std::ops::DerefMut for Shared {
    fn deref_mut(&mut self) -> &mut Value {
        Arc::make_mut(&mut self.0)
    }
}

impl From<Value> for Shared {
    fn from(v: Value) -> Self {
        Self(Arc::new(v))
    }
}

impl std::fmt::Display for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl serde::Serialize for Shared {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl PartialEq for Shared {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl PartialEq<Value> for Shared {
    fn eq(&self, other: &Value) -> bool {
        *self.0 == *other
    }
}

#[derive(Clone, Debug)]
pub struct TreeDoc {
    /// Friendly display tree shown/edited in the UI.
    pub view: Shared,
    original: Shared,
    /// JSON pointer in `view` → leaf id. Pointers not listed here are read-only.
    pub editable: PtrMap,
    /// Short format name for the UI ("Ren'Py save", "Minecraft NBT", …).
    pub kind_name: String,
    /// Top-level sections hidden unless "Advanced" is on.
    pub advanced: Vec<String>,
    /// Something the player should know about this format (shown once on open).
    pub note: Option<String>,
    backend: Arc<dyn Backend>,
    /// Values changed as a consequence of the last `set` (pointer, before, after).
    derived_log: Vec<(String, Value, Value)>,
    /// Ranges already worked out by `range` (asking some formats is slow).
    ranges: RangeCache,
    /// Leaves shown at more than one pointer, built on the first `set` (a save can have tens
    /// of thousands of fields, too many to scan on each of a bulk edit's thousands of sets).
    aliases: AliasCache,
    /// Writing this save takes too long to try after each edit (see `fits`).
    slow: Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Debug, Default)]
struct AliasCache(std::sync::OnceLock<HashMap<usize, Vec<u32>>>);

impl Clone for AliasCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

#[derive(Debug, Default)]
struct RangeCache(std::sync::Mutex<HashMap<String, Option<(Value, Value)>>>);

impl Clone for RangeCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl TreeDoc {
    pub fn new(view: Value, editable: impl Into<PtrMap>, kind_name: impl Into<String>, backend: Box<dyn Backend>) -> Self {
        let (view, backend) = (Shared::from(view), Arc::from(backend));
        Self { original: view.clone(), view, editable: editable.into(), kind_name: kind_name.into(), advanced: vec![], note: None, backend, derived_log: vec![], ranges: RangeCache::default(), aliases: AliasCache::default(), slow: Arc::default() }
    }

    /// See `Backend::attachment`.
    pub fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.backend.attachment()
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn with_advanced(mut self, advanced: Vec<String>) -> Self {
        self.advanced = advanced;
        self
    }

    pub fn view_and_editable(&mut self) -> (&mut Value, &PtrMap) {
        (&mut self.view, &self.editable)
    }

    /// Set a value. The same underlying data can appear at several places in the view
    /// (shared objects); all of them are updated so the screen matches what's saved.
    /// Returns the old value and how many *other* places changed with it, or an
    /// error if the format can't store this value (e.g. out of range).
    pub fn set(&mut self, ptr: &str, v: Value) -> Result<Option<(Value, usize)>, String> {
        let leaf = self.editable.get(ptr).copied();
        let v = match leaf {
            Some(leaf) => {
                let v = self.backend.normalize(leaf, v);
                if let Err(e) = self.backend.check_with(leaf, &v, &self.view) {
                    // The value the file itself held can always be put back (undo, or typing it
                    // again), even when it is outside the range the format allows for edits:
                    // otherwise undo after editing such a value would leave the edit in place.
                    let as_read = self.original.pointer(ptr) == Some(&v) && self.backend.check(leaf, &v).is_err() && !self.reshaped() && self.backend.refuses(leaf, &v, &self.view).is_none();
                    if !as_read {
                        return Err(e);
                    }
                }
                v
            }
            None => v,
        };
        if leaf.is_some_and(|l| self.backend.reshapes(l)) {
            if let Ok(mut c) = self.ranges.0.lock() {
                c.clear();
            }
        }
        let Some(target) = self.view.pointer_mut(ptr) else { return Ok(None) };
        let old = std::mem::replace(target, v.clone());
        let mut aliases = 0;
        if let Some(leaf) = leaf {
            let editable = &self.editable;
            let shared = self.aliases.0.get_or_init(|| {
                // Most leaves are shown once: find the repeated ones before listing any.
                let (mut seen, mut twice) = (HashSet::new(), HashMap::new());
                for (_, l) in editable.nodes() {
                    if !seen.insert(l) {
                        twice.insert(l, vec![]);
                    }
                }
                drop(seen);
                if !twice.is_empty() {
                    for (n, l) in editable.nodes() {
                        if let Some(ns) = twice.get_mut(&l) {
                            ns.push(n);
                        }
                    }
                }
                twice
            });
            for &n in shared.get(&leaf).into_iter().flatten() {
                let p = self.editable.ptr(n);
                if p != ptr {
                    if let Some(t) = self.view.pointer_mut(&p) {
                        *t = v.clone();
                        aliases += 1;
                    }
                }
            }
        }
        self.derived_log.clear();
        if let Some(leaf) = leaf {
            for (p, nv) in self.backend.derived(leaf, &self.view) {
                // The edited value itself can be adjusted too (e.g. a bag item moving up
                // to the first free slot); `set` callers read the stored value back.
                if p == ptr {
                    if let Some(t) = self.view.pointer_mut(&p) {
                        *t = nv;
                    }
                    continue;
                }
                if let Some(t) = self.view.pointer_mut(&p) {
                    if *t != nv {
                        let before = std::mem::replace(t, nv.clone());
                        self.derived_log.push((p, before, nv));
                    }
                }
            }
        }
        Ok(Some((old, aliases)))
    }

    /// Can the save be written with the edits so far? A bag can be full, or two values not go
    /// together, which only shows in writing it. `Ok` as well when finding out takes too long to
    /// do after every edit (unless `always`): saving checks it again.
    pub fn fits(&self, always: bool) -> Result<(), String> {
        use std::sync::atomic::Ordering::Relaxed;
        if !always && self.slow.load(Relaxed) {
            return Ok(());
        }
        #[cfg(not(target_arch = "wasm32"))]
        let began = std::time::Instant::now();
        let out = self.backend.write(&self.view, &self.changes());
        #[cfg(not(target_arch = "wasm32"))]
        let slow = began.elapsed().as_millis() > 60;
        // The browser has no such clock.
        #[cfg(target_arch = "wasm32")]
        let slow = out.as_ref().is_ok_and(|b| b.len() > 2 << 20);
        self.slow.store(slow, Relaxed);
        out.map(drop)
    }

    /// Did writing it take too long to do after every edit?
    pub fn slow_to_write(&self) -> bool {
        self.slow.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Set a value exactly, without working out consequences (used by undo/redo).
    pub fn set_plain(&mut self, ptr: &str, v: Value) {
        if let Some(t) = self.view.pointer_mut(ptr) {
            *t = v;
        }
    }

    /// Holds the whole numbers at `pointers` to `lo..=hi`, on top of what the format allows.
    pub fn limit(&mut self, pointers: &[String], lo: i64, hi: i64) {
        let leaves = pointers.iter().filter_map(|p| self.editable.get(p).copied()).collect();
        self.backend = Arc::new(Limited { inner: self.backend.clone(), leaves, lo, hi, extra: None });
        self.ranges = Default::default();
    }

    /// Makes the shown whole number at `target` follow the editable number at `source`
    /// through `rule`, so the screen matches what the saved file will read back as.
    pub fn follow(&mut self, source: &str, target: &str, rule: fn(i64) -> i64) {
        let Some(&leaf) = self.editable.get(source) else { return };
        self.backend = Arc::new(Follows { inner: self.backend.clone(), leaf, source: source.into(), target: target.into(), rule });
    }

    /// Links values that belong together: `rules` can refuse an edit or change other values
    /// along with it.
    pub fn rule(&mut self, rules: Arc<dyn Rules>) {
        let pointers = Arc::new(self.editable.iter().map(|(p, l)| (l, p)).collect());
        self.backend = Arc::new(Ruled { inner: self.backend.clone(), pointers, rules });
    }

    /// Adds top-level `groups` of things the file can take. `pointers` lists their values in the
    /// order `adds` numbers them.
    pub fn offer(&mut self, groups: Map<String, Value>, pointers: Vec<String>, adds: Arc<dyn Additions>) {
        let first = self.editable.nodes().map(|(_, l)| l + 1).max().unwrap_or(0);
        let names = groups.keys().cloned().collect();
        if let Value::Object(m) = &mut *self.view {
            m.extend(groups);
        }
        self.original = self.view.clone();
        for (i, p) in pointers.into_iter().enumerate() {
            self.editable.insert(p, first + i);
        }
        self.backend = Arc::new(Offers { inner: self.backend.clone(), groups: names, first, adds });
        self.aliases = Default::default();
        self.ranges = Default::default();
    }

    /// Hands `extra` to the game screen as `attachment()` (data it draws from that isn't in
    /// the value tree, such as a header's text bytes). Writing is unchanged.
    pub fn attach(&mut self, extra: Arc<dyn std::any::Any + Send + Sync>) {
        self.backend = Arc::new(Limited { inner: self.backend.clone(), leaves: Default::default(), lo: 0, hi: 0, extra: Some(extra) });
    }

    /// The values that changed along with the last `set`, as (pointer, before, after).
    pub fn take_derived(&mut self) -> Vec<(String, Value, Value)> {
        std::mem::take(&mut self.derived_log)
    }

    /// Would this value be taken?
    pub fn check(&self, ptr: &str, v: &Value) -> Result<(), String> {
        self.editable.get(ptr).map_or(Ok(()), |&leaf| self.backend.check_with(leaf, v, &self.view))
    }

    /// Allowed values for a field shown as a drop-down, if it has a fixed list.
    pub fn choices(&self, ptr: &str) -> Option<Arc<Vec<String>>> {
        let leaf = *self.editable.get(ptr)?;
        self.backend.choices(leaf, &self.view)
    }

    /// The smallest and largest value this number field accepts, found by asking the format
    /// to check values far outside any range (formats report "this must be a number from A to B").
    /// `None` when the field is unbounded, not a number, or the format gives no range.
    pub fn range(&self, ptr: &str) -> Option<(Value, Value)> {
        if let Some(hit) = self.ranges.0.lock().ok().and_then(|c| c.get(ptr).cloned()) {
            return hit;
        }
        let found = self.probe_range(ptr);
        if let Ok(mut c) = self.ranges.0.lock() {
            c.insert(ptr.to_string(), found.clone());
        }
        found
    }

    /// Is the highest number the game allows at `ptr` unknown?
    pub fn no_known_limit(&self, ptr: &str) -> bool {
        self.editable.get(ptr).is_some_and(|&leaf| self.backend.no_known_limit(leaf))
    }

    fn probe_range(&self, ptr: &str) -> Option<(Value, Value)> {
        let leaf = *self.editable.get(ptr)?;
        let cur = self.view.pointer(ptr)?;
        let Value::Number(n) = cur else { return None };
        let whole = n.as_i64().is_some() || n.as_u64().is_some();
        let probes: [Value; 2] = if whole { [Value::from(i64::MAX), Value::from(i64::MIN)] } else { [num(1e300), num(-1e300)] };
        let err = probes.iter().find_map(|p| self.backend.check(leaf, p).err())?;
        let (lo, hi) = parse_between(&err, whole)?;
        // Trust the message only when the format really accepts both ends.
        (self.backend.check(leaf, &lo).is_ok() && self.backend.check(leaf, &hi).is_ok()).then_some((lo, hi))
    }

    /// Why this value can't be edited, as specifically as is known.
    pub fn read_only_reason(&self, ptr: &str) -> String {
        if self.editable.contains_key(ptr) {
            return String::new();
        }
        if let Some(r) = self.backend.read_only_reason(&self.view, ptr) {
            return r;
        }
        read_only_reason_for_key(ptr, &self.kind_name)
    }

    #[cfg(test)]
    pub fn linked_count(&self, ptr: &str) -> usize {
        self.editable.get(ptr).map_or(0, |&l| self.backend.linked(l))
    }

    /// Can the value at `ptr` change the file's layout (a list that takes or loses entries)?
    pub fn reshapes(&self, ptr: &str) -> bool {
        self.editable.get(ptr).is_some_and(|&leaf| self.backend.reshapes(leaf))
    }

    /// Has an edit that changes the file's layout been made?
    pub fn reshaped(&self) -> bool {
        match self.changed_pointers() {
            Some(changed) => changed.iter().any(|ptr| self.reshapes(ptr)),
            None => self.editable.nodes().any(|(n, leaf)| self.backend.reshapes(leaf) && self.editable.look_up(&self.view, n) != self.editable.look_up(&self.original, n)),
        }
    }

    /// Every pointer that exists in both the view and the original with a different value,
    /// found by walking the two trees together (equal subtrees are skipped in one comparison)
    /// instead of looking each editable pointer up from the root, which cost minutes on a
    /// file with millions of values. None when the two trees differ in kind at some node
    /// (an object where the other has a list), which the caller handles by the slow way.
    fn changed_pointers(&self) -> Option<Vec<String>> {
        fn walk(cur: &Value, orig: &Value, ptr: &mut String, out: &mut Vec<String>) -> bool {
            if cur == orig {
                return true;
            }
            out.push(ptr.clone());
            let at = ptr.len();
            match (cur, orig) {
                (Value::Object(a), Value::Object(b)) => {
                    for (k, v) in a {
                        let Some(o) = b.get(k) else { continue };
                        ptr.push('/');
                        ptr.push_str(&esc(k));
                        let ok = walk(v, o, ptr, out);
                        ptr.truncate(at);
                        if !ok {
                            return false;
                        }
                    }
                    true
                }
                (Value::Array(a), Value::Array(b)) => {
                    for (i, (v, o)) in a.iter().zip(b).enumerate() {
                        ptr.push('/');
                        ptr.push_str(&i.to_string());
                        let ok = walk(v, o, ptr, out);
                        ptr.truncate(at);
                        if !ok {
                            return false;
                        }
                    }
                    true
                }
                (Value::Object(_), Value::Array(_)) | (Value::Array(_), Value::Object(_)) => false,
                _ => true,
            }
        }
        if Arc::ptr_eq(&self.view.0, &self.original.0) {
            return Some(vec![]);
        }
        let mut out = Vec::new();
        walk(&self.view, &self.original, &mut String::new(), &mut out).then_some(out)
    }

    /// Can this be compared with the file read back by its editable values alone?
    pub fn compared_by_values(&self) -> bool {
        self.backend.sums_up() || self.reshaped()
    }

    /// After a layout-changing save: every ordinary value that `other` (the file read back)
    /// still has must be what was edited here.
    pub fn agrees_with(&self, other: &TreeDoc) -> bool {
        if self.kind_name != other.kind_name {
            return false;
        }
        let changes = self.changes();
        self.backend.agrees(&self.view, &changes, &other.view).unwrap_or_else(|| {
            let all_there = changes.iter().all(|&(l, _)| !self.backend.reshapes(l) || self.backend.offers(l));
            let expected = self.backend.expected(&self.view);
            let want: &Value = expected.as_ref().unwrap_or(&self.view);
            self.editable.nodes().all(|(n, leaf)| {
                self.backend.reshapes(leaf) && !self.backend.offers(leaf)
                    || self.backend.follows(leaf) && self.editable.look_up(&self.view, n) == self.editable.look_up(&self.original, n)
                    || self.editable.look_up(&other.view, n).map_or(!all_there, |v| self.editable.look_up(want, n).is_some_and(|w| same_number(v, w)))
            })
        })
    }

    /// Is the list of what could be added all that differs in `other` (the file read back), with
    /// nothing picked from it here?
    pub fn differs_in_offers(&self, other: &TreeDoc) -> bool {
        let groups = [self.backend.offered(), other.backend.offered()].concat();
        let offered = |k: &String| groups.contains(k);
        let (Value::Object(view), Value::Object(original), Value::Object(read)) = (&*self.view, &*self.original, &*other.view) else { return false };
        let kept = |m: &Map<String, Value>| m.keys().filter(|k| !offered(k)).count();
        self.kind_name == other.kind_name
            && view.len() == original.len()
            && kept(view) == kept(read)
            && view.iter().all(|(k, v)| if offered(k) { original.get(k) == Some(v) } else { read.get(k).is_some_and(|r| same_json(v, r)) })
    }

    /// Many screens list only what the save has some of, so a count set to 0 (or a text left
    /// empty) is off the list when the file is read back. Is that the only way `other` (the file read back) differs from here?
    pub fn emptied_in(&self, other: &TreeDoc) -> bool {
        fn is_zero(v: &Value) -> bool {
            v.as_f64() == Some(0.0)
        }
        // A count that was edited to 0, a list of only those and of ones that were 0 already, or
        // the row of one such item, where the rest is what the screen says about it: was anything
        // emptied here? `None` when something else would be gone, which was lost.
        fn emptied(t: &TreeDoc, ptr: &str, cur: &Value, orig: Option<&Value>) -> Option<bool> {
            match (cur, orig) {
                (Value::Object(c), Some(Value::Object(o))) => {
                    let mut any = false;
                    for (k, v) in c {
                        any |= emptied(t, &format!("{ptr}/{}", esc(k)), v, o.get(k))?;
                    }
                    Some(any)
                }
                (Value::String(c), Some(Value::String(o))) if c.is_empty() && !o.is_empty() => Some(true),
                (c, Some(o)) if is_zero(c) && o.is_number() => Some(!is_zero(o)),
                (c, Some(o)) => (!c.is_array() && c == o && !t.editable.contains_key(ptr)).then_some(false),
                _ => None,
            }
        }
        fn same(t: &TreeDoc, ptr: &str, cur: &Value, orig: Option<&Value>, read: &Value) -> bool {
            match (cur, read) {
                _ if cur == read => true,
                (Value::Object(c), Value::Object(r)) => {
                    let o = orig.and_then(Value::as_object);
                    r.keys().all(|k| c.contains_key(k))
                        && c.iter().all(|(k, v)| {
                            let was = o.and_then(|o| o.get(k));
                            let p = format!("{ptr}/{}", esc(k));
                            r.get(k).map_or_else(|| emptied(t, &p, v, was) == Some(true), |r| same(t, &p, v, was, r))
                        })
                }
                (Value::Array(c), Value::Array(r)) => {
                    let o = orig.and_then(Value::as_array);
                    c.len() == r.len() && c.iter().zip(r).enumerate().all(|(i, (v, r))| same(t, &format!("{ptr}/{i}"), v, o.and_then(|o| o.get(i)), r))
                }
                _ => false,
            }
        }
        self.kind_name == other.kind_name && same(self, "", &self.view, Some(&self.original), &other.view)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        self.backend.write(&self.view, &self.changes())
    }

    /// The leaves that differ from the file, with their new values.
    fn changes(&self) -> Vec<(usize, Value)> {
        let mut seen = HashSet::new();
        let mut changes: Vec<(usize, Value)> = Vec::new();
        match self.changed_pointers() {
            Some(changed) => {
                for ptr in &changed {
                    let Some(&leaf) = self.editable.get(ptr) else { continue };
                    if let Some(cur) = self.view.pointer(ptr) {
                        if seen.insert(leaf) {
                            changes.push((leaf, cur.clone()));
                        }
                    }
                }
            }
            None => {
                for (n, leaf) in self.editable.nodes() {
                    let (Some(cur), Some(orig)) = (self.editable.look_up(&self.view, n), self.editable.look_up(&self.original, n)) else { continue };
                    if cur != orig && seen.insert(leaf) {
                        changes.push((leaf, cur.clone()));
                    }
                }
            }
        }
        changes.sort_by_key(|(l, _)| *l);
        changes
    }
}

// ----------------------------------------------------------------- view helpers

pub fn esc(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

pub fn child(ptr: &str, key: &str) -> String {
    format!("{ptr}/{}", esc(key))
}

/// Insert under a key that isn't taken yet ("name", "name (2)", …); returns the key used.
pub fn insert_unique(map: &mut Map<String, Value>, key: &str, v: Value) -> String {
    let k = unique_key(map, key);
    map.insert(k.clone(), v);
    k
}

/// The key `insert_unique` would choose, without inserting. The first few numbers are tried
/// in turn; a name that repeats thousands of times (a damaged or huge file) is found by
/// doubling and halving, so reading n repeats costs n lookups in all, not n squared.
pub fn unique_key(map: &Map<String, Value>, key: &str) -> String {
    let name = |n: usize| format!("{key} ({n})");
    if !map.contains_key(key) {
        return key.to_string();
    }
    for n in 2..=33 {
        let k = name(n);
        if !map.contains_key(&k) {
            return k;
        }
    }
    let (mut taken, mut free) = (33usize, 64usize);
    while map.contains_key(&name(free)) {
        taken = free;
        free = free.saturating_mul(2);
    }
    while free - taken > 1 {
        let mid = taken + (free - taken) / 2;
        if map.contains_key(&name(mid)) {
            taken = mid;
        } else {
            free = mid;
        }
    }
    name(free)
}

/// Text from text formats (XML, INI) shown with a useful editor: plain whole numbers,
/// simple decimals and true/false get number/switch editors; anything else stays text
/// so it's written back exactly as typed.
pub fn text_to_value(s: &str) -> Value {
    let t = s;
    match t {
        "true" | "True" | "TRUE" => return Value::Bool(true),
        "false" | "False" | "FALSE" => return Value::Bool(false),
        _ => {}
    }
    let digits = t.strip_prefix('-').unwrap_or(t);
    let plain_int = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && (digits == "0" || !digits.starts_with('0')) && t != "-0";
    if plain_int {
        if let Ok(i) = t.parse::<i64>() {
            return Value::from(i);
        }
    }
    if let Some((a, b)) = digits.split_once('.') {
        let ok = !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) && (a == "0" || !a.starts_with('0'));
        if ok {
            if let Ok(n) = serde_json::from_str::<Number>(t) {
                return Value::Number(n);
            }
        }
    }
    if scientific(digits) {
        if let Some(f) = t.parse::<f64>().ok().filter(|f| f.is_finite()) {
            return plain_decimal(Value::from(f));
        }
    }
    Value::String(t.to_string())
}

/// Whether this is how older Windows games write a large number: `3.803167e+007`, always with
/// three digits behind the sign (shorter ones could be part of an id).
fn scientific(digits: &str) -> bool {
    let Some((number, power)) = digits.split_once('e') else { return false };
    let Some((whole, part)) = number.split_once('.') else { return false };
    let all = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    whole.len() == 1 && all(whole) && all(part) && power.len() == 4 && power.starts_with(['+', '-']) && all(&power[1..])
}

/// A number written out in full ("300000.0", not "3e5"), the way it reads back from a text
/// format: `text_to_value` keeps most texts with an exponent as text. Other values pass through.
pub fn plain_decimal(v: Value) -> Value {
    let Value::Number(n) = &v else { return v };
    if !n.to_string().contains(['e', 'E']) {
        return v;
    }
    let Some(f) = n.as_f64().filter(|f| f.is_finite()) else { return v };
    let mut t = format!("{f}");
    if !t.contains('.') {
        t.push_str(".0");
    }
    serde_json::from_str::<Number>(&t).map_or(v, Value::Number)
}

/// Format an edited value back as text, matching the original's true/false style.
pub fn value_to_text(orig: &str, v: &Value) -> String {
    match v {
        Value::Bool(b) => {
            let s = if *b { "true" } else { "false" };
            if orig.chars().all(|c| c.is_ascii_uppercase()) && !orig.is_empty() {
                s.to_uppercase()
            } else if orig.starts_with(|c: char| c.is_ascii_uppercase()) {
                let mut c = s.chars();
                c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
            } else {
                s.to_string()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// "this must be a number from 0 to 255" (also "must be between 0 and 255") → (0, 255).
pub fn parse_between(msg: &str, whole: bool) -> Option<(Value, Value)> {
    let conv = |t: &str| -> Option<Value> {
        if whole {
            t.parse::<i64>().ok().map(Value::from).or_else(|| t.parse::<u64>().ok().map(Value::from))
        } else {
            t.parse::<f64>().ok().map(num)
        }
    };
    let ends = |lo: &str, hi: &str| {
        let (lo, hi) = (conv(lo)?, conv(hi)?);
        (lo.as_f64()? <= hi.as_f64()?).then_some((lo, hi))
    };
    if let Some((lo, hi)) = crate::problem::range(msg) {
        return ends(&lo.replace(',', ""), &hi.replace(',', ""));
    }
    let lower = msg.to_lowercase();
    let rest: Vec<char> = lower[lower.find("between")? + "between".len()..].chars().collect();
    // Numeric tokens with the text before each.
    let mut toks: Vec<(String, String)> = Vec::new();
    let (mut i, mut gap) = (0, String::new());
    while i < rest.len() && toks.len() < 2 {
        let c = rest[i];
        let neg = c == '-' && rest.get(i + 1).is_some_and(|d| d.is_ascii_digit()) && (i == 0 || rest[i - 1].is_whitespace());
        if c.is_ascii_digit() || neg {
            let mut t = String::from(c);
            i += 1;
            while i < rest.len() && (rest[i].is_ascii_digit() || (rest[i] == ',' && rest.get(i + 1).is_some_and(|d| d.is_ascii_digit())) || (rest[i] == '.' && rest.get(i + 1).is_some_and(|d| d.is_ascii_digit()) && !t.contains('.'))) {
                t.push(rest[i]);
                i += 1;
            }
            toks.push((gap.trim().to_string(), t.replace(',', "")));
            gap.clear();
        } else {
            gap.push(c);
            i += 1;
        }
    }
    if toks.len() != 2 || !matches!(toks[1].0.as_str(), "and" | "to" | "-" | "\u{2013}") {
        return None;
    }
    ends(&toks[0].1, &toks[1].1)
}

/// A best-effort explanation for a value the editor won't change, from its name.
fn read_only_reason_for_key(ptr: &str, kind: &str) -> String {
    let key = ptr.rsplit('/').next().unwrap_or("").to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| key.contains(w));
    let why = if has(&["checksum", "crc", "hash", "signature", "digest", "md5", "sha1", "sha256"]) {
        crate::i18n::tr("Read-only: this looks like a checksum or signature. The editor recalculates it when you save, so it can't be typed in")
    } else if has(&["magic", "header", "version", "format"]) {
        crate::i18n::tr("Read-only: this looks like part of the file's header. Changing it could make the game refuse the save")
    } else if has(&["size", "length", "len", "count", "offset", "pointer", "ptr", "index", "num_"]) {
        crate::i18n::tr("Read-only: this looks like a size, count or position the file uses to find its other data. It follows from the rest of the save and is kept in step automatically")
    } else if has(&["time", "date", "stamp", "playtime", "play_time"]) {
        crate::i18n::tr("Read-only: this looks like a timestamp or play-time counter the game manages itself")
    } else {
        ""
    };
    if why.is_empty() {
        crate::i18n::trf("Read-only: this {0} value isn't stored in a form the editor can safely rewrite", &[&kind])
    } else {
        why.to_string()
    }
}

/// Integer value of a JSON value if it's a whole number that fits in `min..=max`.
pub fn int_in(v: &Value, min: i128, max: i128, what: &str) -> Result<i128, String> {
    // "This number" adds nothing to what is said of it; "Level" does.
    let said = |why: String| if what.get(..4).is_some_and(|w| w.eq_ignore_ascii_case("this")) { why } else { format!("{what}: {why}") };
    let n = match v {
        Value::Number(n) => n.as_i64().map(i128::from).or_else(|| n.as_u64().map(i128::from)),
        Value::Bool(b) => Some(i128::from(*b)),
        _ => None,
    }
    .ok_or_else(|| said(problem!(Whole).into()))?;
    if n < min || n > max {
        return Err(said(format!("this must be a whole number from {min} to {max}")));
    }
    Ok(n)
}

/// A 32-bit float shown with the shortest digits that read back as the same float
/// (0.1, not 0.10000000149011612).
pub fn f32_value(f: f32) -> Value {
    format!("{f}").parse::<f64>().ok().map_or_else(|| num(f as f64), num)
}

/// Round a number to what a 32-bit float field stores (and show it the way such a
/// field is shown when the file is opened); other values pass through.
pub fn round_f32(v: Value) -> Value {
    match v.as_f64() {
        Some(f) if f.is_finite() => f32_value(f as f32),
        _ => v,
    }
}

pub fn num(f: f64) -> Value {
    Number::from_f64(f).map(Value::Number).unwrap_or_else(|| Value::String(f.to_string()))
}

/// A byte-range patcher: collect (start, end, replacement) and apply them in one pass.
#[derive(Default)]
pub struct Patches(Vec<(usize, usize, Vec<u8>)>);

impl Patches {
    pub fn add(&mut self, start: usize, end: usize, bytes: Vec<u8>) {
        self.0.push((start, end, bytes));
    }
    /// Add another set of edits after these (at an equal start, these come first).
    pub fn append(&mut self, other: Patches) {
        self.0.extend(other.0);
    }
    pub fn apply(mut self, raw: &[u8]) -> Result<Vec<u8>, String> {
        self.0.sort_by_key(|p| p.0);
        let mut out = Vec::with_capacity(raw.len() + 64);
        let mut pos = 0;
        for (s, e, b) in self.0 {
            if s < pos || e < s || e > raw.len() {
                return Err(problem!(Repack, "overlapping edits").into());
            }
            out.extend_from_slice(&raw[pos..s]);
            out.extend_from_slice(&b);
            pos = e;
        }
        out.extend_from_slice(&raw[pos..]);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only what was set to 0 may be missing from the file read back.
    #[test]
    fn an_emptied_entry_may_go_but_nothing_else() {
        use crate::fmt::fields::{Builder, Checksum, Kind};
        let doc = |d: &[u8], shown: &[usize]| {
            let mut b = Builder::new(d);
            b.field(&["Turn"], 0, Kind::U8);
            for &i in shown {
                let row = format!("Item {i}");
                b.info(&["Items", &row, "Name"], "Gem");
                b.field(&["Items", &row, "Count"], i, Kind::U8);
            }
            b.finish("test", Checksum::None)
        };
        let mut edited = doc(&[7, 5, 9], &[1, 2]);
        edited.set("/Items/Item 1/Count", 0.into()).unwrap();
        assert!(edited.emptied_in(&doc(&[7, 0, 9], &[2])));
        assert!(!edited.emptied_in(&doc(&[7, 0, 8], &[2])), "another count differs");
        assert!(!edited.emptied_in(&doc(&[7, 0, 9], &[1])), "another item is gone");
        assert!(!edited.emptied_in(&doc(&[7, 0, 9], &[])), "every item is gone");
        edited.set("/Items/Item 2/Count", 0.into()).unwrap();
        assert!(edited.emptied_in(&doc(&[7, 0, 0], &[])));
    }

    /// Every number a text format stores reads back as the same number.
    #[test]
    fn plain_decimals_read_back_from_text() {
        for f in [3e38, -3.5e38, 1e300, 1.5e-7, 5e-324, f64::MAX, 0.1, 1e16, 2.0, -0.0] {
            let v = plain_decimal(num(f));
            assert_eq!(v.as_f64(), Some(f));
            assert_eq!(text_to_value(&value_to_text("0.5", &v)), v, "{f}");
        }
        assert_eq!(plain_decimal(Value::from(12)), Value::from(12));
        assert_eq!(plain_decimal("1e5".into()), Value::from("1e5"));
    }

    #[test]
    fn changed_pointers_are_what_a_lookup_of_every_pointer_finds() {
        use serde_json::json;
        let a = json!({"A": {"x": 1, "y/z": [1, 2, {"q": "a"}]}, "B": [10, 20], "C": "k"});
        let mut b = a.clone();
        b["A"]["y/z"][2]["q"] = json!("b");
        b["B"][1] = json!(21);
        b["C"] = json!("k");
        let mut doc = crate::fmt::xml::parse("<a><b>1</b></a>").unwrap();
        doc.view = b.clone().into();
        doc.original = a.clone().into();
        let mut got = doc.changed_pointers().expect("same shapes");
        got.sort();
        let mut want = vec!["", "/A", "/A/y~1z", "/A/y~1z/2", "/A/y~1z/2/q", "/B", "/B/1"];
        want.sort();
        assert_eq!(got, want);
        for p in &got {
            assert_ne!(doc.view.pointer(p), doc.original.pointer(p), "{p}");
        }
        // A list where the original had a group: the caller falls back to looking each pointer up.
        doc.view = json!({"A": [1]}).into();
        doc.original = json!({"A": {"0": 1}}).into();
        assert!(doc.changed_pointers().is_none());
    }

    #[test]
    fn a_name_repeated_many_times_gets_numbered_quickly() {
        let mut m = Map::new();
        let t = std::time::Instant::now();
        let mut first = vec![];
        for i in 0..100_000 {
            let k = insert_unique(&mut m, "Name", Value::from(i));
            if i < 4 {
                first.push(k);
            }
        }
        assert_eq!(first, ["Name", "Name (2)", "Name (3)", "Name (4)"]);
        assert_eq!(m.len(), 100_000);
        assert!(t.elapsed().as_secs() < 20, "took {:?}", t.elapsed());
        // A taken number in the middle is skipped, and the result is never an existing key.
        let mut m = Map::new();
        for n in [2, 3, 70, 71] {
            m.insert(format!("k ({n})"), Value::Null);
        }
        m.insert("k".into(), Value::Null);
        let k = unique_key(&m, "k");
        assert!(!m.contains_key(&k));
    }

    #[test]
    fn text_values() {
        assert_eq!(text_to_value("1500"), Value::from(1500));
        assert_eq!(text_to_value("-7"), Value::from(-7));
        assert_eq!(text_to_value("007"), Value::from("007"), "leading zeros stay text");
        assert_eq!(text_to_value("1e5"), Value::from("1e5"));
        assert_eq!(text_to_value("3.803167e+007"), text_to_value("38031670.0"), "large numbers of older games");
        assert_eq!(text_to_value("1.0e+999"), Value::from("1.0e+999"));
        assert_eq!(text_to_value("3.8e07"), Value::from("3.8e07"));
        assert!(text_to_value("2.50").is_number());
        assert_eq!(text_to_value("True"), Value::Bool(true));
        assert_eq!(value_to_text("True", &Value::Bool(false)), "False");
        assert_eq!(value_to_text("TRUE", &Value::Bool(false)), "FALSE");
        assert_eq!(value_to_text("true", &Value::Bool(false)), "false");
    }

    #[derive(Debug, Clone)]
    struct Capped;
    impl Backend for Capped {
        fn write(&self, _view: &Value, _changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
            Ok(vec![])
        }
        fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
            match leaf {
                0 => int_in(v, 0, 99, "Level").map(|_| ()),
                1 => Ok(()),
                _ => Err("nope".into()),
            }
        }
        fn read_only_reason(&self, _view: &Value, ptr: &str) -> Option<String> {
            (ptr == "/special").then(|| "Derived from the level".to_string())
        }
        fn clone_box(&self) -> Box<dyn Backend> {
            Box::new(self.clone())
        }
    }

    #[test]
    fn field_ranges_are_found_by_probing() {
        crate::i18n::set(Some("en"));
        let view = serde_json::json!({"level": 5, "gold": 7, "name": "x", "special": 3, "crc32": 1});
        let editable: HashMap<String, usize> = [("/level".to_string(), 0), ("/gold".to_string(), 1), ("/name".to_string(), 2)].into();
        let doc = TreeDoc::new(view, editable, "Test", Box::new(Capped));
        assert_eq!(doc.range("/level"), Some((Value::from(0), Value::from(99))));
        assert_eq!(doc.range("/level"), Some((Value::from(0), Value::from(99))), "cached answer is the same");
        assert_eq!(doc.range("/gold"), None, "an unbounded field has no range");
        assert_eq!(doc.range("/name"), None, "text has no range");
        assert_eq!(doc.range("/nothing"), None);
        assert_eq!(doc.read_only_reason("/special"), "Derived from the level");
        // (compared with each other, not with English text: another test may have a different language on)
        assert!(!doc.read_only_reason("/other").is_empty());
        assert_ne!(doc.read_only_reason("/crc32"), doc.read_only_reason("/other"));
        assert_eq!(doc.read_only_reason("/level"), "");
    }

    #[test]
    fn an_empty_slot_takes_no_count() {
        let slots = ItemFirst { item: |p| Some(format!("{}Item", p.strip_suffix("Count")?)), empty: "-" };
        let view = serde_json::json!({"1": {"Item": "-", "Count": 0}, "2": {"Item": "Herb", "Count": 1}});
        assert!(slots.check("/1/Count", &5.into(), &view).is_err());
        assert!(slots.check("/1/Count", &0.into(), &view).is_ok());
        assert!(slots.check("/2/Count", &5.into(), &view).is_ok());
        assert!(slots.check("/1/Item", &"Herb".into(), &view).is_ok());
    }

    #[test]
    fn ranges_parse_from_messages() {
        assert_eq!(parse_between("this must be a number from 0 to 255", true), Some((Value::from(0), Value::from(255))));
        assert_eq!(parse_between("Level: this must be a whole number from -1 to 8,388,608.", true), Some((Value::from(-1), Value::from(8388608))));
        assert_eq!(parse_between("must be between 0 and 255", true), Some((Value::from(0), Value::from(255))));
        assert_eq!(parse_between("Must be a whole number between 0 and 8,388,608", true), Some((Value::from(0), Value::from(8388608))));
        assert_eq!(parse_between("HP must be between -5 and 5", true), Some((Value::from(-5), Value::from(5))));
        assert_eq!(parse_between("temperature must be between absolute zero and 9,999 K", false), None);
        assert_eq!(parse_between("unexpected data between the save's blocks", true), None);
        assert_eq!(parse_between("must be between 0.5 and 2.5", false), Some((num(0.5), num(2.5))));
    }

    #[test]
    fn patches_apply() {
        let mut p = Patches::default();
        p.add(6, 11, b"there".to_vec());
        p.add(0, 5, b"Hi".to_vec());
        assert_eq!(p.apply(b"hello world!").unwrap(), b"Hi there!");
    }
}
