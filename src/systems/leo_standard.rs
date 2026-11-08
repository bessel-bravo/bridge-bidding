//! Leo's standard system: the agreements so far.
//!
//! Each module holds generic nodes and the discriminators between them, as
//! plain functions, so another system can reuse any of them.

pub mod major_responses;
pub mod minor_responses;
pub mod opening;
pub mod responses;

use crate::system::author::Authored;

/// The whole system: every generic node, and every discriminator
#[must_use]
pub fn authored() -> Authored {
    let mut nodes = opening::nodes();
    nodes.extend(responses::nodes());
    nodes.extend(major_responses::nodes());
    nodes.extend(minor_responses::nodes());

    let mut discriminators = opening::discriminators();
    discriminators.extend(responses::discriminators());

    Authored { nodes, discriminators }
}
