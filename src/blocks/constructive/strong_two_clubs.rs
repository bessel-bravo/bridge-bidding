//! After the strong 2♣ opening, uncontested (agreed 2026-12-11; control
//! responses 2026-12-12).
//!
//! Responder's first bid (agreed 2026-12-27, replacing the control steps):
//! a natural positive needs a long suit and 2+ controls (A=2, K=1: an ace
//! or two kings); every other hand waits.
//!
//! | Bid | Hands | Meaning |
//! |-----|-------|---------|
//! | 2♦  | no five-card major, six-card minor or 5-5 minors, or 0-1 controls | waiting, one round forcing |
//! | 2♥, 2♠ | 5+ cards, 2+ controls | positive, game forcing |
//! | 2NT | 5-5 or more in the minors, 2+ controls | positive, game forcing |
//! | 3♣, 3♦ | 6+ cards, 2+ controls | positive, game forcing |
//!
//! Between positives: a five-card major first (6♣-5♥: 2♥; 5-5 in the
//! majors: 2♠), then 2NT with both minors.
//! The controls are read from the slam layer
//! ([`Layer::Slam`](crate::abstractions::state::Layer::Slam)), entered only
//! at responder's first bid; the opponents' calls after it read no
//! controls, so they go back to the base, and opener rebids there.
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
//! Opener over a positive (game forcing): three of responder's major with
//! three or more; else a suit as over 2♦, at the cheapest level; else
//! notrump at the cheapest level.
//!
//! From there the generic continuations take over by what's been shown:
//! responder confirms a major fit at the 3 level (the 2/1 node), the key-card
//! ask follows a major agreed with 28 between us, and the generic games end
//! every line (game values at 22, [`games::margin`](crate::blocks::games::margin)).
//! TODO: cue bidding (no cue-bid nodes exist yet; the slam layer records
//! first- and second-round control per suit for it), responder's own suit
//! after opener's, and opener's sixth card after 3NT.

