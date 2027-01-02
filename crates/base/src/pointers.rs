//! JSON pointers of a whole document, each with a number, in little memory.
//!
//! A big save has millions of values, and a map keyed by their pointers as text repeats every
//! container's path once per value: hundreds of megabytes. Here a pointer is a chain of steps,
//! each kept once however many values are below it, and each key's text is kept once however
//! often it occurs.

use hashbrown::HashTable;
use std::hash::BuildHasher;
use std::sync::Arc;

/// Pointer (`/player/items/0/count`) → number. Cloning it costs nothing until one of the
/// copies is changed. Pointers are listed in the order their steps were first added.
#[derive(Clone)]
pub struct PtrMap(Arc<Inner>);

/// The empty pointer: the document itself.
pub const ROOT: u32 = 0;

/// The value of a step that is only on the way to others.
const NOTHING: usize = usize::MAX;

/// A list position is written as its number with this bit set, any other key as its place in `Keys`.
const INDEX: u32 = 1 << 31;

#[derive(Clone)]
struct Node {
    parent: u32,
    key: u32,
    value: usize,
}

#[derive(Clone)]
struct Inner {
    nodes: Vec<Node>,
    by_step: HashTable<u32>,
    keys: Keys,
    len: usize,
    seed: std::hash::RandomState,
    /// See `PtrMap::keys`.
    #[cfg(any(test, feature = "testing"))]
    listed: std::sync::OnceLock<Vec<String>>,
}

/// The distinct keys, as they are written in a pointer (escaped), one after another.
#[derive(Clone, Default)]
struct Keys {
    text: String,
    ends: Vec<usize>,
    by_text: HashTable<u32>,
}

impl Keys {
    fn get(&self, i: u32) -> &str {
        let i = i as usize;
        &self.text[if i == 0 { 0 } else { self.ends[i - 1] }..self.ends[i]]
    }
}

