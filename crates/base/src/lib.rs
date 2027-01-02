//! What every part of the editor shares: the tree of values a save is read into, the translations,
//! numbers and checksums, and where things are on this computer.

// Built for the tests of another crate, only what those use of the test modules is used.
#![cfg_attr(all(feature = "testing", not(test)), allow(unused))]

// First, as its `problem!` is used all over.
#[macro_use]
pub mod problem;
#[cfg(any(test, feature = "testing"))]
pub mod alloc_count;
pub mod apollo;
pub mod drives;
pub mod fmt;
pub mod i18n;
pub mod json;
pub mod json_text;
pub mod memory;
pub mod oodle;
pub mod packed_text;
pub mod par;
pub mod platform;
pub mod pointers;
pub mod progress;
#[cfg(any(test, feature = "testing"))]
pub mod repo;
pub mod screens;
pub mod tree;
pub mod vfs;
pub mod words;
pub mod xgp;
