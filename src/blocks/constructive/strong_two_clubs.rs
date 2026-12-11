//! After the strong 2♣ opening, uncontested (agreed 2026-12-11).
//!
//! Responder's first bid:
//!
//! - **2♦**: waiting.  Anything without a positive: under 2 controls, any
//!   balanced hand, and the unbalanced positives with no five-card suit
//!   (4-4-4-1, say).
//! - **2NT**: 5-5 in the minors, positive.
//! - **2♥, 2♠, 3♣, 3♦**: five or more, positive.  With two, the longer, then
//!   the higher-ranking.
//!
//! "Positive" is meant as 2+ controls (A=2, K=1), but the hidden base
//! records no controls: only the key-card layer knows the aces, and it knows
//! one major's king.  So it's stood in for by HCP ([`Params::positive`],
//! 7+: an ace and a king, the fewest HCP that make two controls with
//! something else).  TODO: a controls layer, like the key-card one.
//!
//! Opener over 2♦, the first that applies:
//!
//! 1. 2NT: balanced (the 2♣ opening proves 24+).  The notrump system is on,
//!    as over a 2NT opening: Stayman and transfers, then the generic games.
//!    Responder can't pass: 24 proven with 27 possible is game.
//! 2. 2♥, 2♠ with five or more; 3♣, 3♦ with six or more (longest, then
//!    higher): game forcing.
//! 3. 3NT: every other hand.  TODO: clunky (a 4-4-4-1 or a 5-4 with a
//!    five-card minor ends here); work it through with Leo.
//!
//! Opener over a positive (game forcing): raise with a fit, else a suit as
//! over 2♦, else notrump at the cheapest level.
//!
//! From there the generic continuations take over by what's been shown:
//! responder confirms a major fit at the 3 level (the 2/1 node), the key-card
//! ask follows a major agreed with 28 between us, and the generic games end
//! every line (game values at 22, [`games::margin`](crate::blocks::games::margin)).
//! TODO: cue bidding (no cue-bid nodes exist yet), responder's own suit
//! after opener's, and opener's sixth card after 3NT.

use crate::abstractions::knowledge::fit;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{Points, at_least, longer, shape};
use crate::constraint::{Pred, all, always, never, not};
use crate::system::author::{
    Authored, Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::available::{Available, after};
use crate::system::view::Role;
use contract_bridge::{Strain, Suit};
use super::openings::STRONG_TWO_CLUBS;

/// Responder's waiting 2♦
pub const WAITING: &str = "2♣: waiting 2♦";
/// Responder's 2NT: both minors
pub const MINORS: &str = "2♣: 2NT minors";
/// Responder's 2♥ or 2♠
pub const POSITIVE_MAJOR: &str = "2♣: positive major";
/// Responder's 3♣ or 3♦
pub const POSITIVE_MINOR: &str = "2♣: positive minor";
/// Opener's 2NT over 2♦: balanced, notrump system on
pub const OPENER_NOTRUMP: &str = "2♣-2♦: 2NT";
/// Opener's suit
pub const OPENER_SUIT: &str = "2♣: opener's suit";
/// Opener's minor
pub const OPENER_MINOR: &str = "2♣: opener's minor";
/// Opener's 3NT over 2♦: everything else
pub const OPENER_OTHER: &str = "2♣-2♦: 3NT";
/// Opener raising a positive
pub const OPENER_RAISE: &str = "2♣: raise the positive";
/// Opener's notrump over a positive
pub const OPENER_NOTRUMP_OVER_POSITIVE: &str = "2♣: notrump over a positive";

/// Responder's positives
const POSITIVES: [&str; 3] = [MINORS, POSITIVE_MAJOR, POSITIVE_MINOR];

/// Opener's rebids showing a suit: what responder confirms a fit in
pub const OPENER_SUIT_REBIDS: [&str; 2] = [OPENER_SUIT, OPENER_MINOR];

/// This block's parameters
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// A positive response: stands in for 2+ controls
    pub positive: Points,
}

impl Default for Params {
    /// 7+ HCP
    fn default() -> Self {
        Self { positive: Points::from(7) }
    }
}

fn responding() -> Available {
    after(Role::Responder, &[STRONG_TWO_CLUBS])
}

/// An unbalanced positive
fn positive(params: &Params) -> Pred {
    all(vec![params.positive.hands(), not(shape(ShapeClass::Balanced))])
}

/// 2♦: waiting, every hand without a positive
#[must_use]
pub fn waiting() -> FixedNode {
    GenericNode::new(WAITING)
        .notes("Waiting: under 2 controls, or balanced, or no five-card suit to show.")
        .available(responding())
        .bid(2, Strain::Diamonds)
        .when(always())
        .forcing(Forcing::OneRound)
        .artificial()
}

/// 2NT: 5-5 in the minors, positive
#[must_use]
pub fn minors(params: &Params) -> FixedNode {
    GenericNode::new(MINORS)
        .notes(format!("5-5 in the minors, {} HCP (standing in for 2+ controls).", params.positive))
        .available(responding())
        .bid(2, Strain::Notrump)
        .when(all(vec![positive(params), at_least(Suit::Clubs, 5), at_least(Suit::Diamonds, 5)]))
        .forcing(Forcing::Game)
        .artificial()
}

fn positive_suit(name: &str, role: SuitRole, level: u8, params: &Params) -> SuitedNode {
    let positive = positive(params);
    GenericNode::new(name)
        .notes(format!("Five or more, {} HCP (standing in for 2+ controls). Game forcing.", params.positive))
        .available(responding())
        .for_each_suit(role)
        .bid(level, SUIT)
        .when(move |suit| all(vec![positive.clone(), at_least(suit, 5)]))
        .discriminate_suits(longest_then_higher())
        .forcing(Forcing::Game)
}

