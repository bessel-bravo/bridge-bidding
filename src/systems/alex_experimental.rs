//! Alex's experimental system: a place to try alternatives to Leo's standard.
//!
//! It starts as Leo's standard.  To experiment, build the lists by hand
//! instead: keep the nodes and discriminators wanted, drop or replace others.
//! For example, natural weak twos instead of the multi: build Leo's standard
//! from its modules with `.with(weak_twos::natural())`.  Or a different
//! minor-opening order:
//!
//! ```ignore
//! let mut authored = leo_standard::authored();
//! authored.discriminators.retain(|d| d.name != "Leo's minor order");
//! authored.discriminators.push(Discriminator::in_order(&[...]));
//! ```

use super::leo_standard;
use crate::system::author::Authored;

/// The whole system
#[must_use]
pub fn authored() -> Authored {
    leo_standard::authored()
}
