//! Responding as a passed hand, uncontested: P-1x-P-? and the like.
//!
//! A passed hand holds at most 11 (every 12+ opens), so nothing it bids
//! forces game: the 2-over-1, 2♦ over 1♣, Jacoby 2NT and the splinter are
//! off (their nodes are available only to an unpassed responder).  Over a
//! major the raises are Drury:
//!
//! | Bid | Hands |
//! |---|---|
//! | 2M | 6-9, exactly 3 support |
//! | 2♣ | 10-12, exactly 3 support (artificial) |
//! | 2♦ | 6-9, 4+ support (artificial) |
//! | 3M | 10-12, 4+ support |
//! | 2NT | 11-12 balanced, fewer than 3 support: invites |
//!
//! "10-12" is 10-11 in practice, from the pass.  Opener answers 2♣ and 2♦ by
//! signing off in 2M, inviting with 3M, or bidding game (the generic node):
//! over the 6-9 2♦ inviting with 15-17, over the 10-12 2♣ with 13-14.
//! Responder accepts with the top of the range shown through the generic
//! games.  After 2M opener plays the single raise's lines (15-17 invites);
//! after 3M there's no room to invite, so the generic game decides (14+).
//!
//! Every other response (1-over-1, 1NT, the minor raises, the pre-empts,
//! the invitational jumps, 2NT over a minor) keeps its meaning.

use crate::system::view::Stage;
use super::major_responses::first_response_to_a_major;
use super::strength::Bands;
use crate::abstractions::knowledge::fit;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, exactly, points, shape};
use crate::constraint::{Pred, all, not};
use crate::system::author::{Discriminator, Forcing, GenericNode, SUIT, SuitRole, SuitedNode};
use crate::system::available::{Available, after, passed_hand};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use contract_bridge::Strain;
use crate::blocks::games::DRURY_TWO_DIAMONDS_INVITE;
use crate::blocks::constructive::responses::MAJOR_ONE_OVER_ONE;

/// The node 'Drury: 2M'
pub const DRURY_TWO_M: &str = "Drury: 2M";
/// The node 'Drury: 2♣'
pub const DRURY_TWO_CLUBS: &str = "Drury: 2♣";
/// The node 'Drury: 2♦'
pub const DRURY_TWO_DIAMONDS: &str = "Drury: 2♦";
/// The node 'Drury: 3M'
pub const DRURY_THREE_M: &str = "Drury: 3M";
/// The node 'Drury 2♣: sign off'
pub const DRURY_TWO_CLUBS_SIGN_OFF: &str = "Drury 2♣: sign off";
/// The node 'Drury 2♣: invite'
pub const DRURY_TWO_CLUBS_INVITE: &str = "Drury 2♣: invite";
/// The node 'Drury 2♦: sign off'
pub const DRURY_TWO_DIAMONDS_SIGN_OFF: &str = "Drury 2♦: sign off";

/// The node 'passed hand: 2NT'
pub const PASSED_HAND_TWO_NT: &str = "passed hand: 2NT";

/// Responder's first bid after a major opening, having passed before
#[must_use]
pub fn passed_response_to_a_major() -> Available {
    first_response_to_a_major().and(passed_hand(Who::Me))
}

fn drury(name: &str, notes: &str, level: u8, strain: Option<Strain>, strength: Pred, support: fn(contract_bridge::Suit) -> Pred) -> SuitedNode {
    let start = GenericNode::new(name)
        .stage(Stage::Responding)
        .notes(notes)
        .available(passed_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit);
    let node = match strain {
        Some(strain) => start.bid(level, strain),
        None => start.bid(level, SUIT),
    };
    node.when(move |suit| all(vec![strength.clone(), support(suit)]))
}

fn three(suit: contract_bridge::Suit) -> Pred {
    exactly(suit, 3)
}

fn four(suit: contract_bridge::Suit) -> Pred {
    at_least(suit, 4)
}

/// Drury 2M: 6-9 with exactly three-card support
#[must_use]
pub fn drury_single_raise() -> SuitedNode {
    drury(DRURY_TWO_M, "Passed hand: 6-9 HCP with exactly three-card support.", 2, None, points(6..=9), three)
}

