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

use crate::system::available::after;
use crate::abstractions::knowledge::{fit, game_values};
use crate::abstractions::vocabulary::{at_least, hcp};
use crate::constraint::{all, not};
use crate::system::author::{
    Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::goal::Goal;
use crate::system::view::Role;
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::responses::PREEMPTIVE_MAJOR;

fn after_preempt() -> crate::system::available::Available {
    after(Role::Opener, &[PREEMPTIVE_MAJOR])
}

/// 3M: 18-19 with a fit, inviting
#[must_use]
pub fn preempt_raise() -> SuitedNode {
    GenericNode::new("pre-empt: 3M")
        .notes("18-19 HCP with two or more in partner's major: invites.")
        .available(after_preempt())
        .for_each_suit(SuitRole::PartnerLast)
        .bid(3, SUIT)
        .when(|suit| all(vec![hcp(18..=19), fit(suit)]))
        .invites(Goal::MajorGame)
}

/// 3m: 18-19, no fit, five or more in the minor
#[must_use]
pub fn preempt_minor() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("pre-empt: 3m")
        .notes("18-19 HCP without a fit, and five or more in the minor bid (so 5-4 or 6+): invites.")
        .available(after_preempt())
        .for_each_suit(SuitRole::Minor)
        .with_suit(SuitRole::PartnerLast)
        .bid(3, SUIT)
        .when(|[minor, major]| all(vec![hcp(18..=19), not(fit(major)), at_least(minor, 5)]))
        .discriminate_suits(longest_then_higher())
        .invites(Goal::NotrumpGame)
}

/// 2NT: any other 18-19, inviting
#[must_use]
pub fn preempt_notrump() -> FixedNode {
    GenericNode::new("pre-empt: 2NT")
        .notes("18-19 HCP without a fit or a minor to show: invites.")
        .available(after_preempt())
        .bid(2, Strain::Notrump)
        .when(hcp(18..=19))
        .invites(Goal::NotrumpGame)
}

/// 3M over 2NT or 3m: without game values, back to the six-card major
#[must_use]
pub fn preempt_sign_off() -> SuitedNode {
    GenericNode::new("pre-empt: sign off")
        .notes("Without game values (5 opposite 18-19): 3 of my major.")
        .available(after(Role::Responder, &["pre-empt: 2NT", "pre-empt: 3m"]))
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|_| not(game_values()))
}

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![preempt_raise().into(), preempt_minor().into(), preempt_notrump().into(), preempt_sign_off().into()]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&["pre-empt: 3M", "pre-empt: 3m", "pre-empt: 2NT"])
            .named("pre-empt: a fit, then a minor, then 2NT"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(), discriminators())
}
