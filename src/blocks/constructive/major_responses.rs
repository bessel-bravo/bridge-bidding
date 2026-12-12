//! Responding to a major opening: generic nodes over the opening suit.
//!
//! Each node is available to responder's first bid after partner opened with a
//! major opening.  "The opening suit" is whichever major partner opened.  The
//! raises, 1NT forcing and Jacoby never overlap: four-card support always jump
//! raises, because the single raise promises exactly three.  A splinter binds
//! two suits: the short suit it bids, and opener's major it supports.

use crate::system::view::Stage;
use crate::system::author::{Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode};
use crate::system::available::{Available, has_bid, opening_was, passed_hand, role};
use crate::system::view::{Role, Who};
use super::strength::Bands;
use crate::abstractions::vocabulary::{at_least, exactly};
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

/// Responder's first bid after a major opening, not having passed before:
/// a passed hand raises with [Drury](super::passed_hand) instead
#[must_use]
pub fn unpassed_response_to_a_major() -> Available {
    first_response_to_a_major().and(!passed_hand(Who::Me))
}

/// 2 of opener's major: 6-10 with exactly 3 support
#[must_use]
pub fn single_raise(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(SINGLE_RAISE)
        .stage(Stage::Responding)
        .notes(format!("{} HCP with exactly three-card support. With four, jump raise.", bands.weak_response()))
        .available(unpassed_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, SUIT)
        .when(move |suit| all(vec![bands.weak_response().hands(), exactly(suit, 3)]))
}

/// 3 of opener's major: 6-10 with 4+ support
#[must_use]
pub fn jump_raise(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(JUMP_RAISE)
        .stage(Stage::Responding)
        .notes(format!("{} HCP with four-card or longer support.", bands.weak_response()))
        .available(unpassed_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.weak_response().hands(), at_least(suit, 4)]))
}

/// 1NT: 11-12 with 3+ support, or 6-12 without 3-card support
#[must_use]
pub fn notrump_response(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(FORCING_NOTRUMP)
        .stage(Stage::Responding)
        .notes(format!(
            "{} HCP with three-card or longer support, or {} HCP without three-card support.",
            bands.responder_invite,
            bands.limited_response()
        ))
        .available(first_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(1, Strain::Notrump)
        .forcing(Forcing::OneRound)
        .when(move |suit| {
            any(vec![
                all(vec![bands.responder_invite.hands(), at_least(suit, 3)]),
                all(vec![bands.limited_response().hands(), not(at_least(suit, 3))]),
            ])
        })
}

/// 2NT: 13+ with 4+ support, game forcing
#[must_use]
pub fn jacoby_two_notrump(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(JACOBY)
        .stage(Stage::Responding)
        .notes(format!("{} HCP with four-card or longer support for opener's major. Game forcing.", bands.responder_game_force))
        .available(unpassed_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, Strain::Notrump)
        .when(move |suit| all(vec![bands.responder_game_force.hands(), at_least(suit, 4)]))
        .forcing(Forcing::Game)
        .artificial()
}

/// A double jump in a short suit: 10-12, 4+ support for opener's major, a
/// singleton or void in the suit bid; with two short suits, the cheapest
///
/// It binds two suits: the short suit it bids, and opener's major.
#[must_use]
pub fn splinter(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    GenericNode::new(SPLINTER)
        .stage(Stage::Responding)
        .notes(format!(
            "{} HCP with 4+ support, and a singleton or void in the suit bid, as a double jump. \
             With two short suits, the cheapest splinter.",
            bands.splinter
        ))
        .available(unpassed_response_to_a_major())
        .for_each_suit(SuitRole::Unbid)
        .with_suit(SuitRole::OpeningSuit)
        .bid_jump(2, SUIT)
        .when(move |[short, major]| all(vec![bands.splinter.hands(), at_least(major, 4), not(at_least(short, 2))]))
        .artificial()
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// Every response node
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    let bands = *bands;
    vec![
        single_raise(&bands).into(),
        jump_raise(&bands).into(),
        notrump_response(&bands).into(),
        jacoby_two_notrump(&bands).into(),
        splinter(&bands).into(),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), Vec::new())
}
