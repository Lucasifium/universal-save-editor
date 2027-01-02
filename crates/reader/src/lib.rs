//! Finds out what a save is, opens it and writes it back: the containers and packings around it
//! (`formats`) and which of the readers in the `formats_*` crates it belongs to (`fmt`).

// Built for the tests of another crate, only what those use of the test modules is used.
#![cfg_attr(all(feature = "testing", not(test)), allow(unused))]

#[macro_use]
extern crate base;

use base::{apollo, i18n, json_text, memory, oodle, par, problem, progress, tree, xgp};

pub mod fmt;
pub mod formats;
pub mod pickle;
pub mod renpy_sign;
pub mod rpgmaker;

#[cfg(any(test, feature = "testing"))]
pub mod edit_fuzz;
#[cfg(any(test, feature = "testing"))]
pub mod sample_values;
