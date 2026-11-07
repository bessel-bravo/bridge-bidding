//! Responding to a major opening: generic nodes over the opening suit.
//!
//! Each node is available to responder's first bid after partner opened with a
//! major opening.  "The opening suit" is whichever major partner opened.  The
//! nodes never overlap, so no discriminator is needed: four-card support always
//! jump raises, because the single raise promises exactly three.

use super::author::{GenericNode, SUIT, SuitRole, SuitedNode};
use super::available::{Available, has_bid, opening_was, role};
use super::view::{Role, Who};
use crate::abstractions::vocabulary::{at_least, exactly, hcp};
use crate::constraint::{all, any, not};
use contract_bridge::Strain;

/// Responder's first bid, after partner opened with a major opening
fn first_response_to_a_major() -> Available {
    role(Role::Responder)
        .and(opening_was("major opening"))
        .and(!has_bid(Who::Me))
}

/// 2 of opener's major: 6-10 with exactly 3 support
#[must_use]
pub fn single_raise() -> SuitedNode {
    GenericNode::new("single raise")
        .notes("6-10 HCP with exactly three-card support. With four, jump raise.")
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, SUIT)
        .when(|suit| all(vec![hcp(6..=10), exactly(suit, 3)]))
}

/// 3 of opener's major: 6-10 with 4+ support
#[must_use]
pub fn jump_raise() -> SuitedNode {
    GenericNode::new("jump raise")
        .notes("6-10 HCP with four-card or longer support.")
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(3, SUIT)
        .when(|suit| all(vec![hcp(6..=10), at_least(suit, 4)]))
}

/// 1NT: 11-12 with 3+ support, or 6-12 without 3-card support
#[must_use]
pub fn notrump_response() -> SuitedNode {
    GenericNode::new("1NT response")
        .notes("11-12 HCP with three-card or longer support, or 6-12 HCP without three-card support.")
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(1, Strain::Notrump)
        .when(|suit| {
            any(vec![
                all(vec![hcp(11..=12), at_least(suit, 3)]),
                all(vec![hcp(6..=12), not(at_least(suit, 3))]),
            ])
        })
}

/// Every response node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![single_raise().into(), jump_raise().into(), notrump_response().into()]
}

