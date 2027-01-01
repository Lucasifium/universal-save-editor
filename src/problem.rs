//! Why a save can't be opened, changed or written, in words a player can act on.
//!
//! `src/fmt` has thousands of places that refuse something, and most give one of a few dozen
//! reasons. `problem!` names the reason, with what the code noticed as the detail:
//!
//! ```text
//! problem!(CutOff)                       the reason alone
//! problem!(CutOff, "truncated record")   the same with a detail
//! problem!(CutOff, fmt "item {n}")       the same with a detail put together as it runs
//! ```
//!
//! All of them are plain English text, so they go wherever an error goes now (the first two are
//! `&'static str`). `shown` and `note` find the reason in a message, put it in the language in use
//! and keep the detail as it was written, after "Details". Reasons with a number in them are
//! written out (`format!("this must be a number from {lo} to {hi}")`) and found by their wording.

/// The reasons. Each starts small and has no full stop at the end, as they go inside sentences
/// ("Can't use that value: {0}.").
macro_rules! problem {
    // A new value that won't do.
    (Number) => { "this must be a number" };
    (Whole) => { "this must be a whole number" };
    (Between) => { "this must be a number from {0} to {1}" };
    (WholeBetween) => { "this must be a whole number from {0} to {1}" };
    (AtMost) => { "this can be {0} at most" };
    (AtLeast) => { "this must be {0} or more" };
    (OutOfRange) => { "this number is outside what the save can hold" };
    (Text) => { "this must be text" };
    (TextTooLong) => { "this text is too long for the save" };
    (LettersAtMost) => { "a name can have {0} letters at most" };
    (Letters) => { "this text has letters or signs the save can't hold" };
    (Empty) => { "this can't be left empty" };
    (OnOff) => { "this can only be on or off" };
    (PickOne) => { "pick one from the list" };
    (NotInGame) => { "the editor knows nothing by that name in this game. Pick one from the list" };
    (Fixed) => { "this value can't be changed here" };
    (Kind) => { "this value has to stay the same kind of value" };
    (InUse) => { "this is in use. Take it off or put it away in the game first" };
    (AlreadyThere) => { "this is already there. Change that one instead" };
    (CantAdd) => { "this can't be added to this save" };
    (CantRemove) => { "this can't be removed here" };
    (WrongPlace) => { "this doesn't go in that place" };
    (NoRoom) => { "there is no room for this. Make some room in the game first" };
    (SameSize) => { "this part of the save can't grow or shrink" };
    (Lost) => { "the editor can't find where this value goes in the save. Open the file again and try once more" };
    // A changed save that can't be written.
    (WontFit) => { "the changed save no longer fits in its file. Try a smaller change" };
    (Reread) => { "the changed save didn't read back properly, so it wasn't used. Undo the last change and try again" };
    (Repack) => { "the changed save couldn't be packed again" };
    (RepackLibrary) => { "the save can't be packed again without the compression library from one of your games" };
    (Json) => { "the text isn't valid JSON" };
    (Moved) => { "the save changed while it was open. Open it again" };
    // A file that can't be read.
    (CutOff) => { "this save is cut short or damaged. A backup or another slot may still open" };
    (Damaged) => { "part of this save can't be read. A backup or another slot may still open" };
    (Checksum) => { "this save's checksum is wrong, so it may be damaged. A backup or another slot may still open" };
    (OtherFile) => { "this isn't the kind of save it looked like. Check that you picked the right file" };
    (Version) => { "this save is from a version of the game the editor doesn't know" };
    (Layout) => { "this save is laid out in a way the editor doesn't know" };
    (Library) => { "this save needs the compression library from one of your games" };
    (Unpack) => { "the packed data in this save can't be unpacked. A backup or another slot may still open" };
    (Decrypt) => { "this save couldn't be decrypted. Open it from its own folder, under the name the game gave it" };
    (Encoding) => { "some of the text in this save can't be read" };
    (NoPlayer) => { "no player was found in this save. Play a little further, save and open it again" };
    (Missing) => { "something the editor looks for isn't in this save. A save from later in the game may have it" };
    (Nothing) => { "there is nothing to change in this save yet. A save from later in the game may have more" };
    (TooBig) => { "this save is too big to open here" };

    ($p:ident, fmt $($why:tt)+) => { format!(concat!("{} [{}]"), problem!($p), format_args!($($why)+)) };
    ($p:ident, $why:literal) => { concat!(problem!($p), " [", $why, "]") };
}

