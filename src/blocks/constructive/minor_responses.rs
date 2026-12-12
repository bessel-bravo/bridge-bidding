//! Responses to a minor opening: raises and notrump.
//!
//! Each node is available to responder's first bid after partner opened with a
//! minor opening.

use crate::system::view::Stage;
use crate::system::author::{FixedNode, Forcing, GenericNode, SUIT, SuitRole, SuitedNode};
use crate::system::available::{Available, has_bid, opening_was, role};
use crate::system::view::{Role, Who};
use super::strength::Bands;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, shape};
use crate::constraint::all;
use contract_bridge::Strain;
use crate::blocks::constructive::openings::MINOR_OPENING;

/// The node '2NT over a minor'
pub const TWO_NT_OVER_A_MINOR: &str = "2NT over a minor";

/// The node '1NT over a minor', for other blocks to follow
pub const NOTRUMP_OVER_A_MINOR: &str = "1NT over a minor";
/// The node 'inverted minor', for other blocks to follow
pub const INVERTED_MINOR: &str = "inverted minor";
/// The node 'minor jump raise', for other blocks to follow
pub const MINOR_JUMP_RAISE: &str = "minor jump raise";

// TODO: 1m-4m: game forcing; details to come.
// TODO: 1m-3M: game forcing, with a semi-solid major.

/// Responder's first bid, after partner opened with a minor opening
fn first_response_to_a_minor() -> Available {
    role(Role::Responder)
        .and(opening_was(MINOR_OPENING))
        .and(!has_bid(Who::Me))
}

/// 2 of opener's minor: 11+, 4+ support
#[must_use]
pub fn inverted_minor(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(INVERTED_MINOR)
        .stage(Stage::Responding)
        .notes(format!("{} HCP with 4+ cards in opener's minor.", bands.invitational()))
        .available(first_response_to_a_minor())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, SUIT)
        .when(move |suit| all(vec![bands.invitational().hands(), at_least(suit, 4)]))
        .forcing(Forcing::OneRound)
}

/// 3 of opener's minor: 6-10, 5+ support
#[must_use]
pub fn minor_jump_raise(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(MINOR_JUMP_RAISE)
        .stage(Stage::Responding)
        .notes(format!("{} HCP with 5+ cards in opener's minor.", bands.weak_response()))
        .available(first_response_to_a_minor())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.weak_response().hands(), at_least(suit, 5)]))
}

/// 1NT over a minor: 6-10, any shape
///
/// A catch-all: Leo's minor order puts it below every suit bid, so it takes
/// the 6-10 hands with nothing else to say (6-10 with long clubs over 1♦,
/// say).  Might be refined later.
#[must_use]
pub fn one_notrump(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(NOTRUMP_OVER_A_MINOR)
        .stage(Stage::Responding)
        .notes(format!("{} HCP, any shape: whatever has no other response.", bands.weak_response()))
        .available(first_response_to_a_minor())
        .bid(1, Strain::Notrump)
        .when(bands.weak_response().hands())
}

/// 2NT over a minor: balanced, 11-12
#[must_use]
pub fn two_notrump(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(TWO_NT_OVER_A_MINOR)
        .stage(Stage::Responding)
        .notes(format!("Balanced, {} HCP.", bands.responder_invite))
        .available(first_response_to_a_minor())
        .bid(2, Strain::Notrump)
        .when(all(vec![bands.responder_invite(), shape(ShapeClass::Balanced)]))
        .invites(crate::system::goal::Goal::NotrumpGame)
}

/// Every minor response node
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    let bands = *bands;
    vec![
        inverted_minor(&bands).into(),
        minor_jump_raise(&bands).into(),
        one_notrump(&bands).into(),
        two_notrump(&bands).into(),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), Vec::new())
}
