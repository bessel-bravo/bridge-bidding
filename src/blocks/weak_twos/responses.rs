//! After Leo's weak twos are asked with 2NT (15+, game curious): responder
//! places the contract.
//!
//! - The multi 2♦-2NT: 3♣/3♦ are minimums in hearts/spades, 3♥/3♠ maximums.
//! - 2♥ or 2♠ (five-four)-2NT: opener with a minimum (6-8) bids the side suit
//!   at the 3 level; with a maximum (9-11), 3 of the major.
//!
//! Responder then bids game in a fit or 3NT with game values, and over a
//! minimum signs off in 3 of opener's major without them.  Opposite a maximum
//! 15+ is always game values; opposite a minimum it takes 18 (24 combined).

use crate::system::view::Stage;
use crate::system::available::after;
use crate::abstractions::vocabulary::{at_least, points};
use crate::abstractions::knowledge::game_values;
use crate::constraint::{all, not};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
};
use crate::system::available::{Available, has_bid, opening_was, role};
use crate::system::view::{Role, Who};
use contract_bridge::Strain;
use crate::blocks::weak_twos::openings::{Params, WEAK_FIVE_FOUR};
use crate::blocks::competitive::first_answers::WEAK_TWO_PENALTY_DOUBLE;
use crate::blocks::games::MULTI_ASK_MAXIMUM_HEARTS;
use crate::blocks::games::MULTI_ASK_MAXIMUM_SPADES;
use crate::blocks::games::MULTI_ASK_MINIMUM_HEARTS;
use crate::blocks::games::MULTI_ASK_MINIMUM_SPADES;

/// The node 'multi minimum: 3♥'
pub const MULTI_MINIMUM_THREE_HEARTS: &str = "multi minimum: 3♥";
/// The node 'multi minimum: 3♠'
pub const MULTI_MINIMUM_THREE_SPADES: &str = "multi minimum: 3♠";

/// The node 'five-four ask'
pub const FIVE_FOUR_ASK: &str = "five-four ask";
/// The node 'five-four minimum: 3M'
pub const FIVE_FOUR_MINIMUM_THREE_M: &str = "five-four minimum: 3M";

/// The node 'weak two: raise' (2M-3M)
pub const WEAK_TWO_RAISE: &str = "weak two: raise";
/// Its copy over their interference (2♥ (2♠) 3♥), in competitive support
pub const WEAK_TWO_RAISE_CONTESTED: &str = "weak two: raise (contested)";

/// The node 'five-four ask: maximum', for other blocks to follow
pub const FIVE_FOUR_MAXIMUM: &str = "five-four ask: maximum";
/// The node 'five-four ask: minimum', for other blocks to follow
pub const FIVE_FOUR_MINIMUM: &str = "five-four ask: minimum";

/// Over a multi minimum: 3 of opener's major, without game values
///
/// Written from game values, not a fixed range, so no hand falls between it
/// and game: "16 or fewer" left a 17 passing the artificial 3♣ (game takes 18).
fn multi_sign_off(name: &str, answer: &str, strain: Strain) -> FixedNode {
    GenericNode::new(name)
        .stage(Stage::Continuation)
        .notes("Without game values: 3 of opener's major, never a pass of the artificial answer.")
        .available(after(Role::Responder, &[answer]))
        .bid(3, strain)
        .when(not(game_values()))
}

// ---------------------------------------------------------------------------
// The raise

/// Partner's weak two in a major (Leo's five-four), my first bid
///
/// TODO: the natural weak twos too, once a system plays them (naming a node
/// no system has is a finding).
pub(crate) fn over_weak_two() -> Available {
    role(Role::Responder).and(opening_was(WEAK_FIVE_FOUR)).and(!has_bid(Who::Me))
}

/// The raise's range: 8-14 TP
pub const RAISE_MIN: u8 = 8;
/// The raise's top: below the 2NT ask (15+)
pub const RAISE_MAX: u8 = 14;

/// 2M-3M: 8-14 TP with three or more (agreed 2026-12-29, replacing the 0-10
/// barrage of 2026-12-13)
///
/// A fit (8+ opposite the five-four's five) with values but no game
/// interest: below the 2NT ask (15+); 0-7 with a fit passes 2M.  Also over
/// their interference (a copy in competitive support), beside the shared
/// competitive menu.
#[must_use]
pub fn raise() -> SuitedNode {
    GenericNode::new(WEAK_TWO_RAISE)
        .stage(Stage::Responding)
        .notes(format!("{RAISE_MIN}-{RAISE_MAX} TP with 3+ of partner's major: 3 of it. Below the 2NT ask."))
        .available(over_weak_two())
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| all(vec![points(RAISE_MIN..=RAISE_MAX), at_least(suit, 3)]))
        .contested()
}

