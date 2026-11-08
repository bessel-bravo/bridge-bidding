//! Responding to a major opening: generic nodes over the opening suit.
//!
//! Each node is available to responder's first bid after partner opened with a
//! major opening.  "The opening suit" is whichever major partner opened.  The
//! raises, 1NT forcing and Jacoby never overlap: four-card support always jump
//! raises, because the single raise promises exactly three.  A splinter names
//! its major, since the support it shows isn't the suit it bids.

use crate::system::author::{Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode};
use crate::system::available::{Available, has_bid, opening_bid, opening_was, role};
use crate::system::view::{Role, Who};
use crate::abstractions::vocabulary::{at_least, exactly, hcp};
use crate::constraint::{all, always, any, never, not};
use contract_bridge::{Strain, Suit};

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
    GenericNode::new("1NT forcing")
        .notes(
            "11-12 HCP with three-card or longer support, or 6-12 HCP without three-card support.",
        )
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

/// 2NT: 13+ with 4+ support, game forcing
#[must_use]
pub fn jacoby_two_notrump() -> SuitedNode {
    GenericNode::new("Jacoby 2NT")
        .notes("13+ HCP with four-card or longer support for opener's major. Game forcing.")
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, Strain::Notrump)
        .when(|suit| all(vec![hcp(13..), at_least(suit, 4)]))
        .forcing(Forcing::Game)
}

/// With two short suits, the cheapest splinter: suits above opener's major
/// splinter a level lower than suits below it, so 3♠ comes before 4♣ over 1♥
fn cheapest_splinter(major: Suit) -> SuitDiscriminator {
    let order = move |suit: Suit| (suit < major, suit);
    SuitDiscriminator::new("cheapest splinter", move |x, y| {
        if order(x) < order(y) { always() } else { never() }
    })
}

/// A double jump in a short suit: 10-12, 4+ support, a singleton or void
fn splinter(major: Suit, opening: &str) -> SuitedNode {
    GenericNode::new(format!("splinter over 1{major}"))
        .notes(
            "10-12 HCP with 4+ support, and a singleton or void in the suit bid, as a double jump. \
             With two short suits, the cheapest splinter.",
        )
        .available(first_response_to_a_major().and(opening_bid(opening)))
        .for_each_suit(SuitRole::Unbid)
        .bid_jump(2, SUIT)
        .when(move |short| all(vec![hcp(10..=12), at_least(major, 4), not(at_least(short, 2))]))
        .discriminate_suits(vec![cheapest_splinter(major)])
}

/// Splinters over 1♥: 3♠, 4♣, 4♦
#[must_use]
pub fn splinter_over_one_heart() -> SuitedNode {
    splinter(Suit::Hearts, "1H")
}

/// Splinters over 1♠: 4♣, 4♦, 4♥
#[must_use]
pub fn splinter_over_one_spade() -> SuitedNode {
    splinter(Suit::Spades, "1S")
}

/// Every response node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        single_raise().into(),
        jump_raise().into(),
        notrump_response().into(),
        jacoby_two_notrump().into(),
        splinter_over_one_heart().into(),
        splinter_over_one_spade().into(),
    ]
}
