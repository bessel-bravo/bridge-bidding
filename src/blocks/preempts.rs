//! Answering a three-level pre-empt (3 of a suit, 8-11 and 7+ cards): kept
//! small for now.
//!
//! - 4 of opener's major: a fit (two or more, so eight together) and game
//!   values ([`preempt_raise`]).
//! - 3NT: game values otherwise, from the generic notrump game
//!   ([`games`](crate::blocks::games)), which every other bid outranks.
//! - Pass: everything else.
//!
//! Game values read opener's 8-11 like any other range: 16+ (24 proven, 27
//! possible).  TODO: 5 of a minor, raising to pre-empt further, new suits
//! forcing, and vulnerability (see the openings' TODO).

use crate::system::view::Stage;
use crate::abstractions::knowledge::{fit, game_values};
use crate::constraint::all;
use crate::system::author::{Authored, GenericNode, SUIT, SuitRole, SuitedNode};
use crate::system::available::{has_bid, opening_was, role};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use crate::blocks::constructive::openings::THREE_LEVEL_PREEMPT;

/// The node 'pre-empt: major game', for other blocks to follow
pub const PREEMPT_RAISE: &str = "pre-empt: major game";

/// 4 of opener's major: a fit and game values
#[must_use]
pub fn preempt_raise() -> SuitedNode {
    GenericNode::new(PREEMPT_RAISE)
        .stage(Stage::Responding)
        .notes("Over a three-level pre-empt in a major: a fit and game values, game in it.")
        .available(role(Role::Responder).and(opening_was(THREE_LEVEL_PREEMPT)).and(!has_bid(Who::Me)))
        .for_each_suit(SuitRole::PartnerFirst)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| all(vec![fit(suit), game_values()]))
        .to_play(Goal::MajorGame)
}

/// This block's nodes, as a package: the generic games' discriminator puts
/// this raise before 3NT
#[must_use]
pub fn package() -> Authored {
    Authored::new(vec![preempt_raise().into()], Vec::new())
}