// ---------------------------------------------------------------------------
// The five-four 2♥ and 2♠

/// 2NT over 2♥ or 2♠: 15+, asking
#[must_use]
pub fn five_four_ask(params: &Params) -> FixedNode {
    GenericNode::new(FIVE_FOUR_ASK)
        .stage(Stage::Responding)
        .notes(format!("{} HCP: game curious. Opener shows a minimum's side suit, or a maximum.", params.ask))
        .available(role(Role::Responder).and(opening_was(WEAK_FIVE_FOUR)).and(!has_bid(Who::Me)))
        .bid(2, Strain::Notrump)
        .when(params.ask.hands())
        .forcing(Forcing::OneRound)
        .artificial()
}

fn after_five_four_ask() -> Available {
    after(Role::Opener, &[FIVE_FOUR_ASK])
}

/// Over the ask, a minimum: the side suit at the 3 level
#[must_use]
pub fn five_four_minimum(params: &Params) -> SuitedNode {
    let minimum = params.minimum;
    GenericNode::new(FIVE_FOUR_MINIMUM)
        .stage(Stage::Continuation)
        .notes(format!("{minimum} HCP: the four-card side suit."))
        .available(after_five_four_ask())
        .for_each_suit(SuitRole::Unbid)
        // The side suit ranks below the major (2026-12-29).
        .within(SuitRole::BelowOpening)
        .bid(3, SUIT)
        .when(move |suit| all(vec![minimum.hands(), at_least(suit, 4)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// Over the ask, a maximum: 3 of the major
#[must_use]
pub fn five_four_maximum(params: &Params) -> SuitedNode {
    let maximum = params.maximum;
    GenericNode::new(FIVE_FOUR_MAXIMUM)
        .stage(Stage::Continuation)
        .notes(format!("{maximum} HCP."))
        .available(after_five_four_ask())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(move |_| maximum.hands())
}

/// Over a five-four minimum: 3 of opener's major without game values
#[must_use]
pub fn five_four_sign_off() -> SuitedNode {
    GenericNode::new(FIVE_FOUR_MINIMUM_THREE_M)
        .stage(Stage::Continuation)
        .notes("Without game values: 3 of opener's major.")
        .available(after(Role::Responder, &[FIVE_FOUR_MINIMUM]))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(3, SUIT)
        .when(|_| not(game_values()))
}

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
///
/// The weak twos' own numbers ([`Params`]) size the five-four's ask and answers.
pub fn nodes(params: &Params) -> Vec<GenericNode> {
    vec![
        multi_sign_off(MULTI_MINIMUM_THREE_HEARTS, MULTI_ASK_MINIMUM_HEARTS, Strain::Hearts).into(),
        multi_sign_off(MULTI_MINIMUM_THREE_SPADES, MULTI_ASK_MINIMUM_SPADES, Strain::Spades).into(),
        five_four_ask(params).into(),
        five_four_minimum(params).into(),
        five_four_maximum(params).into(),
        five_four_sign_off().into(),
    ]
    .into_iter()
    .chain(GenericNode::from(raise()).per_stage(&[
        (Stage::Responding, WEAK_TWO_RAISE),
        (Stage::CompetitiveSupport, WEAK_TWO_RAISE_CONTESTED),
    ]))
    .collect()
}

/// The choices between these nodes: with 6-6 in the majors, the multi's
/// answers show the lower (hearts) first
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        // A fit found: compete rather than defend (agreed 2026-12-29).
        Discriminator::prefer("weak two contested: raise before the penalty double", &[WEAK_TWO_RAISE, WEAK_TWO_RAISE_CONTESTED], &[WEAK_TWO_PENALTY_DOUBLE]),
        Discriminator::prefer("6-6: hearts first, minimum", &[MULTI_ASK_MINIMUM_HEARTS], &[MULTI_ASK_MINIMUM_SPADES]),
        Discriminator::prefer("6-6: hearts first, maximum", &[MULTI_ASK_MAXIMUM_HEARTS], &[MULTI_ASK_MAXIMUM_SPADES]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(params: &Params) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(params), discriminators())
}
