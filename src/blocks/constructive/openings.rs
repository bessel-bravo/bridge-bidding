//! The opening bid: its generic nodes, and the discriminators between them.
//!
//! The opener makes the first bid, and an opening bid proves that.  Every node
//! here is available only while nobody has bid.  Within a node, the longest
//! suit wins, then the higher-ranking.  Between nodes, 1NT and 2NT beat the
//! strong 2♣, which beats a major, which beats a minor.  A three-level
//! pre-empt (8-11, 7+) beats a weak two in the same suit.  Weak twos are a separate package
//! ([`weak_twos::openings`](crate::blocks::weak_twos::openings)).

use crate::system::view::Stage;
use crate::system::author::{
    Authored, Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
    longest_then_higher,
};
use crate::system::available::{Available, role};
use crate::system::view::Role;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{Points, at_least, shape};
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
/// The node 'three-level pre-empt', for other blocks to follow
pub const THREE_LEVEL_PREEMPT: &str = "three-level pre-empt";

/// The openings' HCP: this block's parameters
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// One of a suit
    pub suit: Points,
    /// 1NT, balanced
    pub one_notrump: Points,
    /// 2NT, balanced
    pub two_notrump: Points,
    /// Strong 2♣, unbalanced
    pub strong_unbalanced: Points,
    /// Strong 2♣, balanced
    pub strong_balanced: Points,
    /// A three-level pre-empt, seven or more cards
    pub preempt: Points,
}

impl Default for Params {
    /// Leo's: 12+, 1NT 15-17, 2NT 20-21, 2♣ 22+ unbalanced or 24+ balanced,
    /// three-level pre-empts 8-11
    fn default() -> Self {
        Self {
            suit: Points::from(12),
            one_notrump: Points::range(15, 17),
            two_notrump: Points::range(20, 21),
            strong_unbalanced: Points::from(22),
            strong_balanced: Points::from(24),
            preempt: Points::range(8, 11),
        }
    }
}

/// Available only while nobody has bid: an opening
#[must_use]
pub fn nobody_has_bid() -> Available {
    role(Role::Unopened)
}

fn opening_strength(params: &Params) -> Pred {
    named("opening strength", params.suit.hands())
}

/// The length a suit needs to be opened: 5 in a major, 3 in a minor
///
/// Between minors, the longer, and with equal length the better minor:
/// diamonds at four or more, else clubs (agreed 2026-12-10).  So 1♦ holds
/// three only with exactly 4=4=3=2, and 1♣ always three or more.
#[must_use]
pub const fn opening_length(suit: Suit) -> u8 {
    match suit {
        Suit::Spades | Suit::Hearts => 5,
        Suit::Diamonds | Suit::Clubs => 3,
    }
}

/// Enough length to open this suit
#[must_use]
pub fn has_opening_length(suit: Suit) -> Pred {
    at_least(suit, opening_length(suit))
}

/// 1NT: balanced, 15-17
#[must_use]
pub fn notrump_opening(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NOTRUMP)
        .stage(Stage::Opening)
        .available(nobody_has_bid())
        .bid(1, Strain::Notrump)
        .when(all(vec![params.one_notrump.hands(), shape(ShapeClass::Balanced)]))
}

/// 2NT: balanced, 20-21
#[must_use]
pub fn two_notrump_opening(params: &Params) -> FixedNode {
    GenericNode::new(TWO_NOTRUMP)
        .stage(Stage::Opening)
        .available(nobody_has_bid())
        .bid(2, Strain::Notrump)
        .when(all(vec![params.two_notrump.hands(), shape(ShapeClass::Balanced)]))
}

/// 2♣: 22+ unbalanced, or 24+ balanced; 22-23 balanced opens the multi
#[must_use]
pub fn strong_two_clubs(params: &Params) -> FixedNode {
    GenericNode::new(STRONG_TWO_CLUBS)
        .stage(Stage::Opening)
        .notes(format!(
            "{} HCP unbalanced, or {} HCP balanced. Responses to come.",
            params.strong_unbalanced, params.strong_balanced
        ))
        .available(nobody_has_bid())
        .bid(2, Strain::Clubs)
        .when(any(vec![
            all(vec![params.strong_unbalanced.hands(), not(shape(ShapeClass::Balanced))]),
            all(vec![params.strong_balanced.hands(), shape(ShapeClass::Balanced)]),
        ]))
        .forcing(Forcing::OneRound)
        .artificial()
}

/// 1 of a major: 12+, and opening length (5+)
#[must_use]
pub fn major_opening(params: &Params) -> SuitedNode {
    let strength = opening_strength(params);
    GenericNode::new(MAJOR_OPENING)
        .stage(Stage::Opening)
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Major)
        .bid(1, SUIT)
        .when(move |suit| all(vec![strength.clone(), has_opening_length(suit)]))
        .discriminate_suits(longest_then_higher())
}

/// 1 of a minor: 12+, 3+, the longer minor (with equal length, diamonds
/// at four or more, else clubs)
#[must_use]
pub fn minor_opening(params: &Params) -> SuitedNode {
    let strength = opening_strength(params);
    GenericNode::new(MINOR_OPENING)
        .stage(Stage::Opening)
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Minor)
        .bid(1, SUIT)
        .when(move |suit| all(vec![strength.clone(), has_opening_length(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::longest(), SuitDiscriminator::better_minor()])
}

/// 3 of a suit: 8-11, and 7+ cards in it
///
/// Pre-emptive, so not in fourth seat.  With seven cards and 8-11 it beats a
/// weak two in the same suit (natural 2♦/2♥/2♠, or the multi) — see
/// [`discriminators`].
///
/// TODO: make pre-empts vulnerability-sensitive (sounder when vulnerable,
/// lighter at favourable), along with the weak twos.
#[must_use]
pub fn three_level_preempt(params: &Params) -> SuitedNode {
    let preempt = params.preempt;
    GenericNode::new(THREE_LEVEL_PREEMPT)
        .stage(Stage::Opening)
        .notes(format!("{preempt} HCP and 7+ cards in the suit."))
        .available(nobody_has_bid())
        .for_each_suit(SuitRole::Any)
        .bid(3, SUIT)
        .when(move |suit| all(vec![preempt.hands(), at_least(suit, 7)]))
        // Two seven-card suits need 14 cards: no suit discriminator.
        .preemptive()
}

/// Every opening node
#[must_use]
pub fn nodes(params: &Params) -> Vec<GenericNode> {
    vec![
        notrump_opening(params).into(),
        two_notrump_opening(params).into(),
        strong_two_clubs(params).into(),
        major_opening(params).into(),
        minor_opening(params).into(),
        three_level_preempt(params).into(),
    ]
}

/// The choices made between opening nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[ONE_NOTRUMP, TWO_NOTRUMP, STRONG_TWO_CLUBS, MAJOR_OPENING, MINOR_OPENING]),
        // Its HCP keep it apart from the one-level openings; only the weak
        // twos share hands with it, and their packages prefer it.
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(params: &Params) -> Authored {
    Authored::new(nodes(params), discriminators())
}
