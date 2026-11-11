//! Contracts the partnership bids toward, and how precisely it must judge them.
//!
//! A goal is a threshold on the partnership: combined HCP and a fit.  Neither
//! hand holds it alone, so the auction can only prove it, rule it out, or leave
//! it open.  A hand that proves the threshold must bid it (or force); a hand
//! where it's ruled out must stop below it.  In between, game is open: bidding
//! it is allowed, and stopping short misses it.  A system may allow passing
//! with a wider margin at some points (Leo's 1M-P, say).

use super::available::Available;
use super::view::AuctionView;
use core::fmt;

/// A contract worth bidding when the partnership holds enough for it
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Goal {
    /// Four of a major, with an 8+ card fit
    MajorGame,
    /// 3NT: both hands balanced, and each major covered (see [`Goal::NotrumpGame`] notes)
    ///
    /// A major is covered when the partnership holds 5+ cards in it, or
    /// either hand has a stopper (A, Kx, Qxx) or 4+ cards in it.  With
    /// opponents bidding, their suits will need covering too.
    NotrumpGame,
    /// Game values in some strain: only the points.  A hand certain of them
    /// must bid game or force, and a game-forcing auction mustn't stop below
    /// 3NT (4♣ and 4♦ escapes are allowed until minor games are judged).
    AnyGame,
}

impl Goal {
    /// Every goal, for reports
    pub const ALL: [Self; 3] = [Self::MajorGame, Self::NotrumpGame, Self::AnyGame];

    /// The combined HCP the goal needs
    #[must_use]
    pub const fn hcp(self) -> u8 {
        25
    }

    /// The combined length in the trump suit the goal needs
    #[must_use]
    pub const fn fit(self) -> u8 {
        8
    }

    /// The lowest level of the goal's contract
    #[must_use]
    pub const fn level(self) -> u8 {
        match self {
            Self::MajorGame => 4,
            Self::NotrumpGame | Self::AnyGame => 3,
        }
    }
}

impl fmt::Display for Goal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MajorGame => "major game",
            Self::NotrumpGame => "notrump game",
            Self::AnyGame => "game values",
        })
    }
}

/// What a bid declares it does about a goal
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Toward {
    /// Not sure: partner decides, and every hand partner holds can
    Invites,
    /// Partner invited, and this hand has enough
    Accepts,
    /// Enough, without being asked
    ToPlay,
    /// Partner invited, and this hand hasn't enough: stops below the goal
    Declines,
    /// Declines, but the suit the auction would stop in is bad (5 or fewer
    /// cards proven between the hands): corrects to a better part score
    Escapes,
}

impl fmt::Display for Toward {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invites => "invites",
            Self::Accepts => "accepts",
            Self::ToPlay => "to play",
            Self::Declines => "declines",
            Self::Escapes => "escapes",
        })
    }
}

/// How many HCP a goal's judgement may be off by: the wiggle room
#[derive(Debug, Clone)]
pub struct Margin {
    /// How far below the threshold a game-forcing bid's points may sit
    pub hcp: u8,
    /// Margins for passing, where some test of the auction holds: passing
    /// there needs the threshold plus the margin ruled out, not the threshold
    pub wider_for_passing: Vec<(Available, u8)>,
}

impl Default for Margin {
    fn default() -> Self {
        Self {
            hcp: 1,
            wider_for_passing: Vec::new(),
        }
    }
}

impl Margin {
    /// Allow a wider margin for passing wherever this holds
    #[must_use]
    pub fn wider_for_passing(mut self, at: Available, hcp: u8) -> Self {
        self.wider_for_passing.push((at, hcp));
        self
    }

    /// The margin for passing at this point in the auction
    #[must_use]
    pub fn for_passing(&self, view: &AuctionView<'_>) -> u8 {
        self.wider_for_passing
            .iter()
            .filter(|(at, _)| at.holds(view))
            .map(|(_, hcp)| *hcp)
            .fold(0, u8::max)
    }

    /// The combined HCP a game-forcing bid must prove
    #[must_use]
    pub const fn to_bid(&self, goal: Goal) -> u8 {
        goal.hcp() - self.hcp
    }
}