/// Drury 2♣: 10-12 with exactly three-card support, artificial
#[must_use]
pub fn drury_clubs() -> SuitedNode {
    drury(
        DRURY_TWO_CLUBS,
        "Passed hand: 10-12 HCP with exactly three-card support. Artificial: says nothing about clubs. \
         Opener signs off in 2M with 12, invites with 3M on 13-14, and bids game with 15+.",
        2,
        Some(Strain::Clubs),
        points(10..=12),
        three,
    )
    .artificial()
    .forcing(Forcing::OneRound)
}

/// Drury 2♦: 6-9 with four-card or longer support, artificial
#[must_use]
pub fn drury_diamonds() -> SuitedNode {
    drury(
        DRURY_TWO_DIAMONDS,
        "Passed hand: 6-9 HCP with four-card or longer support. Artificial: says nothing about diamonds. \
         Opener signs off in 2M with 12-14, invites with 3M on 15-17, and bids game with 18+.",
        2,
        Some(Strain::Diamonds),
        points(6..=9),
        four,
    )
    .artificial()
    .forcing(Forcing::OneRound)
}

/// Drury 3M: 10-12 with four-card or longer support
#[must_use]
pub fn drury_jump_raise() -> SuitedNode {
    drury(
        DRURY_THREE_M,
        "Passed hand: 10-12 HCP with four-card or longer support. Opener bids game with 14+.",
        3,
        None,
        points(10..=12),
        four,
    )
}

/// 2NT: 11-12 balanced without three-card support, inviting
#[must_use]
pub fn two_notrump() -> SuitedNode {
    GenericNode::new(PASSED_HAND_TWO_NT)
        .stage(Stage::Responding)
        .notes("Passed hand: 11-12 HCP balanced, without three-card support: invites 3NT.")
        .available(passed_response_to_a_major())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(2, Strain::Notrump)
        .when(|suit| all(vec![points(11..=12), shape(ShapeClass::Balanced), not(at_least(suit, 3))]))
        .invites(Goal::NotrumpGame)
}

// ---------------------------------------------------------------------------
// Opener over Drury 2♣ and 2♦

fn opener_over(drury: &'static str, name: &str, notes: &str, level: u8, strength: Pred) -> SuitedNode {
    GenericNode::new(name)
        .stage(Stage::Continuation)
        .notes(notes)
        .available(after(Role::Opener, &[drury]))
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid(level, SUIT)
        .when(move |suit| all(vec![strength.clone(), fit(suit)]))
}

/// 2M over Drury 2♣: 12, signing off
#[must_use]
pub fn clubs_sign_off(bands: &Bands) -> SuitedNode {
    opener_over(DRURY_TWO_CLUBS, DRURY_TWO_CLUBS_SIGN_OFF, "12 HCP: game is out opposite 10-12.", 2, bands.opener_min())
}

/// 3M over Drury 2♣: 13-14, inviting
#[must_use]
pub fn clubs_invite(bands: &Bands) -> SuitedNode {
    opener_over(DRURY_TWO_CLUBS, DRURY_TWO_CLUBS_INVITE, "13-14 HCP: invites; responder accepts with the top of 10-12.", 3, bands.opener_low())
        .invites(Goal::MajorGame)
}

/// 2M over Drury 2♦: 12-14, signing off
#[must_use]
pub fn diamonds_sign_off(bands: &Bands) -> SuitedNode {
    opener_over(DRURY_TWO_DIAMONDS, DRURY_TWO_DIAMONDS_SIGN_OFF, "12-14 HCP: game is out opposite 6-9.", 2, bands.opener_minimum())
}

/// 3M over Drury 2♦: 15-17, inviting
#[must_use]
pub fn diamonds_invite(bands: &Bands) -> SuitedNode {
    opener_over(DRURY_TWO_DIAMONDS, DRURY_TWO_DIAMONDS_INVITE, "15-17 HCP: invites; responder accepts with 8-9.", 3, bands.opener_invite())
        .invites(Goal::MajorGame)
}

/// Every passed-hand node
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    vec![
        drury_single_raise().into(),
        drury_clubs().into(),
        drury_diamonds().into(),
        drury_jump_raise().into(),
        two_notrump().into(),
        clubs_sign_off(bands).into(),
        clubs_invite(bands).into(),
        diamonds_sign_off(bands).into(),
        diamonds_invite(bands).into(),
    ]
}

/// The choices between these nodes and the other responses
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::prefer("passed hand: a 1-over-1 before 2NT", &[MAJOR_ONE_OVER_ONE], &[PASSED_HAND_TWO_NT]),
    ]
}

/// The passed-hand block
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), discriminators())
}
