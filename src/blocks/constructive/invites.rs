//! The generic invitation in a fit (agreed 2026-12-12).
//!
//! In the continuation stage, with a proven fit in a major partner has bid,
//! and game possible between us but not proven (my hand and partner's shown
//! range, the same test the cue raise uses), bid 3 of the major, inviting.
//! The bands fall out of partner's range: 15-17 opposite a single raise
//! (6-10; 18 has game values), 11-12 opposite a minimum rebid (12-14).
//!
//! It replaced the per-line invitations keyed on lists of earlier nodes:
//! opener's after a raise, responder's after a limiting rebid, and opener's
//! 3M over the pre-emptive major.  Minors stay with their own lines, since a
//! minor invitation competes with 3NT.

use crate::abstractions::knowledge::{fit, game_values};
use crate::blocks::competitive::first_answers::inviting;
use crate::constraint::{all, not};
use crate::system::author::{Authored, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher};
use crate::system::available::{
    Available, game_forced, opening_was, has_acted, last_bid_artificial, partner_bid_last, partner_invited,
};
use crate::blocks::constructive::openings::ONE_NOTRUMP;
use crate::system::goal::Goal;
use crate::system::view::{MULTI, Stage, Who};

/// The node 'invite in a fit'
pub const INVITE_IN_A_FIT: &str = "invite in a fit";

/// Combined total points for game
const GAME: u8 = super::strength::GAME;

/// Partner's natural bid (forcing for a round, like a one-over-one, or not),
/// not an invitation, short of a game force
fn after_natural_limit() -> Available {
    // The continuation stage, spelled out: both of us have bid, they haven't.
    has_acted(Who::Me)
        .and(!has_acted(Who::Lho))
        .and(!has_acted(Who::Rho))
        .and(partner_bid_last())
        .and(!last_bid_artificial())
        .and(!partner_invited())
        .and(!game_forced())
        // The notrump system invites by its own HCP bands, and the multi by
        // its 2NT ask (its 2♠ rebid doesn't rule out the strong arm).
        .and(!opening_was(ONE_NOTRUMP))
        .and(!opening_was(MULTI))
}

/// 3 of a major with a fit, game possible and not proven: inviting
#[must_use]
pub fn invite_in_a_fit() -> SuitedNode {
    GenericNode::new(INVITE_IN_A_FIT)
        .stage(Stage::Continuation)
        .notes("A fit in a major partner has bid, and game possible but not proven: 3 of it, inviting.")
        .available(after_natural_limit())
        .for_each_suit(SuitRole::Partner)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| all(vec![fit(suit), inviting(GAME), not(game_values())]))
        .discriminate_suits(longest_then_higher())
        .invites(Goal::MajorGame)
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(vec![invite_in_a_fit().into()], Vec::new())
}
