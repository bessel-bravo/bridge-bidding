//! After Leo's weak twos are asked with 2NT (15+, game curious): responder
//! places the contract.
//!
//! - The multi 2♦-2NT: 3♣/3♦ are minimums in hearts/spades, 3♥/3♠ maximums.
//! - 2♥ or 2♠ (five-four)-2NT: opener with a minimum (6-8) bids the side suit
//!   at the 3 level; with a maximum (9-11), 3 of the major.
//!
//! Responder then bids game in a fit or 3NT with game values, and over a
//! minimum signs off in 3 of opener's major without them.  Opposite a maximum
//! 15+ is always game values; opposite a minimum it takes 17.

use super::major_games::after;
use crate::abstractions::knowledge::fit;
use crate::abstractions::vocabulary::{at_least, hcp};
use crate::constraint::{Pred, all, always};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
    longest_then_higher,
};
use crate::system::available::{Available, has_bid, opening_was, role};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use contract_bridge::Strain;

const MAJOR: Goal = Goal::MajorGame;
const NOTRUMP: Goal = Goal::NotrumpGame;

/// Game values opposite a 6-8 minimum
fn game_opposite_minimum() -> Pred {
    hcp(17..)
}

const MULTI_MINIMUMS: [&str; 2] = ["multi ask: minimum hearts", "multi ask: minimum spades"];
const MULTI_MAXIMUMS: [&str; 2] = ["multi ask: maximum hearts", "multi ask: maximum spades"];

/// Over a multi minimum: 3 of opener's major, without game values
fn multi_sign_off(name: &str, answer: &str, strain: Strain) -> FixedNode {
    GenericNode::new(name)
        .notes("Under 17 HCP: no game opposite a minimum.")
        .available(after(Role::Responder, &[answer]))
        .bid(3, strain)
        .when(hcp(..=16))
}

/// Game in the fit after any answer, with game values
fn game_in_the_fit(name: &str, answers: &[&str], values: fn() -> Pred, order: Vec<SuitDiscriminator>) -> SuitedNode {
    GenericNode::new(name)
        .notes("A fit in opener's major, with game values.")
        .available(after(Role::Responder, answers))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(move |suit| all(vec![values(), fit(suit)]))
        .discriminate_suits(order)
        .to_play(MAJOR)
}

/// 3NT after any answer, with game values and no fit
fn notrump_game(name: &str, answers: &[&str], values: Pred) -> FixedNode {
    GenericNode::new(name)
        .notes("Game values without a fit.")
        .available(after(Role::Responder, answers))
        .bid(3, Strain::Notrump)
        .when(values)
        .to_play(NOTRUMP)
}

// ---------------------------------------------------------------------------
// The five-four 2♥ and 2♠

/// 2NT over 2♥ or 2♠: 15+, asking
#[must_use]
pub fn five_four_ask() -> FixedNode {
    GenericNode::new("five-four ask")
        .notes("15+ HCP: game curious. Opener shows a minimum's side suit, or a maximum.")
        .available(role(Role::Responder).and(opening_was("weak five-four")).and(!has_bid(Who::Me)))
        .bid(2, Strain::Notrump)
        .when(hcp(15..))
        .forcing(Forcing::OneRound)
        .artificial()
}

fn after_five_four_ask() -> Available {
    after(Role::Opener, &["five-four ask"])
}

/// Over the ask, a minimum: the side suit at the 3 level
#[must_use]
pub fn five_four_minimum() -> SuitedNode {
    GenericNode::new("five-four ask: minimum")
        .notes("6-8 HCP: the four-card side suit.")
        .available(after_five_four_ask())
        .for_each_suit(SuitRole::Unbid)
        .bid(3, SUIT)
        .when(|suit| all(vec![hcp(6..=8), at_least(suit, 4)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// Over the ask, a maximum: 3 of the major
#[must_use]
pub fn five_four_maximum() -> SuitedNode {
    GenericNode::new("five-four ask: maximum")
        .notes("9-11 HCP.")
        .available(after_five_four_ask())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|_| hcp(9..=11))
}

/// Over a five-four minimum: 3 of opener's major without game values
#[must_use]
pub fn five_four_sign_off() -> SuitedNode {
    GenericNode::new("five-four minimum: 3M")
        .notes("Under 17 HCP: no game opposite a minimum.")
        .available(after(Role::Responder, &["five-four ask: minimum"]))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(3, SUIT)
        .when(|_| hcp(..=16))
}

// ---------------------------------------------------------------------------

fn longest() -> Vec<SuitDiscriminator> {
    vec![SuitDiscriminator::longest()]
}

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        multi_sign_off("multi minimum: 3♥", "multi ask: minimum hearts", Strain::Hearts).into(),
        multi_sign_off("multi minimum: 3♠", "multi ask: minimum spades", Strain::Spades).into(),
        game_in_the_fit("multi minimum: game in the fit", &MULTI_MINIMUMS, game_opposite_minimum, longest()).into(),
        game_in_the_fit("multi maximum: game in the fit", &MULTI_MAXIMUMS, always, longest()).into(),
        notrump_game("multi minimum: 3NT", &MULTI_MINIMUMS, game_opposite_minimum()).into(),
        notrump_game("multi maximum: 3NT", &MULTI_MAXIMUMS, always()).into(),
        five_four_ask().into(),
        five_four_minimum().into(),
        five_four_maximum().into(),
        five_four_sign_off().into(),
        game_in_the_fit("five-four minimum: game in the fit", &["five-four ask: minimum"], game_opposite_minimum, longest_then_higher())
            .into(),
        game_in_the_fit("five-four maximum: game in the fit", &["five-four ask: maximum"], always, longest()).into(),
        notrump_game("five-four minimum: 3NT", &["five-four ask: minimum"], game_opposite_minimum()).into(),
        notrump_game("five-four maximum: 3NT", &["five-four ask: maximum"], always()).into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![Discriminator::prefer(
        "weak twos: the fit before 3NT",
        &[
            "multi minimum: game in the fit",
            "multi maximum: game in the fit",
            "five-four minimum: game in the fit",
            "five-four maximum: game in the fit",
        ],
        &["multi minimum: 3NT", "multi maximum: 3NT", "five-four minimum: 3NT", "five-four maximum: 3NT"],
    )]
}