/// 2♥ or 2♠: five or more, positive
#[must_use]
pub fn positive_major(params: &Params) -> SuitedNode {
    positive_suit(POSITIVE_MAJOR, SuitRole::Major, 2, params)
}

/// 3♣ or 3♦: five or more, positive
#[must_use]
pub fn positive_minor(params: &Params) -> SuitedNode {
    positive_suit(POSITIVE_MINOR, SuitRole::Minor, 3, params)
}

// ---------------------------------------------------------------------------
// Opener's rebid

fn over_waiting() -> Available {
    after(Role::Opener, &[WAITING])
}

fn over_positive() -> Available {
    after(Role::Opener, &POSITIVES)
}

/// Long enough to show: five in a major, six in a minor
fn showable(suit: Suit) -> Pred {
    at_least(suit, if matches!(suit, Suit::Hearts | Suit::Spades) { 5 } else { 6 })
}

/// 2NT over 2♦: balanced; the notrump system is on
#[must_use]
pub fn opener_notrump() -> FixedNode {
    GenericNode::new(OPENER_NOTRUMP)
        .notes("Balanced (24+, from the opening). The notrump system is on, as over a 2NT opening.")
        .available(over_waiting())
        .bid(2, Strain::Notrump)
        .when(shape(ShapeClass::Balanced))
}

/// A suit at the cheapest level: five in a major, six in a minor
#[must_use]
pub fn opener_suit() -> SuitedNode {
    GenericNode::new(OPENER_SUIT)
        .notes("Five or more in a major, at the cheapest level. Game forcing.")
        .available(over_waiting().or(over_positive()))
        .for_each_suit(SuitRole::Any)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(showable)
        .discriminate_suits(longest_then_higher())
        .forcing(Forcing::Game)
}

/// Opener's minor, at the cheapest level: six or more
///
/// Not over responder's positive minor, where it would go past 3NT to 4m
/// with nothing after it (TODO: minor games).  A major comes first.
#[must_use]
pub fn opener_minor() -> SuitedNode {
    GenericNode::new(OPENER_MINOR)
        .notes("Six or more in a minor, at the cheapest level, below 3NT. Game forcing. A five-card major comes first.")
        .available(over_waiting().or(after(Role::Opener, &[MINORS, POSITIVE_MAJOR])))
        .for_each_suit(SuitRole::Any)
        .within(SuitRole::Minor)
        .bid_cheapest(SUIT)
        .when(showable)
        // Six-six in the minors: the higher.  Longer never decides, since
        // a 7-6 would show the seven-card suit either way.
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
        .forcing(Forcing::Game)
}

/// 3NT over 2♦: every other hand
///
/// TODO: clunky; work through with Leo.
#[must_use]
pub fn opener_other() -> FixedNode {
    GenericNode::new(OPENER_OTHER)
        .notes("Not balanced, and no five-card major or six-card minor. TODO: clunky; work through with Leo.")
        .available(over_waiting())
        .bid(3, Strain::Notrump)
        .when(always())
}

/// Raise partner's positive: a proven fit
#[must_use]
pub fn opener_raise() -> SuitedNode {
    GenericNode::new(OPENER_RAISE)
        .notes("A fit in responder's major: raise it, cheapest. TODO: minor fits, once there are minor games.")
        .available(over_positive())
        .for_each_suit(SuitRole::Any)
        // A minor raise goes past 3NT to 4m, where nothing reaches game.
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(fit)
        // An eight-card suit is a fit on its own: the longer.
        .discriminate_suits(vec![SuitDiscriminator::longest()])
}

/// Notrump at the cheapest level over a positive: no fit, no suit to show
#[must_use]
pub fn opener_notrump_over_positive() -> FixedNode {
    GenericNode::new(OPENER_NOTRUMP_OVER_POSITIVE)
        .notes("No fit and no suit to show: notrump, cheapest.")
        .available(over_positive())
        .bid_cheapest(Strain::Notrump)
        .when(always())
}

/// Every node here
#[must_use]
pub fn nodes(params: &Params) -> Vec<GenericNode> {
    vec![
        waiting().into(),
        minors(params).into(),
        positive_major(params).into(),
        positive_minor(params).into(),
        opener_notrump().into(),
        opener_suit().into(),
        opener_minor().into(),
        opener_other().into(),
        opener_raise().into(),
        opener_notrump_over_positive().into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::new("2♣ positive: the longest suit", &[POSITIVE_MAJOR, POSITIVE_MINOR], |x, y| {
            match (x.suit(), y.suit()) {
                (Some(x), Some(y)) => longer(x, y),
                _ => never(),
            }
        }),
        Discriminator::in_order(&[MINORS, POSITIVE_MAJOR, POSITIVE_MINOR, WAITING])
            .named("2♣: both minors, then the higher suit, then waiting"),
        Discriminator::in_order(&[OPENER_NOTRUMP, OPENER_SUIT, OPENER_MINOR, OPENER_OTHER])
            .named("2♣-2♦: balanced, then a suit, then 3NT"),
        Discriminator::in_order(&[OPENER_RAISE, OPENER_SUIT, OPENER_MINOR, OPENER_NOTRUMP_OVER_POSITIVE])
            .named("2♣ positive: a fit, then a suit, then notrump"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(params: &Params) -> Authored {
    Authored::new(nodes(params), discriminators())
}