/// `INDEX | n` for a list position written the usual way ("0", "17"; not "007").
fn as_index(step: &str) -> Option<u32> {
    let b = step.as_bytes();
    let usual = !b.is_empty() && b.len() <= 9 && b.iter().all(u8::is_ascii_digit) && (b[0] != b'0' || b.len() == 1);
    usual.then(|| INDEX | b.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0')))
}

impl Inner {
    fn step_hash(&self, parent: u32, key: u32) -> u64 {
        self.seed.hash_one((u64::from(parent) << 32) | u64::from(key))
    }

    fn key(&self, step: &str) -> Option<u32> {
        as_index(step).or_else(|| self.keys.by_text.find(self.seed.hash_one(step), |&k| self.keys.get(k) == step).copied())
    }

    fn key_or_add(&mut self, step: &str) -> u32 {
        if let Some(k) = self.key(step) {
            return k;
        }
        let Keys { text, ends, by_text } = &mut self.keys;
        let k = ends.len() as u32;
        assert!(k < INDEX, "too many keys");
        text.push_str(step);
        ends.push(text.len());
        let (seed, keys) = (&self.seed, (&*text, &*ends));
        let at = |i: u32| &keys.0[if i == 0 { 0 } else { keys.1[i as usize - 1] }..keys.1[i as usize]];
        by_text.insert_unique(seed.hash_one(step), k, |&i| seed.hash_one(at(i)));
        k
    }

    fn step(&self, parent: u32, key: u32) -> Option<u32> {
        let is = |&n: &u32| self.nodes[n as usize].parent == parent && self.nodes[n as usize].key == key;
        self.by_step.find(self.step_hash(parent, key), is).copied()
    }

    fn step_or_add(&mut self, parent: u32, key: u32) -> u32 {
        if let Some(n) = self.step(parent, key) {
            return n;
        }
        let n = u32::try_from(self.nodes.len()).expect("too many values");
        self.nodes.push(Node { parent, key, value: NOTHING });
        let hash = self.step_hash(parent, key);
        let (nodes, seed) = (&self.nodes, &self.seed);
        self.by_step.insert_unique(hash, n, |&i| {
            let node = &nodes[i as usize];
            seed.hash_one((u64::from(node.parent) << 32) | u64::from(node.key))
        });
        n
    }

    fn find(&self, ptr: &str) -> Option<u32> {
        if ptr.is_empty() {
            return Some(ROOT);
        }
        ptr.strip_prefix('/')?.split('/').try_fold(ROOT, |at, step| self.step(at, self.key(step)?))
    }

    fn put(&mut self, node: u32, value: usize) -> Option<usize> {
        #[cfg(any(test, feature = "testing"))]
        self.listed.take();
        let old = std::mem::replace(&mut self.nodes[node as usize].value, value);
        self.len += usize::from(value != NOTHING);
        self.len -= usize::from(old != NOTHING);
        (old != NOTHING).then_some(old)
    }

    fn write_ptr(&self, node: u32, out: &mut String) {
        if node == ROOT {
            return;
        }
        let Node { parent, key, .. } = self.nodes[node as usize];
        self.write_ptr(parent, out);
        out.push('/');
        if key & INDEX != 0 {
            use std::fmt::Write as _;
            let _ = write!(out, "{}", key & !INDEX);
        } else {
            out.push_str(self.keys.get(key));
        }
    }
}

impl Default for PtrMap {
    fn default() -> Self {
        let root = Node { parent: ROOT, key: 0, value: NOTHING };
        Self(Arc::new(Inner {
            nodes: vec![root],
            by_step: HashTable::new(),
            keys: Keys::default(),
            len: 0,
            seed: Default::default(),
            #[cfg(any(test, feature = "testing"))]
            listed: Default::default(),
        }))
    }
}

impl PtrMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.0.len
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, ptr: &str) -> Option<&usize> {
        self.value(self.0.find(ptr)?)
    }

    pub fn contains_key(&self, ptr: &str) -> bool {
        self.get(ptr).is_some()
    }

    /// Text that isn't a pointer (one that is not empty and doesn't start with "/") names no
    /// value and is not kept.
    pub fn insert(&mut self, ptr: String, value: usize) -> Option<usize> {
        self.insert_str(&ptr, value)
    }

    pub fn insert_str(&mut self, ptr: &str, value: usize) -> Option<usize> {
        let node = self.node_or_add(ptr)?;
        self.set(node, value)
    }

    /// The step `ptr` ends at, added when it isn't there (`None`: not a pointer).
    pub fn node_or_add(&mut self, ptr: &str) -> Option<u32> {
        if ptr.is_empty() {
            return Some(ROOT);
        }
        Some(ptr.strip_prefix('/')?.split('/').fold(ROOT, |at, step| self.child_or_add(at, step)))
    }

    pub fn remove(&mut self, ptr: &str) -> Option<usize> {
        let node = self.0.find(ptr)?;
        Arc::make_mut(&mut self.0).put(node, NOTHING)
    }

    /// Every pointer with a number.
    pub fn iter(&self) -> impl Iterator<Item = (String, usize)> + '_ {
        self.nodes().map(|(n, v)| (self.ptr(n), v))
    }

    /// The pointers as text, kept for as long as the map: tests only, as that is the memory
    /// this map is here to save.
    #[cfg(any(test, feature = "testing"))]
    pub fn keys(&self) -> std::slice::Iter<'_, String> {
        self.0.listed.get_or_init(|| self.iter().map(|(p, _)| p).collect()).iter()
    }

    /// Drops the numbers of the pointers `keep` says no to.
    pub fn retain(&mut self, mut keep: impl FnMut(&str, usize) -> bool) {
        let drop: Vec<u32> = self.nodes().filter(|&(n, v)| !keep(&self.ptr(n), v)).map(|(n, _)| n).collect();
        for n in drop {
            Arc::make_mut(&mut self.0).put(n, NOTHING);
        }
    }

    // For code that walks a document alongside: a step at a time, without the text.

    /// Every step that has a number, with it.
    pub fn nodes(&self) -> impl Iterator<Item = (u32, usize)> + '_ {
        self.0.nodes.iter().enumerate().filter(|(_, n)| n.value != NOTHING).map(|(i, n)| (i as u32, n.value))
    }

    /// The step `key` (not escaped) below `node`.
    pub fn child(&self, node: u32, key: &str) -> Option<u32> {
        let key = if key.contains(['~', '/']) { self.0.key(&crate::tree::esc(key)) } else { self.0.key(key) };
        self.0.step(node, key?)
    }

    /// The list position `i` below `node`.
    pub fn item(&self, node: u32, i: usize) -> Option<u32> {
        match u32::try_from(i) {
            // Kept as `as_index` keeps them.
            Ok(n) if n < 1_000_000_000 => self.0.step(node, INDEX | n),
            _ => self.child(node, &i.to_string()),
        }
    }

    /// `child`, added when it isn't there. `step` is written as in a pointer (escaped).
    pub fn child_or_add(&mut self, node: u32, step: &str) -> u32 {
        let inner = Arc::make_mut(&mut self.0);
        let key = inner.key_or_add(step);
        inner.step_or_add(node, key)
    }

    /// `item`, added when it isn't there.
    pub fn item_or_add(&mut self, node: u32, i: usize) -> u32 {
        match u32::try_from(i) {
            Ok(n) if n < 1_000_000_000 => Arc::make_mut(&mut self.0).step_or_add(node, INDEX | n),
            _ => self.child_or_add(node, &i.to_string()),
        }
    }

    /// The step above `node` (`ROOT` for the root itself).
    pub fn parent(&self, node: u32) -> u32 {
        self.0.nodes[node as usize].parent
    }

    /// Every step below `a` that is also below `b` by the same keys, with the one there.
    pub fn same_below(&self, a: u32, b: u32) -> impl Iterator<Item = (u32, u32)> + '_ {
        // A step is always added after the one above it, so one pass finds them all.
        let mut there: Vec<u32> = vec![ROOT; self.0.nodes.len()];
        there[a as usize] = b;
        (a as usize + 1..self.0.nodes.len()).filter_map(move |i| {
            let Node { parent, key, .. } = self.0.nodes[i];
            let above = there[parent as usize];
            let twin = if above == ROOT { None } else { self.0.step(above, key) }?;
            there[i] = twin;
            Some((i as u32, twin))
        })
    }

    pub fn value(&self, node: u32) -> Option<&usize> {
        Some(&self.0.nodes[node as usize].value).filter(|&&v| v != NOTHING)
    }

    pub fn set(&mut self, node: u32, value: usize) -> Option<usize> {
        assert!(value != NOTHING);
        Arc::make_mut(&mut self.0).put(node, value)
    }

    /// The pointer of a step, as text.
    pub fn ptr(&self, node: u32) -> String {
        let mut out = String::new();
        self.0.write_ptr(node, &mut out);
        out
    }

    /// What `root.pointer(&self.ptr(node))` gives, without writing the pointer out.
    pub fn look_up<'a>(&self, root: &'a serde_json::Value, node: u32) -> Option<&'a serde_json::Value> {
        use serde_json::Value;
        if node == ROOT {
            return Some(root);
        }
        let Node { parent, key, .. } = self.0.nodes[node as usize];
        match self.look_up(root, parent)? {
            Value::Array(a) if key & INDEX != 0 => a.get((key & !INDEX) as usize),
            Value::Object(m) if key & INDEX != 0 => m.get(&(key & !INDEX).to_string()),
            Value::Object(m) => {
                let k = self.0.keys.get(key);
                if k.contains('~') {
                    m.get(&k.replace("~1", "/").replace("~0", "~"))
                } else {
                    m.get(k)
                }
            }
            _ => None,
        }
    }
}

