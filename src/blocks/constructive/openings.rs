//! The opening bid: its generic nodes, and the discriminators between them.
//!
//! The opener makes the first bid, and an opening bid proves that.  Every node
//! here is available only while nobody has bid.  Within a node, the longest
//! suit wins, then the higher-ranking.  Between nodes, 1NT and 2NT beat the
//! strong 2♣, which beats a major, which beats a minor.  Weak twos are a separate package
//! ([`weak_twos::openings`](crate::blocks::weak_twos::openings)).

use crate::system::author::{
    Authored, Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::available::{Available, role};
use crate::system::view::Role;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, hcp, shape};
use crate::constraint::{Pred, all, any, named, not};
use contract_bridge::{Strain, Suit};

/// The node 'major opening', for other blocks to follow
pub const MAJOR_OPENING: &str = "major opening";
/// The node 'minor opening', for other blocks to follow
pub const MINOR_OPENING: &str = "minor opening";
/// The node '1NT opening', for other blocks to follow
pub const ONE_NOTRUMP: &str = "1NT opening";
/// The node '2NT opening', for other blocks to follow
pub const TWO_NOTRUMP: &str = "2NT opening";
/// The node 'strong 2♣', for other blocks to follow
pub const STRONG_TWO_CLUBS: &str = "strong 2♣";

/// Available only while nobody has bid: an opening
#[must_use]
pub fn nobody_has_bid() -> Available {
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
    GenericNode::new(ONE_NOTRUMP)
        .available(nobody_has_bid())
        .bid(1, Strain::Notrump)
        .when(all(vec![hcp(15..=17), shape(ShapeClass::Balanced)]))
}

/// 2NT: balanced, 20-21
#[must_use]
pub fn two_notrump_opening() -> FixedNode {
    GenericNode::new(TWO_NOTRUMP)
        .available(nobody_has_bid())
        .bid(2, Strain::Notrump)
        .when(all(vec![hcp(20..=21), shape(ShapeClass::Balanced)]))
}

/// 2♣: 22+ unbalanced, or 24+ balanced; 22-23 balanced opens the multi
#[must_use]
pub fn strong_two_clubs() -> FixedNode {
    GenericNode::new(STRONG_TWO_CLUBS)
        .notes("22+ HCP unbalanced, or 24+ HCP balanced. Responses to come.")
        .available(nobody_has_bid())
        .bid(2, Strain::Clubs)
        .when(any(vec![
            all(vec![hcp(22..), not(shape(ShapeClass::Balanced))]),
            all(vec![hcp(24..), shape(ShapeClass::Balanced)]),
        ]))
        .forcing(Forcing::OneRound)
        .artificial()
}

/// 1 of a major: 12+, and opening length (5+)
#[must_use]
pub fn major_opening() -> SuitedNode {
    GenericNode::new(MAJOR_OPENING)
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Major)
        .bid(1, SUIT)
        .when(|suit| all(vec![opening_strength(), has_opening_length(suit)]))
        .discriminate_suits(longest_then_higher())
}

/// 1 of a minor: 12+, and opening length (4+ diamonds, 2+ clubs)
#[must_use]
pub fn minor_opening() -> SuitedNode {
    GenericNode::new(MINOR_OPENING)
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Minor)
        .bid(1, SUIT)
        .when(|suit| all(vec![opening_strength(), has_opening_length(suit)]))
        .discriminate_suits(longest_then_higher())
}

/// Every opening node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        notrump_opening().into(),
        two_notrump_opening().into(),
        strong_two_clubs().into(),
        major_opening().into(),
        minor_opening().into(),
    ]
}

/// The choices made between opening nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![Discriminator::in_order(&[ONE_NOTRUMP, TWO_NOTRUMP, STRONG_TWO_CLUBS, MAJOR_OPENING, MINOR_OPENING])]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(nodes(), discriminators())
}
