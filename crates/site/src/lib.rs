//! Builds the website in docs/ (see `site.rs`). It is only run as a test.

#[cfg(test)]
use ::games::{game_search, games, genres, series};

#[cfg(test)]
#[path = "../../../src/icon.rs"]
mod icon;
#[cfg(test)]
mod site;
