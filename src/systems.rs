//! Bidding systems, built from generic nodes and discriminators.
//!
//! A system is a list of nodes and a list of discriminators.  Nodes are plain
//! functions, so a new system can mix and match them from existing ones, and
//! the checker proves whatever combination results.  A convention that is not
//! one system's own, such as the [`conventions::multi`], gets a module of its own in [`conventions`].

pub mod alex_experimental;
pub mod conventions;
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