/// The same pointers with the same numbers, in any order.
impl PartialEq for PtrMap {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || (self.len() == other.len() && self.iter().all(|(p, v)| other.get(&p) == Some(&v)))
    }
}

impl std::fmt::Debug for PtrMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl<P: AsRef<str>> FromIterator<(P, usize)> for PtrMap {
    fn from_iter<I: IntoIterator<Item = (P, usize)>>(iter: I) -> Self {
        let mut m = Self::new();
        // Readers list the pointers of one container after another: the steps a pointer shares
        // with the one before it are taken from there, each as (where its text ends, step).
        let mut before = String::new();
        let mut steps: Vec<(usize, u32)> = vec![];
        for (p, v) in iter {
            let p = p.as_ref();
            if !p.is_empty() && !p.starts_with('/') {
                continue;
            }
            let same = p.bytes().zip(before.bytes()).take_while(|(a, b)| a == b).count();
            let shared = steps.iter().take_while(|s| s.0 <= same && matches!(p.as_bytes().get(s.0), None | Some(b'/'))).count();
            steps.truncate(shared);
            let (mut at, mut node) = steps.last().copied().unwrap_or((0, ROOT));
            while at < p.len() {
                let end = p[at + 1..].find('/').map_or(p.len(), |n| at + 1 + n);
                node = m.child_or_add(node, &p[at + 1..end]);
                steps.push((end, node));
                at = end;
            }
            m.set(node, v);
            before.clear();
            before.push_str(p);
        }
        m
    }
}

impl From<std::collections::HashMap<String, usize>> for PtrMap {
    fn from(map: std::collections::HashMap<String, usize>) -> Self {
        map.into_iter().collect()
    }
}

