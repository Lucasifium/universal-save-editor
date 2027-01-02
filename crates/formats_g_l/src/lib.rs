//! Save formats, G to L. They are split by letter only so that they build side by side and a change
//! to one rebuilds a part of them: a file that uses another format's code sits in the same crate as that one.

// Built for the tests of another crate, only what those use of the test modules is used.
#![cfg_attr(all(feature = "testing", not(test)), allow(unused))]

#[macro_use]
extern crate base;

use base::{apollo, i18n, json_text, memory, platform, pointers, progress, tree};
#[cfg(test)]
use base::{alloc_count};
#[cfg(test)]
use reader::{edit_fuzz, formats};

pub mod fmt;
mod packed_text;