use crate::system::view::Stage;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::knowledge::fit;
use crate::abstractions::vocabulary::{at_least, controls, shape};
use crate::constraint::{Pred, all, always, any, not};
use crate::system::author::{
    Authored, Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::available::{Available, after};
use crate::system::view::Role;
use contract_bridge::{Strain, Suit};
use super::openings::STRONG_TWO_CLUBS;

/// Responder's 2♦: waiting
pub const WAITING: &str = "2♣: waiting 2♦";
/// Responder's 2♥ or 2♠: five or more, two or more controls
pub const MAJOR_POSITIVE: &str = "2♣: positive major";
/// Responder's 3♣ or 3♦: six or more, two or more controls
pub const MINOR_POSITIVE: &str = "2♣: positive minor";
/// Responder's 2NT: five-five in the minors, two or more controls
pub const MINORS_POSITIVE: &str = "2♣: 2NT both minors";
/// Opener's raise of responder's positive major
pub const OPENER_RAISE: &str = "2♣: raise the positive major";
/// Opener's 2NT over 2♦: balanced, notrump system on
pub const OPENER_NOTRUMP: &str = "2♣-2♦: 2NT";
/// Opener's suit
pub const OPENER_SUIT: &str = "2♣: opener's suit";
/// Opener's minor
pub const OPENER_MINOR: &str = "2♣: opener's minor";
/// Opener's 3NT over 2♦: everything else
pub const OPENER_OTHER: &str = "2♣-2♦: 3NT";
/// Opener's notrump over a positive
pub const OPENER_NOTRUMP_OVER_POSITIVE: &str = "2♣: notrump over a positive";

/// Responder's positives: game forcing
pub const POSITIVES: [&str; 3] = [MAJOR_POSITIVE, MINOR_POSITIVE, MINORS_POSITIVE];

/// Opener's rebids showing a suit: what responder confirms a fit in
pub const OPENER_SUIT_REBIDS: [&str; 2] = [OPENER_SUIT, OPENER_MINOR];

fn responding() -> Available {
    after(Role::Responder, &[STRONG_TWO_CLUBS])
}

/// An ace or two kings: two or more controls (A=2, K=1)
fn good_controls() -> Pred {
    controls(2..=12)
}

/// A positive's shape: a five-card major, a six-card minor, or 5-5 minors
fn positive_shape() -> Pred {
    any(vec![
        at_least(Suit::Hearts, 5),
        at_least(Suit::Spades, 5),
        at_least(Suit::Diamonds, 6),
        at_least(Suit::Clubs, 6),
        both_minors(),
    ])
}

fn both_minors() -> Pred {
    all(vec![at_least(Suit::Clubs, 5), at_least(Suit::Diamonds, 5)])
}

/// A positive: the shape and an ace or two kings (balanced or not: a
/// balanced five-card major bids it too)
fn positive(shape_needed: Pred) -> Pred {
    all(vec![good_controls(), shape_needed])
}

/// 2♦: waiting, every hand without a positive
#[must_use]
pub fn waiting() -> FixedNode {
    GenericNode::new(WAITING)
        .stage(Stage::Responding)
        .notes(
            "Waiting: no five-card major, six-card minor or five-five in the minors, or under an ace or two kings \
             (0-1 controls, A=2, K=1). One round forcing.",
        )
        .available(responding())
        .bid(2, Strain::Diamonds)
        .when(not(positive(positive_shape())))
        .artificial()
        .controls()
        .forcing(Forcing::OneRound)
}

/// 2♥ or 2♠: five or more, an ace or two kings
#[must_use]
pub fn major_positive() -> SuitedNode {
    GenericNode::new(MAJOR_POSITIVE)
        .stage(Stage::Responding)
        .notes("Five or more in the major, an ace or two kings, balanced or not. Game forcing; before a minor.")
        .available(responding())
        .for_each_suit(SuitRole::Any)
        .within(SuitRole::Major)
        .bid(2, SUIT)
        .when(|suit| positive(at_least(suit, 5)))
        .discriminate_suits(longest_then_higher())
        .controls()
        .forcing(Forcing::Game)
}

/// 3♣ or 3♦: six or more, an ace or two kings
#[must_use]
pub fn minor_positive() -> SuitedNode {
    GenericNode::new(MINOR_POSITIVE)
        .stage(Stage::Responding)
        .notes("Six or more in the minor, an ace or two kings. Game forcing. Five-five in the minors bids 2NT.")
        .available(responding())
        .for_each_suit(SuitRole::Any)
        .within(SuitRole::Minor)
        .bid(3, SUIT)
        .when(|suit| positive(at_least(suit, 6)))
        // Six-six bids 2NT; the pair still needs an order.
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
        .controls()
        .forcing(Forcing::Game)
}

/// 2NT: five-five or more in the minors, an ace or two kings
#[must_use]
pub fn minors_positive() -> FixedNode {
    GenericNode::new(MINORS_POSITIVE)
        .stage(Stage::Responding)
        .notes("Five or more in both minors, an ace or two kings. Game forcing.")
        .available(responding())
        .bid(2, Strain::Notrump)
        .when(positive(both_minors()))
        .controls()
        .forcing(Forcing::Game)
}

// ---------------------------------------------------------------------------
// Opener's rebid

fn over_waiting() -> Available {
    after(Role::Opener, &[WAITING])
}

fn over_positive() -> Available {
    after(Role::Opener, &POSITIVES)
}

/// Three of responder's positive major with three or more: the fit agreed,
/// game forced, so the key-card ask can follow
#[must_use]
pub fn opener_raise() -> SuitedNode {
    GenericNode::new(OPENER_RAISE)
        .stage(Stage::Continuation)
        .notes("Three or more in responder's major: raise it to three. Game forcing; the fit is agreed.")
        .available(after(Role::Opener, &[MAJOR_POSITIVE]))
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(fit)
        .forcing(Forcing::Game)
}

/// Long enough to show: five in a major, six in a minor
fn showable(suit: Suit) -> Pred {
    at_least(suit, if matches!(suit, Suit::Hearts | Suit::Spades) { 5 } else { 6 })
}
/// 2NT over 2♦: balanced; the notrump system is on
#[must_use]
pub fn opener_notrump() -> FixedNode {
    GenericNode::new(OPENER_NOTRUMP)
        .stage(Stage::Continuation)
        .notes("Balanced (24+, from the opening). The notrump system is on, as over a 2NT opening.")
        .available(over_waiting())
        .bid(2, Strain::Notrump)
        .when(shape(ShapeClass::Balanced))
}

/// A suit at the cheapest level: five in a major, six in a minor
#[must_use]
pub fn opener_suit() -> SuitedNode {
    GenericNode::new(OPENER_SUIT)
        .stage(Stage::Continuation)
        .notes("Five or more in a major responder hasn't bid, at the cheapest level. Game forcing.")
        .available(over_waiting().or(over_positive()))
        // Responder's major is raised instead (`OPENER_RAISE`).
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(showable)
        .discriminate_suits(longest_then_higher())
        .forcing(Forcing::Game)
}

/// Opener's minor, at the cheapest level: six or more
///
/// Not over a minor positive, where clubs would go past 3NT to 4♣ with
/// nothing after it (TODO: minor games, and opener's other minor there).
/// A major comes first.
#[must_use]
pub fn opener_minor() -> SuitedNode {
    GenericNode::new(OPENER_MINOR)
        .stage(Stage::Continuation)
        .notes("Six or more in a minor, at the cheapest level, below 3NT. Game forcing. A five-card major comes first.")
        .available(over_waiting().or(after(Role::Opener, &[MAJOR_POSITIVE, MINORS_POSITIVE])))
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
        .stage(Stage::Continuation)
        .notes("Not balanced, and no five-card major or six-card minor. TODO: clunky; work through with Leo.")
        .available(over_waiting())
        .bid(3, Strain::Notrump)
        .when(always())
        // Basically 5-4 in the minors: accepted as it is.
        .book_game()
}

/// Notrump at the cheapest level over a positive: no suit to show
#[must_use]
pub fn opener_notrump_over_positive() -> FixedNode {
    GenericNode::new(OPENER_NOTRUMP_OVER_POSITIVE)
        .stage(Stage::Continuation)
        .notes("No suit to show: notrump, cheapest.")
        .available(over_positive())
        .bid_cheapest(Strain::Notrump)
        .when(always())
}

/// Every node here
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        waiting().into(),
        major_positive().into(),
        minor_positive().into(),
        minors_positive().into(),
        opener_raise().into(),
        opener_notrump().into(),
        opener_suit().into(),
        opener_minor().into(),
        opener_other().into(),
        opener_notrump_over_positive().into(),
    ]
}

/// The choices between these nodes
///
/// Waiting and the positives partition every hand.  Between positives,
/// a five-card major first, then 2NT with both minors.
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[MINORS_POSITIVE, MINOR_POSITIVE]).named("2♣ positive: 2NT with both minors first"),
        Discriminator::in_order(&[MAJOR_POSITIVE, MINOR_POSITIVE]).named("2♣ positive: a five-card major first"),
        Discriminator::in_order(&[OPENER_RAISE, OPENER_SUIT, OPENER_MINOR, OPENER_NOTRUMP_OVER_POSITIVE])
            .named("2♣ positive: raise the major first"),
        Discriminator::in_order(&[OPENER_NOTRUMP, OPENER_SUIT, OPENER_MINOR, OPENER_OTHER])
            .named("2♣-2♦: balanced, then a suit, then 3NT"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(nodes(), discriminators())
}
