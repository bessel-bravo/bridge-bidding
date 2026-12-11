//! Named total point ranges, shared by every line that invites and accepts game.
//!
//! Opener's and responder's ranges are cut around 25: each declining band
//! rules game out opposite the invitation (6-7 opposite 15-17 holds at most
//! 24), and each accepting band leaves it open or proves it.
//!
//! They're the constructive blocks' parameters ([`Bands`]): a system passes
//! its own, and the responses and rebids read their ranges from them.

use crate::abstractions::vocabulary::Points;
use crate::constraint::{Pred, any, named};

/// Combined total points for game
pub const GAME: u8 = 25;

/// Opener's and responder's bands, and the few ranges of their own that the
/// constructive blocks use: their parameters
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bands {
    /// A bare opening
    pub opener_min: Points,
    /// Accepts responder's invitation
    pub opener_low: Points,
    /// Invites responder
    pub opener_invite: Points,
    /// Game opposite any response
    pub opener_game_force: Points,
    /// Split out because balanced hands open 2NT
    pub opener_strong: Points,
    /// Declines opener's invitation
    pub responder_low: Points,
    /// Accepts opener's invitation (8 counts on shape, to be judged later)
    pub responder_accept: Points,
    /// Invites a minimum opener, who accepts with the low band
    pub responder_invite: Points,
    /// Game opposite any opening
    pub responder_game_force: Points,
    /// The pre-emptive jump response in a major
    pub preemptive_major: Points,
    /// The splinter
    pub splinter: Points,
    /// Opener's stopper invitation over a minor limit raise (1m-1NT, 1m-3m)
    pub minor_limit_invite: Points,
}

impl Default for Bands {
    /// Leo's: opener 12, 13-14, 15-17, 18-19, 20-21; responder 6-7, 8-10,
    /// 11-12, 13+; the pre-empt 5-7, the splinter 10-12, the stopper invite 16-17
    fn default() -> Self {
        Self {
            opener_min: Points::range(12, 12),
            opener_low: Points::range(13, 14),
            opener_invite: Points::range(15, 17),
            opener_game_force: Points::range(18, 19),
            opener_strong: Points::range(20, 21),
            responder_low: Points::range(6, 7),
            responder_accept: Points::range(8, 10),
            responder_invite: Points::range(11, 12),
            responder_game_force: Points::from(13),
            preemptive_major: Points::range(5, 7),
            splinter: Points::range(10, 12),
            minor_limit_invite: Points::range(16, 17),
        }
    }
}

/// From the first band's minimum to the second's maximum
const fn span(low: Points, high: Points) -> Points {
    Points { min: low.min, max: high.max }
}

impl Bands {
    /// A bare opening
    #[must_use]
    pub fn opener_min(&self) -> Pred {
        named("opener min", self.opener_min.hands())
    }

    /// Accepts responder's invitation
    #[must_use]
    pub fn opener_low(&self) -> Pred {
        named("opener low", self.opener_low.hands())
    }

    /// Invites responder
    #[must_use]
    pub fn opener_invite(&self) -> Pred {
        named("opener invite", self.opener_invite.hands())
    }

    /// Game opposite any response
    #[must_use]
    pub fn opener_game_force(&self) -> Pred {
        named("opener game force", self.opener_game_force.hands())
    }

    /// Split out because balanced hands open 2NT
    #[must_use]
    pub fn opener_strong(&self) -> Pred {
        named("opener strong", self.opener_strong.hands())
    }

    /// A minimum opening: the bare and the low bands
    #[must_use]
    pub fn opener_minimum(&self) -> Pred {
        any(vec![self.opener_min(), self.opener_low()])
    }

    /// Game opposite any response: the game-force and strong bands
    #[must_use]
    pub fn opener_game(&self) -> Pred {
        any(vec![self.opener_game_force(), self.opener_strong()])
    }

    /// Declines opener's invitation
    #[must_use]
    pub fn responder_low(&self) -> Pred {
        named("responder low", self.responder_low.hands())
    }

    /// Accepts opener's invitation
    #[must_use]
    pub fn responder_accept(&self) -> Pred {
        named("responder accept", self.responder_accept.hands())
    }

    /// Invites a minimum opener
    #[must_use]
    pub fn responder_invite(&self) -> Pred {
        named("responder invite", self.responder_invite.hands())
    }

    /// Game opposite any opening
    #[must_use]
    pub fn responder_game_force(&self) -> Pred {
        named("responder game force", self.responder_game_force.hands())
    }

    /// Opener's minimum, as a range: 12-14
    #[must_use]
    pub const fn minimum(&self) -> Points {
        span(self.opener_min, self.opener_low)
    }

    /// Opener's game hands, as a range: 18-21
    #[must_use]
    pub const fn game(&self) -> Points {
        span(self.opener_game_force, self.opener_strong)
    }

    /// Opener with extras: 15+
    #[must_use]
    pub const fn extras(&self) -> Points {
        Points::from(self.opener_invite.min)
    }

    /// Opener accepting an invitation: 13+
    #[must_use]
    pub const fn accepting(&self) -> Points {
        Points::from(self.opener_low.min)
    }

    /// Any response: 6+
    #[must_use]
    pub const fn response(&self) -> Points {
        Points::from(self.responder_low.min)
    }

    /// A weak response, below an invitation: 6-10
    #[must_use]
    pub const fn weak_response(&self) -> Points {
        span(self.responder_low, self.responder_accept)
    }

    /// A limited response, up to an invitation: 6-12
    #[must_use]
    pub const fn limited_response(&self) -> Points {
        span(self.responder_low, self.responder_invite)
    }

    /// An invitation or better: 11+
    #[must_use]
    pub const fn invitational(&self) -> Points {
        Points::from(self.responder_invite.min)
    }

    /// Opener short of game opposite an invitation or better: 12-13
    #[must_use]
    pub const fn short_of_invitational(&self) -> Points {
        Points::range(self.opener_min.min, GAME - self.responder_invite.min - 1)
    }

    /// Opener with game opposite an invitation or better: 14+
    #[must_use]
    pub const fn game_opposite_invitational(&self) -> Points {
        Points::from(GAME - self.responder_invite.min)
    }
}
