//! The whole system so far: every generic node, and every discriminator.

use super::author::Authored;
use super::{major_responses, opening};

/// The system being built
#[must_use]
pub fn authored() -> Authored {
    let mut nodes = opening::nodes();
    nodes.extend(major_responses::nodes());

    Authored {
        nodes,
        discriminators: opening::discriminators(),
    }
}
