//! The opening bid: its generic nodes, and the discriminators between them.
//!
//! The opener makes the first bid, and an opening bid proves that.  Every node
//! here is available only while nobody has bid.  Within a node, the longest
//! suit wins, then the higher-ranking.  Between nodes, 1NT beats a major, which
//! beats a minor.  Weak openings need no discriminator against the others,
//! because no hand is eligible for both.

use crate::system::author::{
    Authored, Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::available::{Available, role};
use crate::system::view::Role;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, hcp, shape};
use crate::constraint::{Pred, all, named};
use contract_bridge::{Strain, Suit};

fn nobody_has_bid() -> Available {
    role(Role::Unopened)
}

fn opening_strength() -> Pred {
    named("opening strength", hcp(12..))
}

/// The length a suit needs to be opened: 5 in a major, 4 in diamonds, 2 in clubs
#[must_use]
pub const fn opening_length(suit: Suit) -> u8 {
    match suit {
        Suit::Spades | Suit::Hearts => 5,
        Suit::Diamonds => 4,
        Suit::Clubs => 2,
    }
}

/// Enough length to open this suit
#[must_use]
pub fn has_opening_length(suit: Suit) -> Pred {
    at_least(suit, opening_length(suit))
}

/// 1NT: balanced, 15-17
#[must_use]
pub fn notrump_opening() -> FixedNode {
    GenericNode::new("1NT opening")
        .available(nobody_has_bid())
        .bid(1, Strain::Notrump)
        .when(all(vec![hcp(15..=17), shape(ShapeClass::Balanced)]))
}

/// 1 of a major: 12+, and opening length (5+)
#[must_use]
pub fn major_opening() -> SuitedNode {
    GenericNode::new("major opening")
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Major)
        .bid(1, SUIT)
        .when(|suit| all(vec![opening_strength(), has_opening_length(suit)]))
        .discriminate_suits(longest_then_higher())
}

/// 1 of a minor: 12+, and opening length (4+ diamonds, 2+ clubs)
#[must_use]
pub fn minor_opening() -> SuitedNode {
    GenericNode::new("minor opening")
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Minor)
        .bid(1, SUIT)
        .when(|suit| all(vec![opening_strength(), has_opening_length(suit)]))
        .discriminate_suits(longest_then_higher())
}

/// A weak two: 6-11, and 6+ in the suit
#[must_use]
pub fn weak_opening() -> SuitedNode {
    GenericNode::new("weak opening")
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Any)
        .bid(2, SUIT)
        .when(|suit| all(vec![hcp(6..=11), at_least(suit, 6)]))
        .discriminate_suits(longest_then_higher())
}

/// Every opening node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        notrump_opening().into(),
        major_opening().into(),
        minor_opening().into(),
        weak_opening().into(),
    ]
}

/// The choices made between opening nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![Discriminator::in_order(&["1NT opening", "major opening", "minor opening"])]
}

/// The system so far
#[must_use]
pub fn authored() -> Authored {
    Authored {
        nodes: nodes(),
        discriminators: discriminators(),
    }
}
