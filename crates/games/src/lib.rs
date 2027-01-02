//! The list of games, their genres and series, and the folders they keep their saves in.

// Built for the tests of another crate, only what those use of the test modules is used.
#![cfg_attr(all(feature = "testing", not(test)), allow(unused))]

use base::{drives, i18n, platform, xgp};
use reader::fmt;

pub mod game_search;
pub mod games;
pub mod genres;
pub mod playerprefs;
pub mod preview;
pub mod series;
