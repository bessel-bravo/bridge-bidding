//! Named HCP ranges, shared by every line that invites and accepts game.
//!
//! Opener's and responder's ranges are cut around 25: each declining band
//! rules game out opposite the invitation (6-7 opposite 15-17 holds at most
//! 24), and each accepting band leaves it open or proves it.

use crate::abstractions::vocabulary::hcp;
use crate::constraint::{Pred, any, named};

/// 12: a bare opening
#[must_use]
pub fn opener_min() -> Pred {
    named("opener min", hcp(12..=12))
}

/// 13-14: accepts responder's invitation
#[must_use]
pub fn opener_low() -> Pred {
    named("opener low", hcp(13..=14))
}

/// 15-17: invites responder
#[must_use]
pub fn opener_invite() -> Pred {
    named("opener invite", hcp(15..=17))
}

/// 18-19: game opposite any response
#[must_use]
pub fn opener_game_force() -> Pred {
    named("opener game force", hcp(18..=19))
}

/// 20-21: split out because balanced hands open 2NT
#[must_use]
pub fn opener_strong() -> Pred {
    named("opener strong", hcp(20..=21))
}

/// 12-14: a minimum opening
#[must_use]
pub fn opener_minimum() -> Pred {
    any(vec![opener_min(), opener_low()])
}

/// 18-21: game opposite any response
#[must_use]
pub fn opener_game() -> Pred {
    any(vec![opener_game_force(), opener_strong()])
}

/// 6-7: declines opener's invitation
#[must_use]
pub fn responder_low() -> Pred {
    named("responder low", hcp(6..=7))
}

/// 8-10: accepts opener's invitation (8 counts on shape, to be judged later)
#[must_use]
pub fn responder_accept() -> Pred {
    named("responder accept", hcp(8..=10))
}

/// 11-12: invites a minimum opener, who accepts with 13-14
#[must_use]
pub fn responder_invite() -> Pred {
    named("responder invite", hcp(11..=12))
}

/// 13+: game opposite any opening
#[must_use]
pub fn responder_game_force() -> Pred {
    named("responder game force", hcp(13..))
}
