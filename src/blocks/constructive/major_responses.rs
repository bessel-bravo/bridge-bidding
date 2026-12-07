//! Responding to a major opening: generic nodes over the opening suit.
//!
//! Each node is available to responder's first bid after partner opened with a
//! major opening.  "The opening suit" is whichever major partner opened.  The
//! raises, 1NT forcing and Jacoby never overlap: four-card support always jump
//! raises, because the single raise promises exactly three.  A splinter binds
//! two suits: the short suit it bids, and opener's major it supports.

use crate::system::author::{Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode};
use crate::system::available::{Available, has_bid, opening_was, role};
use crate::system::view::{Role, Who};
use crate::abstractions::vocabulary::{at_least, exactly, hcp};
use crate::constraint::{all, any, not};
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::openings::MAJOR_OPENING;

/// The node '1NT forcing', for other blocks to follow
pub const FORCING_NOTRUMP: &str = "1NT forcing";
/// The node 'single raise', for other blocks to follow
pub const SINGLE_RAISE: &str = "single raise";
/// The node 'jump raise', for other blocks to follow
pub const JUMP_RAISE: &str = "jump raise";
/// The node 'Jacoby 2NT', for other blocks to follow
pub const JACOBY: &str = "Jacoby 2NT";
/// The node 'splinter', for other blocks to follow
pub const SPLINTER: &str = "splinter";

/// Responder's first bid, after partner opened with a major opening
#[must_use]
pub fn first_response_to_a_major() -> Available {
    role(Role::Responder)
        .and(opening_was(MAJOR_OPENING))
        .and(!has_bid(Who::Me))
}

/// 2 of opener's major: 6-10 with exactly 3 support
#[must_use]
pub fn single_raise() -> SuitedNode {
    GenericNode::new(SINGLE_RAISE)
        .notes("6-10 HCP with exactly three-card support. With four, jump raise.")
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, SUIT)
        .when(|suit| all(vec![hcp(6..=10), exactly(suit, 3)]))
}

/// 3 of opener's major: 6-10 with 4+ support
#[must_use]
pub fn jump_raise() -> SuitedNode {
    GenericNode::new(JUMP_RAISE)
        .notes("6-10 HCP with four-card or longer support.")
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(3, SUIT)
        .when(|suit| all(vec![hcp(6..=10), at_least(suit, 4)]))
}

/// 1NT: 11-12 with 3+ support, or 6-12 without 3-card support
#[must_use]
pub fn notrump_response() -> SuitedNode {
    GenericNode::new(FORCING_NOTRUMP)
        .notes(
            "11-12 HCP with three-card or longer support, or 6-12 HCP without three-card support.",
        )
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(1, Strain::Notrump)
        .forcing(Forcing::OneRound)
        .when(|suit| {
            any(vec![
                all(vec![hcp(11..=12), at_least(suit, 3)]),
                all(vec![hcp(6..=12), not(at_least(suit, 3))]),
            ])
        })
}

/// 2NT: 13+ with 4+ support, game forcing
#[must_use]
pub fn jacoby_two_notrump() -> SuitedNode {
    GenericNode::new(JACOBY)
        .notes("13+ HCP with four-card or longer support for opener's major. Game forcing.")
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, Strain::Notrump)
        .when(|suit| all(vec![hcp(13..), at_least(suit, 4)]))
        .forcing(Forcing::Game)
        .artificial()
}

/// A double jump in a short suit: 10-12, 4+ support for opener's major, a
/// singleton or void in the suit bid; with two short suits, the cheapest
///
/// It binds two suits: the short suit it bids, and opener's major.
#[must_use]
pub fn splinter() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(SPLINTER)
        .notes(
            "10-12 HCP with 4+ support, and a singleton or void in the suit bid, as a double jump. \
             With two short suits, the cheapest splinter.",
        )
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::Unbid)
        .with_suit(SuitRole::OpeningSuit)
        .bid_jump(2, SUIT)
        .when(|[short, major]| all(vec![hcp(10..=12), at_least(major, 4), not(at_least(short, 2))]))
        .artificial()
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// Every response node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        single_raise().into(),
        jump_raise().into(),
        notrump_response().into(),
        jacoby_two_notrump().into(),
        splinter().into(),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(), Vec::new())
}
