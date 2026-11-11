//! The strong openings, as the simplest way to game until slam bidding comes.
//!
//! - Strong 2♣ (22+ unbalanced, or 24+ balanced): responder bids 3NT.
//! - The multi's strong 2NT (22-23 balanced): responder bids 3NT with 3+.

use super::major_games::after;
use crate::abstractions::vocabulary::hcp;
use crate::constraint::always;
use crate::system::author::{Discriminator, FixedNode, GenericNode};
use crate::system::goal::Goal;
use crate::system::view::Role;
use contract_bridge::Strain;

/// 3NT over strong 2♣: a placeholder game
///
/// TODO: work on this later.  2♣ is where slam lives, so its lines (waiting,
/// opener's suit, responder's positives) come with slam bidding.
#[must_use]
pub fn two_clubs_game() -> FixedNode {
    GenericNode::new("2♣: 3NT")
        .notes("Placeholder: 3NT, whatever responder holds. To be worked on with slam bidding.")
        .available(after(Role::Responder, &["strong 2♣"]))
        .bid(3, Strain::Notrump)
        .when(always())
        .to_play(Goal::NotrumpGame)
}

/// 3NT over the multi's strong 2NT: 3+
#[must_use]
pub fn multi_strong_game() -> FixedNode {
    GenericNode::new("multi strong: 3NT")
        .notes("3+ HCP: 25+ opposite 22-23.")
        .available(after(Role::Responder, &["multi strong rebid"]))
        .bid(3, Strain::Notrump)
        .when(hcp(3..))
        .to_play(Goal::NotrumpGame)
}

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![two_clubs_game().into(), multi_strong_game().into()]
}

/// The choices between these nodes: none yet
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    Vec::new()
}
