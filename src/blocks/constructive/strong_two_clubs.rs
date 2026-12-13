//! After the strong 2♣ opening, uncontested (agreed 2026-12-11; control
//! responses 2026-12-12).
//!
//! Responder's first bid shows controls (A=2, K=1), step by step:
//!
//! | Bid | Controls | Meaning |
//! |-----|----------|---------|
//! | 2♦  | 0-1      | waiting / negative, one round forcing |
//! | 2♥  | 2        | positive, game forcing |
//! | 2♠  | 3        | positive, game forcing |
//! | 2NT | 4        | positive, game forcing |
//! | 3♣  | 5+       | positive, game forcing |
//!
//! Every response is artificial: none shows a suit, and shape plays no
//! part.  The controls are read from the controls layer
//! ([`Layer::Controls`](crate::abstractions::state::Layer::Controls)),
//! entered only at responder's first bid (every node here that reads it is
//! on offer only there), so no other position pays for it.  The responses'
//! calls keep the line in the layer, as the key-card ask's do, but only to
//! the next player: the opponents' calls there read no controls, so they go
//! back to the base, and opener rebids there.
//!
//! These replace the natural positives (2♥/2♠/3♣/3♦ with five, 2NT with
//! both minors, a positive standing in as 7+ HCP).  The two can't share the
//! 2♥-3♣ bids, and the control steps are the cleaner of the two: they
//! partition every hand by one fact, with no shape exceptions (4-4-4-1 and
//! balanced positives, both waiting before), and they are what slam
//! decisions opposite a 22+ hand turn on.  Responder's suit comes later
//! (TODO: responder's own suit after opener's rebid).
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
//! Opener over a control response (game forcing): a suit as over 2♦, at the
//! cheapest level, else notrump at the cheapest level.
//!
//! From there the generic continuations take over by what's been shown:
//! responder confirms a major fit at the 3 level (the 2/1 node), the key-card
//! ask follows a major agreed with 28 between us, and the generic games end
//! every line (game values at 22, [`games::margin`](crate::blocks::games::margin)).
//! TODO: cue bidding (no cue-bid nodes exist yet; the controls layer records
//! first- and second-round control per suit for it), responder's own suit
//! after opener's, and opener's sixth card after 3NT.

use crate::system::view::Stage;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, controls, shape};
use crate::constraint::{Pred, always};
use crate::system::author::{
    Authored, Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::available::{Available, after};
use crate::system::view::Role;
use contract_bridge::{Strain, Suit};
use super::openings::STRONG_TWO_CLUBS;

/// Responder's 2♦: 0-1 controls, waiting
pub const WAITING: &str = "2♣: waiting 2♦";
/// Responder's 2♥: two controls
pub const TWO_CONTROLS: &str = "2♣: 2♥ two controls";
/// Responder's 2♠: three controls
pub const THREE_CONTROLS: &str = "2♣: 2♠ three controls";
/// Responder's 2NT: four controls
pub const FOUR_CONTROLS: &str = "2♣: 2NT four controls";
/// Responder's 3♣: five or more controls
pub const FIVE_CONTROLS: &str = "2♣: 3♣ five+ controls";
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

/// Responder's positives: two or more controls
pub const POSITIVES: [&str; 4] = [TWO_CONTROLS, THREE_CONTROLS, FOUR_CONTROLS, FIVE_CONTROLS];

/// Opener's rebids showing a suit: what responder confirms a fit in
pub const OPENER_SUIT_REBIDS: [&str; 2] = [OPENER_SUIT, OPENER_MINOR];

fn responding() -> Available {
    after(Role::Responder, &[STRONG_TWO_CLUBS])
}

/// A control response: artificial, read in the controls layer
fn control_response(name: &str, notes: &str, level: u8, strain: Strain, counts: impl IntoIterator<Item = u8>) -> FixedNode {
    GenericNode::new(name)
        .stage(Stage::Responding)
        .notes(notes)
        .available(responding())
        .bid(level, strain)
        .when(controls(counts))
        .artificial()
        .controls()
}

/// 2♦: 0-1 controls, waiting
#[must_use]
pub fn waiting() -> FixedNode {
    control_response(WAITING, "Waiting: 0-1 controls (A=2, K=1). One round forcing.", 2, Strain::Diamonds, 0..=1)
        .forcing(Forcing::OneRound)
}

/// 2♥: two controls
#[must_use]
pub fn two_controls() -> FixedNode {
    control_response(TWO_CONTROLS, "Two controls (A=2, K=1): an ace, or two kings. Game forcing.", 2, Strain::Hearts, [2])
        .forcing(Forcing::Game)
}

/// 2♠: three controls
#[must_use]
pub fn three_controls() -> FixedNode {
    control_response(THREE_CONTROLS, "Three controls (A=2, K=1). Game forcing.", 2, Strain::Spades, [3]).forcing(Forcing::Game)
}

/// 2NT: four controls
#[must_use]
pub fn four_controls() -> FixedNode {
    control_response(FOUR_CONTROLS, "Four controls (A=2, K=1). Game forcing.", 2, Strain::Notrump, [4]).forcing(Forcing::Game)
}

/// 3♣: five or more controls
#[must_use]
pub fn five_controls() -> FixedNode {
    control_response(FIVE_CONTROLS, "Five or more controls (A=2, K=1). Game forcing.", 3, Strain::Clubs, 5..=12)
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
/// Not over 3♣ (five+ controls), where clubs would go past 3NT to 4♣ with
/// nothing after it (TODO: minor games).  A major comes first.
#[must_use]
pub fn opener_minor() -> SuitedNode {
    GenericNode::new(OPENER_MINOR)
        .stage(Stage::Continuation)
        .notes("Six or more in a minor, at the cheapest level, below 3NT. Game forcing. A five-card major comes first.")
        .available(over_waiting().or(after(Role::Opener, &[TWO_CONTROLS, THREE_CONTROLS, FOUR_CONTROLS])))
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
        two_controls().into(),
        three_controls().into(),
        four_controls().into(),
        five_controls().into(),
        opener_notrump().into(),
        opener_suit().into(),
        opener_minor().into(),
        opener_other().into(),
        opener_notrump_over_positive().into(),
    ]
}

/// The choices between these nodes
///
/// The control responses partition every hand, so none is needed between
/// them.
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[OPENER_NOTRUMP, OPENER_SUIT, OPENER_MINOR, OPENER_OTHER])
            .named("2♣-2♦: balanced, then a suit, then 3NT"),
        Discriminator::in_order(&[OPENER_SUIT, OPENER_MINOR, OPENER_NOTRUMP_OVER_POSITIVE])
            .named("2♣ positive: a suit, then notrump"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(nodes(), discriminators())
}
