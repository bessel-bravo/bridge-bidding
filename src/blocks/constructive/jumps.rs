//! Opener's invitations over the pre-emptive major (5-7, 6+).
//!
//! 20+ is game (the generic nodes); 18-19 holds 23-26, so it invites:
//!
//! - 3M with a fit (two or more): every balanced hand lands here, since the
//!   pre-empt shows six.
//! - 3 of a minor with five or more and no fit (so 5-4 or 6+).
//! - 2NT: any other 18-19, the catch-all.
//!
//! Responder accepts through the generic games (24 proven opposite an
//! invitation: 6-7), and otherwise signs off in 3M over 2NT or 3m.

use crate::system::view::Stage;
use crate::system::available::after;
use crate::abstractions::knowledge::{fit, game_values};
use super::strength::Bands;
use crate::abstractions::vocabulary::at_least;
use crate::constraint::{all, not};
use crate::system::author::{
    Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::goal::Goal;
use crate::system::view::Role;
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::responses::PREEMPTIVE_MAJOR;

/// The node 'pre-empt: 3M'
pub const PRE_EMPT_THREE_M: &str = "pre-empt: 3M";
/// The node 'pre-empt: 3m'
pub const PRE_EMPT_THREE_M_2: &str = "pre-empt: 3m";
/// The node 'pre-empt: 2NT'
pub const PRE_EMPT_TWO_NT: &str = "pre-empt: 2NT";
/// The node 'pre-empt: sign off'
pub const PRE_EMPT_SIGN_OFF: &str = "pre-empt: sign off";

fn after_preempt() -> crate::system::available::Available {
    after(Role::Opener, &[PREEMPTIVE_MAJOR])
}

/// 3M: 18-19 with a fit, inviting
#[must_use]
pub fn preempt_raise(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(PRE_EMPT_THREE_M)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with two or more in partner's major: invites.", bands.opener_game_force))
        .available(after_preempt())
        .for_each_suit(SuitRole::PartnerLast)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.opener_game_force.hands(), fit(suit)]))
        .invites(Goal::MajorGame)
}

/// 3m: 18-19, no fit, five or more in the minor
#[must_use]
pub fn preempt_minor(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    GenericNode::new(PRE_EMPT_THREE_M_2)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP without a fit, and five or more in the minor bid (so 5-4 or 6+): invites.",
            bands.opener_game_force
        ))
        .available(after_preempt())
        .for_each_suit(SuitRole::Minor)
        .with_suit(SuitRole::PartnerLast)
        .bid(3, SUIT)
        .when(move |[minor, major]| all(vec![bands.opener_game_force.hands(), not(fit(major)), at_least(minor, 5)]))
        .discriminate_suits(longest_then_higher())
        .invites(Goal::NotrumpGame)
}

/// 2NT: any other 18-19, inviting
#[must_use]
pub fn preempt_notrump(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(PRE_EMPT_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP without a fit or a minor to show: invites.", bands.opener_game_force))
        .available(after_preempt())
        .bid(2, Strain::Notrump)
        .when(bands.opener_game_force.hands())
        .invites(Goal::NotrumpGame)
}

/// 3M over 2NT or 3m: without game values, back to the six-card major
#[must_use]
pub fn preempt_sign_off(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(PRE_EMPT_SIGN_OFF)
        .stage(Stage::Continuation)
        .notes(format!(
            "Without game values ({} opposite {}): 3 of my major.",
            bands.preemptive_major.min,
            bands.opener_game_force
        ))
        .available(after(Role::Responder, &[PRE_EMPT_TWO_NT, PRE_EMPT_THREE_M_2]))
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(move |_| not(game_values()))
}

/// Every node in these lines
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    let bands = *bands;
    vec![
        preempt_raise(&bands).into(),
        preempt_minor(&bands).into(),
        preempt_notrump(&bands).into(),
        preempt_sign_off(&bands).into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[PRE_EMPT_THREE_M, PRE_EMPT_THREE_M_2, PRE_EMPT_TWO_NT])
            .named("pre-empt: a fit, then a minor, then 2NT"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), discriminators())
}
