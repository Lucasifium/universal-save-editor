//! Interface translations.
//!
//! Text in the program is written in English and passed through `tr`, which looks it up in
//! the chosen language's catalog (`src/i18n/<code>.txt`) and falls back to the English text
//! when there is no translation. Game names and value names stay as they are; the texts of game screens are translated.
//!
//! Catalog format: an English line, then a line starting with "= " holding its translation,
//! then a blank line. "\n" stands for a line break. Lines starting with "#" are comments.
//! `{0}`, `{1}`… in a text are filled in by `trf`, in whatever order the translation needs.
//!
//! build.rs packs the catalogs (see `pack_catalogs` there): one list of text ids for all of them,
//! and each language's translations in that order, compressed. A language is unpacked the first
//! time it is used.

use std::collections::HashMap;
use std::sync::OnceLock;

pub mod pack;

mod counts;
use counts::ONE;

/// The translations as the program carries them. They are part of the program itself and not of this
/// crate, so that a new translation doesn't rebuild every reader of a save.
pub struct Catalogs {
    /// The id (`pack::text_id`) of every English text, eight bytes each.
    pub ids: &'static [u8],
    /// Language code, and its translations, one a line in the order of `ids`, packed (.lzma).
    pub packed: &'static [(&'static str, &'static [u8])],
}

static CATALOGS: OnceLock<&'static Catalogs> = OnceLock::new();

/// Hands over the translations, before the first `set`. Without them every text stays English.
pub fn install(c: &'static Catalogs) {
    let _ = CATALOGS.set(c);
}

pub struct Lang {
    /// BCP 47 code ("de", "pt-BR").
    pub code: &'static str,
    /// The language's own name for itself.
    pub name: &'static str,
    /// Needs the Japanese/Chinese/Korean fonts.
    pub cjk: bool,
}

const fn lang(code: &'static str, name: &'static str, cjk: bool) -> Lang {
    Lang { code, name, cjk }
}

pub const LANGS: &[Lang] = &[
    lang("en", "English", false),
    lang("de", "Deutsch", false),
    lang("es", "Español", false),
    lang("fr", "Français", false),
    lang("pt-BR", "Português (Brasil)", false),
    lang("ja", "日本語", true),
    lang("zh-CN", "简体中文", true),
    lang("zh-TW", "繁體中文", true),
    lang("ko", "한국어", true),
    lang("it", "Italiano", false),
    lang("pl", "Polski", false),
    lang("tr", "Türkçe", false),
    lang("ru", "Русский", false),
];

/// The language in use, as an index in `LANGS`.
#[cfg(not(any(test, feature = "testing")))]
mod chosen {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CURRENT: AtomicUsize = AtomicUsize::new(0);
    pub fn get() -> usize {
        CURRENT.load(Ordering::Relaxed)
    }
    pub fn set(i: usize) {
        CURRENT.store(i, Ordering::Relaxed);
    }
}

/// Every test runs on its own thread and has its own language there, so tests that switch it
/// don't have to wait for each other.
#[cfg(any(test, feature = "testing"))]
mod chosen {
    thread_local!(static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    pub fn get() -> usize {
        CURRENT.get()
    }
    pub fn set(i: usize) {
        CURRENT.set(i);
    }
}

/// Not needed since each test has its own language; here for tests that still take it.
#[cfg(feature = "testing")]
pub static LANG_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The translations of language `i` by text id, unpacked the first time that language is used
/// (only the language in use, not all of them).
pub fn table(i: usize) -> Option<&'static HashMap<u64, &'static str>> {
    Some(&unpacked(i)?.by_id)
}

struct Unpacked {
    by_id: HashMap<u64, &'static str>,
    /// Where the translations are in memory.
    at: std::ops::Range<usize>,
}

fn unpacked(i: usize) -> Option<&'static Unpacked> {
    static T: OnceLock<Vec<OnceLock<Unpacked>>> = OnceLock::new();
    let c = CATALOGS.get()?;
    let all = T.get_or_init(|| LANGS.iter().map(|_| OnceLock::new()).collect());
    Some(all.get(i)?.get_or_init(|| unpack(c.ids, c.packed.iter().find(|p| p.0 == LANGS[i].code).map_or(&[], |p| p.1))))
}

fn unpack(ids: &[u8], packed: &[u8]) -> Unpacked {
    let text = crate::packed_text::unpack(packed);
    let ids = ids.chunks_exact(8).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]));
    // An empty line is a text that isn't in this catalog.
    let by_id = ids.zip(text.split('\n')).filter(|(_, t)| !t.is_empty()).collect();
    let start = text.as_ptr() as usize;
    Unpacked { by_id, at: start..start + text.len() }
}