macro_rules! problems {
    ($($p:ident)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Problem { $($p),+ }

        /// Every reason with its English text.
        const ALL: &[(Problem, &str)] = &[$((Problem::$p, problem!($p))),+];
    };
}

problems! {
    Number Whole Between WholeBetween AtMost AtLeast OutOfRange Text TextTooLong LettersAtMost Letters
    Empty OnOff PickOne NotInGame Fixed Kind InUse AlreadyThere CantAdd CantRemove WrongPlace NoRoom
    SameSize Lost WontFit Reread Repack RepackLibrary Json Moved CutOff Damaged Checksum OtherFile
    Version Layout Library Unpack Decrypt Encoding NoPlayer Missing Nothing TooBig
}

/// A reason found in a message: which, where it ends, and its numbers.
struct Found {
    problem: Problem,
    text: &'static str,
    len: usize,
    args: Vec<String>,
}

/// Whether `rest` starts with `text`, which may have a capital where `text` has none.
fn starts(rest: &str, text: &str) -> bool {
    let (mut a, mut b) = (rest.chars(), text.chars());
    match (a.next(), b.next()) {
        (Some(x), Some(y)) => x.to_lowercase().eq(y.to_lowercase()) && a.as_str().starts_with(b.as_str()),
        (_, None) => true,
        _ => false,
    }
}

/// The number `rest` starts with ("-2,147,483,648", "0.5"), without a full stop after it.
fn number(rest: &str) -> Option<&str> {
    let end = rest.find(|c: char| !(c.is_ascii_digit() || "-+.,".contains(c))).unwrap_or(rest.len());
    let n = rest[..end].trim_end_matches(['.', ',', '-']);
    n.contains(|c: char| c.is_ascii_digit()).then_some(n)
}

/// `text` at the start of `rest`, with a number in the place of each `{0}`.
fn read(rest: &str, problem: Problem, text: &'static str) -> Option<Found> {
    let (mut at, mut args) = (0, vec![]);
    let mut parts = text.split('{');
    let first = parts.next()?;
    if !starts(rest, first) {
        return None;
    }
    at += first.len();
    for p in parts {
        let after = p.split_once('}')?.1;
        let n = number(rest.get(at..)?)?;
        at += n.len();
        args.push(n.to_string());
        if !rest[at..].starts_with(after) {
            return None;
        }
        at += after.len();
    }
    Some(Found { problem, text, len: at, args })
}

fn find(rest: &str) -> Option<Found> {
    ALL.iter().filter_map(|&(p, t)| read(rest, p, t)).max_by_key(|f| f.len)
}

/// The length of the detail in brackets `rest` starts with, brackets inside it included.
fn detail(rest: &str) -> Option<usize> {
    let inside = rest.strip_prefix(" [")?;
    let mut depth = 1;
    for (i, c) in inside.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(i + 3);
        }
    }
    None
}

/// `msg` with its reasons in the language in use, and the details that stood beside them.
fn split(msg: &str) -> (String, Vec<String>) {
    let (mut out, mut details) = (String::new(), vec![]);
    let (mut at, mut word_starts) = (0, true);
    while let Some(c) = msg[at..].chars().next() {
        if let Some(f) = word_starts.then(|| find(&msg[at..])).flatten() {
            let args: Vec<&dyn std::fmt::Display> = f.args.iter().map(|a| a as &dyn std::fmt::Display).collect();
            let text = fill(crate::i18n::tr(f.text), &args);
            // Reasons start small in the catalogs; a message that starts with one starts big.
            if c.is_uppercase() { out.push_str(&capital(&text)) } else { out.push_str(&text) }
            at += f.len;
            if let Some(n) = detail(&msg[at..]) {
                let d = msg[at + 2..at + n - 1].to_string();
                if !details.contains(&d) {
                    details.push(d);
                }
                at += n;
            }
            word_starts = false;
            continue;
        }
        word_starts = !c.is_alphanumeric();
        out.push(c);
        at += c.len_utf8();
    }
    (out, details)
}

