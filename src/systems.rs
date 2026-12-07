//! Bidding systems: recipes of blocks.
//!
//! A system is a list of nodes and a list of discriminators, put together
//! from the [`blocks`](crate::blocks) it opts in to, so a new system can mix
//! and match them, and the checker proves whatever combination results.

pub mod alex_experimental;
pub mod leo_standard;

use crate::system::author::Authored;

/// The name of every system, the default first
pub const NAMES: [&str; 2] = ["leo_standard", "alex_experimental"];

/// A system by name
#[must_use]
pub fn by_name(name: &str) -> Option<Authored> {
    match name {
        "leo_standard" => Some(leo_standard::authored()),
        "alex_experimental" => Some(alex_experimental::authored()),
        _ => None,
    }
}