/// (English, translation) pairs of a catalog, in file order.
#[cfg(feature = "testing")]
pub fn parse(text: &'static str) -> Vec<(String, &'static str)> {
    use std::borrow::Cow;
    pack::parse(text).into_iter().map(|(k, t)| (k, match t { Cow::Borrowed(t) => t, Cow::Owned(t) => &*t.leak() })).collect()
}

/// The language in use.
pub fn current() -> &'static Lang {
    &LANGS[chosen::get().min(LANGS.len() - 1)]
}

/// Index of the language in use in `LANGS`.
pub fn current_index() -> usize {
    chosen::get().min(LANGS.len() - 1)
}

/// Picks the language by code (`None`: the system's language, when there is a catalog for it).
pub fn set(code: Option<&str>) {
    let want = code.map(str::to_string).or_else(system_language);
    let i = want.as_deref().and_then(find).unwrap_or(0);
    chosen::set(i);
}

/// The catalog matching a locale such as "de-AT", "pt_BR.UTF-8" or "zh-Hans-CN".
pub fn find(locale: &str) -> Option<usize> {
    let l = locale.split('.').next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    if let Some(i) = LANGS.iter().position(|x| x.code.to_ascii_lowercase() == l) {
        return Some(i);
    }
    let base = l.split('-').next().unwrap_or("");
    // Traditional Chinese (Taiwan, Hong Kong, Macau, or an explicit Hant script) has its own catalog.
    if base == "zh" && !l.contains("hans") && (l.contains("hant") || l.ends_with("-tw") || l.ends_with("-hk") || l.ends_with("-mo")) {
        return LANGS.iter().position(|x| x.code == "zh-TW");
    }
    LANGS.iter().position(|x| x.code.split('-').next() == Some(base))
}

fn system_language() -> Option<String> {
    if let Ok(v) = std::env::var("SAVE_EDITOR_LANG") {
        return Some(v);
    }
    sys_locale::get_locale()
}

/// `tr` for text that is not a literal (the texts of the data-driven game screens): translated
/// when the catalog has it, as written otherwise. A text that `tr` already translated stays as it
/// is: German "Held" (Hero) is also an English text of the program, and came out as "In Besitz".
pub fn tr_any(s: &str) -> &str {
    let i = chosen::get();
    if i == 0 {
        return s;
    }
    let Some(t) = unpacked(i) else { return s };
    if t.at.contains(&(s.as_ptr() as usize)) {
        return s;
    }
    t.by_id.get(&pack::text_id(s)).copied().unwrap_or(s)
}

/// Whether the catalog of the language in use has `s`, be it a text that stays the same there.
pub fn known(s: &str) -> bool {
    table(chosen::get()).is_some_and(|t| t.contains_key(&pack::text_id(s)))
}

/// Whether at least half of these names are in the catalog of the language in use. A list of a
/// game's own item names has only a few that match a word of the editor, and keeps the names the
/// game uses rather than mixing two languages.
pub fn mostly_known<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let Some(t) = table(chosen::get()) else { return false };
    let (mut known, mut all) = (0, 0);
    for n in names {
        all += 1;
        known += usize::from(t.contains_key(&pack::text_id(n)));
    }
    known > 0 && known * 2 >= all
}

/// Marks a text of a data-driven game screen as translatable (the screen shows it through `tr_any`).
pub const fn tx(s: &'static str) -> &'static str {
    s
}

/// `s` in the language in use.
pub fn tr(s: &'static str) -> &'static str {
    let i = chosen::get();
    if i == 0 {
        return s;
    }
    table(i).and_then(|t| t.get(&pack::text_id(s)).copied()).unwrap_or(s)
}

/// `tr`, then `{0}`, `{1}`… replaced by `args`.
pub fn trf(s: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let single = ONE.iter().find(|(many, count, _)| *many == s && args.get(*count).is_some_and(|a| a.to_string() == "1"));
    let mut out = tr(single.map_or(s, |(_, _, one)| one)).to_string();
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), &a.to_string());
    }
    out
}

/// `label` and what it names, with a colon spaced as the language in use writes it.
pub fn labelled(label: &str, what: &str) -> String {
    let space = if current().code == "fr" { "\u{a0}" } else { "" };
    format!("{label}{space}: {what}")
}
