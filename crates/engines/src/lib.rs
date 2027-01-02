//! Readers several games share: engines, containers and the files of emulators and memory cards.

// Built for the tests of another crate, only what those use of the test modules is used.
#![cfg_attr(all(feature = "testing", not(test)), allow(unused))]

#[macro_use]
extern crate base;

use base::{i18n, json_text, memory, platform, pointers, progress, tree};
#[cfg(test)]
use reader::{edit_fuzz, formats};

pub mod fmt;
mod packed_text;