impl std::ops::Index<&str> for PtrMap {
    type Output = usize;
    fn index(&self, ptr: &str) -> &usize {
        self.get(ptr).expect("no such pointer")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    const PTRS: [&str; 14] = ["", "/", "/a", "/a/b", "/a/0", "/a/00", "/a/10", "/a/1000000000", "/a/x~1y/~0", "/a//b", "/A", "/é/ü", "/a/b/c/d", "/4294967296"];

    #[test]
    fn it_answers_like_a_map_of_the_pointers_as_text() {
        let text: HashMap<String, usize> = PTRS.iter().enumerate().map(|(i, p)| (p.to_string(), i)).collect();
        let mut m = PtrMap::from(text.clone());
        assert_eq!(m.len(), text.len());
        for (p, v) in &text {
            assert_eq!(m.get(p), Some(v), "{p}");
        }
        for p in ["/b", "/a/b/c", "/a/1", "/a/000", "a", "/a/", "//", "/a/x/y"] {
            assert_eq!(m.get(p), None, "{p}");
        }
        assert_eq!(m.iter().collect::<HashMap<_, _>>(), text);
        // In whatever order they come, and the last number given to a pointer stays.
        let mut list: Vec<(&str, usize)> = PTRS.iter().map(|p| (*p, 100)).chain(PTRS.iter().copied().zip(0..)).chain([("not a pointer", 7)]).collect();
        assert_eq!(list.iter().copied().collect::<PtrMap>(), m);
        list[PTRS.len()..].reverse();
        assert_eq!(list.into_iter().collect::<PtrMap>(), m);
        // Changing a copy leaves the first as it was.
        let mut copy = m.clone();
        assert_eq!(copy, m);
        assert_eq!(copy.insert("/a".into(), 99), Some(2));
        assert_eq!(copy.remove("/a/b"), Some(3));
        assert_eq!(copy.remove("/a/b"), None);
        assert_eq!((copy.len(), copy["/a"], copy.get("/a/b/c/d").is_some()), (text.len() - 1, 99, true));
        assert_ne!(copy, m);
        assert_eq!((m["/a"], m["/a/b"]), (2, 3));
        assert_eq!(m.insert_str("not a pointer", 1), None);
        assert_eq!(m.len(), text.len());
        m.retain(|p, _| p.starts_with("/a/"));
        assert_eq!(m.keys().collect::<Vec<_>>().len(), PTRS.iter().filter(|p| p.starts_with("/a/")).count());
        assert_eq!((m.get("/a"), m.get("/a/b")), (None, Some(&3)));
    }

    #[test]
    fn values_are_found_as_with_a_pointer() {
        let v = json!({"a": [1, {"x/y": {"~": 2}}, 3], "0": {"b": 4}, "07": 5});
        let m: PtrMap = ["", "/a", "/a/0", "/a/1/x~1y/~0", "/a/3", "/0/b", "/07", "/a/07", "/a/x", "/0/b/c"].into_iter().zip(0..).collect();
        for (n, _) in m.nodes() {
            assert_eq!(m.look_up(&v, n), v.pointer(&m.ptr(n)), "{}", m.ptr(n));
        }
        let a = m.child(ROOT, "a").unwrap();
        assert_eq!(m.child(m.item(a, 1).unwrap(), "x/y").and_then(|n| m.child(n, "~")).map(|n| m.ptr(n)).as_deref(), Some("/a/1/x~1y/~0"));
        assert_eq!(m.item(a, 2), None);
        let m: PtrMap = ["/a/x", "/b/x/y", "/a/x/y", "/a/z", "/b/x", "/b/w", "/a/0/1", "/b/0/1"].into_iter().zip(0..).collect();
        let (a, b) = (m.child(ROOT, "a").unwrap(), m.child(ROOT, "b").unwrap());
        let mut same: Vec<(String, String)> = m.same_below(a, b).map(|(x, y)| (m.ptr(x), m.ptr(y))).collect();
        same.sort();
        let want = [("/a/0", "/b/0"), ("/a/0/1", "/b/0/1"), ("/a/x", "/b/x"), ("/a/x/y", "/b/x/y")];
        assert_eq!(same, want.map(|(x, y)| (x.to_string(), y.to_string())));
    }

    #[test]
    fn many_values_take_little_memory() {
        let n = 200_000;
        let (m, peak) = crate::alloc_count::peak(|| {
            let mut m = PtrMap::new();
            let list = m.child_or_add(ROOT, "list");
            for i in 0..n / 4 {
                let item = m.item_or_add(list, i);
                for k in ["id", "class", "macro", "name"] {
                    let c = m.child_or_add(item, k);
                    m.set(c, i);
                }
            }
            m
        });
        assert_eq!(m.len(), n);
        assert!(peak < n * 80, "{} bytes a value", peak / n);
    }
}