fn fill(text: &str, args: &[&dyn std::fmt::Display]) -> String {
    args.iter().enumerate().fold(text.to_string(), |t, (i, a)| t.replace(&format!("{{{i}}}"), &a.to_string()))
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn details(d: &[String]) -> String {
    crate::i18n::trf("Details: {0}", &[&d.join("; ")])
}

/// A message about something that failed, for the player: its reasons in the language in use,
/// and what the code noticed on a line of its own.
pub fn shown(msg: &str) -> String {
    let (text, d) = split(msg);
    if d.is_empty() { text } else { format!("{text}\n{}", details(&d)) }
}

/// The note over a file that is a save of `game` but couldn't be read as one.
pub fn note(game: &str, why: &str) -> String {
    let head = crate::i18n::trf("This file couldn't be read as a {0} save.", &[&game]);
    let (text, mut d) = split(why);
    let full = text.trim_end_matches('.');
    if !has_any(why) {
        // Said in a way of its own: that is the detail.
        d.insert(0, full.to_string());
        return format!("{head} {}", details(&d));
    }
    // Chinese and Japanese end a sentence their own way.
    let stop = if matches!(crate::i18n::current().code, "ja" | "zh-CN" | "zh-TW") { "\u{3002}" } else { "." };
    let text = format!("{head} {}{stop}", capital(full));
    if d.is_empty() { text } else { format!("{text} {}", details(&d)) }
}

fn reasons(msg: &str) -> Vec<Found> {
    let (mut out, mut at, mut word_starts) = (vec![], 0, true);
    while let Some(c) = msg[at..].chars().next() {
        if let Some(f) = word_starts.then(|| find(&msg[at..])).flatten() {
            at += f.len;
            word_starts = false;
            out.push(f);
        } else {
            word_starts = !c.is_alphanumeric();
            at += c.len_utf8();
        }
    }
    out
}

/// The smallest and largest number a refused value could have been, as written in `msg`.
pub fn range(msg: &str) -> Option<(String, String)> {
    let f = reasons(msg).into_iter().find(|f| matches!(f.problem, Problem::Between | Problem::WholeBetween))?;
    Some((f.args.first()?.clone(), f.args.get(1)?.clone()))
}

fn has_any(msg: &str) -> bool {
    !reasons(msg).is_empty()
}

/// Whether `msg` gives the reason `p`.
pub fn is(msg: &str, p: Problem) -> bool {
    reasons(msg).iter().any(|f| f.problem == p)
}

/// The reasons, for the test that every text of the program is translated.
#[cfg(test)]
pub fn texts() -> impl Iterator<Item = &'static str> {
    ALL.iter().map(|&(_, t)| t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_are_found_wherever_they_stand() {
        assert_eq!(problem!(CutOff, "short header"), format!("{} [short header]", problem!(CutOff)));
        let n = 3;
        assert!(is(&problem!(CutOff, fmt "item {n}"), Problem::CutOff));
        assert!(is(&problem!(CutOff, fmt "item {}", n), Problem::CutOff));
        for &(p, t) in ALL {
            let said = t.replace("{0}", "-5").replace("{1}", "2,000.5");
            assert!(is(&said, p) && is(&format!("Gold: {said}."), p), "{said}");
            assert!(is(&capital(&said), p));
            assert!(!t.ends_with('.') && t.starts_with(char::is_lowercase), "{t}");
            assert_eq!(reasons(&said).len(), 1, "{said}");
        }
        assert!(!is("this must be a whole number from 1 to 9", Problem::Whole));
        assert!(!has_any("the bag is upside down"));
    }

    /// The texts `src/fmt` gives as errors in the usual ways, with its tests left out.
    fn error_texts(src: &str) -> Vec<String> {
        let src = src.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
        let mut out = vec![];
        for start in ["Err(", "ok_or(", "ok_or_else(||", "map_err(|"] {
            for (i, _) in src.match_indices(start) {
                let mut rest = src[i + start.len()..].trim_start();
                if start.ends_with("(|") {
                    let Some((_, after)) = rest.split_once('|') else { continue };
                    rest = after.trim_start();
                }
                rest = rest.strip_prefix("format!(").unwrap_or(rest).trim_start();
                let Some(text) = rest.strip_prefix('"') else { continue };
                let mut escaped = false;
                let end = text.find(|c| {
                    let end = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    end
                });
                out.extend(end.map(|e| text[..e].to_string()));
            }
        }
        out
    }

    /// A new error in `src/fmt` gives one of the reasons (`problem!`), so that it shows in every
    /// language. tests/plain-errors.txt has the older texts that don't: it only gets shorter.
    /// `PLAIN_ERRORS=write` takes out the ones that are gone.
    #[test]
    fn new_errors_give_a_reason_that_is_translated() {
        let list = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/plain-errors.txt");
        let known: std::collections::BTreeSet<String> = std::fs::read_to_string(list).unwrap().lines().map(str::to_string).collect();
        let mut now = std::collections::BTreeSet::new();
        let mut dirs = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src/fmt"))];
        while let Some(d) = dirs.pop() {
            for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests.rs") {
                    for t in error_texts(&std::fs::read_to_string(&p).unwrap()) {
                        // A number in the place of whatever is filled in.
                        let said: String = t.split('{').enumerate().map(|(i, s)| if i == 0 { s.to_string() } else { format!("1{}", s.split_once('}').map_or("", |x| x.1)) }).collect();
                        if !has_any(&said) {
                            now.insert(t);
                        }
                    }
                }
            }
        }
        let new: Vec<_> = now.difference(&known).collect();
        assert!(new.is_empty(), "give these a reason with problem! (src/problem.rs): {new:#?}");
        if std::env::var_os("PLAIN_ERRORS").is_some() {
            std::fs::write(list, now.iter().map(|t| format!("{t}\n")).collect::<String>()).unwrap();
        } else {
            let gone: Vec<_> = known.difference(&now).collect();
            assert!(gone.is_empty(), "take these out of tests/plain-errors.txt: {gone:#?}");
        }
    }

    #[test]
    fn details_move_to_a_line_of_their_own() {
        assert_eq!(shown("Can't use that value: this must be a number."), "Can't use that value: this must be a number.");
        let msg = format!("Not saved: {}.", problem!(WontFit, "row [3] of 4"));
        assert_eq!(shown(&msg), format!("Not saved: {}.\nDetails: row [3] of 4", problem!(WontFit)));
        // The same detail twice is said once.
        let twice = format!("{0}; {0}", problem!(Damaged, "x"));
        assert!(shown(&twice).ends_with("\nDetails: x"));
    }

    #[test]
    fn reasons_and_their_numbers_are_translated() {
        let _g = crate::i18n::LANG_TEST_LOCK.lock();
        for l in crate::i18n::LANGS.iter().skip(1) {
            crate::i18n::set(Some(l.code));
            let s = shown("Level: this must be a whole number from 1 to 99.");
            assert!(s.starts_with("Level: ") && s.contains('1') && s.contains("99") && !s.contains("whole") && !s.contains('{'), "{}: {s}", l.code);
            let s = note("Some Game", problem!(CutOff, "short header"));
            assert!(s.contains("Some Game") && s.contains("short header") && !s.contains("cut short"), "{}: {s}", l.code);
        }
        crate::i18n::set(Some("en"));
    }

    #[test]
    fn a_note_names_the_game_and_keeps_what_was_found() {
        assert_eq!(
            note("Some Game", problem!(Layout, "no table")),
            "This file couldn't be read as a Some Game save. This save is laid out in a way the editor doesn't know. Details: no table"
        );
        assert_eq!(note("Some Game", "the sky is missing."), "This file couldn't be read as a Some Game save. Details: the sky is missing");
    }
}
