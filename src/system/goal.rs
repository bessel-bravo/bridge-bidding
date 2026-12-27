//! Contracts the partnership bids toward, and how precisely it must judge them.
//!
//! A goal is a threshold on the partnership: combined total points and a fit.  Neither
//! hand holds it alone, so the auction can only prove it, rule it out, or leave
//! it open.  A hand that proves the threshold must bid it (or force); a hand
//! where it's ruled out must stop below it.  In between, game is open: bidding
//! it is allowed, and stopping short misses it.  A system may allow passing
//! with a wider margin at some points (Leo's 1M-P, say).

use super::available::Available;
use super::view::AuctionView;
use core::fmt;
use crate::blocks::games::MAJOR_GAME;
use crate::blocks::games::NOTRUMP_GAME;
use crate::blocks::passes::TO_PLAY;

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

    /// The combined total points the goal needs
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
            Self::MajorGame => MAJOR_GAME,
            Self::NotrumpGame => NOTRUMP_GAME,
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
            Self::ToPlay => TO_PLAY,
            Self::Declines => "declines",
            Self::Escapes => "escapes",
        })
    }
}

/// When a hand holds game values, from combined total points between the hands
///
/// Proven `proven` is always enough; so is proven `with_room.0` while
/// `with_room.1` is still possible.  Mandatory game is 25 proven, or 24 with
/// 27 possible; accepting an invitation needs 24 proven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameBar {
    /// Combined total points that, proven, is game
    pub proven: u8,
    /// A lower proven total that's game while this much is still possible
    pub with_room: Option<(u8, u8)>,
}

impl GameBar {
    /// Mandatory game: 25 proven, or 24 proven with 27 possible
    pub const MANDATORY: Self = Self { proven: 25, with_room: Some((24, 27)) };

    /// Accepting an invitation: 24 proven
    pub const ACCEPT: Self = Self { proven: 24, with_room: None };

    /// The fewest combined total points that can be game under this bar
    #[must_use]
    pub fn lowest(self) -> u8 {
        self.with_room.map_or(self.proven, |(low, _)| low.min(self.proven))
    }
}

impl Default for GameBar {
    fn default() -> Self {
        Self::MANDATORY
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
    /// Lower proven bars for bidding game, where some test of the auction
    /// holds: game values there need only this many combined total points proven
    pub wider_for_bidding: Vec<(Available, u8)>,
    /// Where 24 proven isn't game however much more is possible: only the
    /// proven bar counts
    pub without_room: Vec<Available>,
}

impl Default for Margin {
    fn default() -> Self {
        Self {
            hcp: 1,
            wider_for_passing: Vec::new(),
            wider_for_bidding: Vec::new(),
            without_room: Vec::new(),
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

    /// Bid game with this many combined total points proven wherever this holds
    #[must_use]
    pub fn wider_for_bidding(mut self, at: Available, proven: u8) -> Self {
        self.wider_for_bidding.push((at, proven));
        self
    }

    /// Wherever this holds, game needs the proven bar: no game on 24 because
    /// 27 is still possible
    #[must_use]
    pub fn without_room(mut self, at: Available) -> Self {
        self.without_room.push(at);
        self
    }

    /// What game values need at this point in the auction: the mandatory bar,
    /// or the accepting one when partner's last bid invited, lowered where
    /// the system says so
    #[must_use]
    pub fn game_bar(&self, view: &AuctionView<'_>, invited: bool) -> GameBar {
        let mut base = if invited { GameBar::ACCEPT } else { GameBar::MANDATORY };
        if self.without_room.iter().any(|at| at.holds(view)) {
            base.with_room = None;
        }
        self.wider_for_bidding
            .iter()
            .filter(|(at, _)| at.holds(view))
            .fold(base, |bar, (_, proven)| GameBar { proven: bar.proven.min(*proven), with_room: bar.with_room })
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

    /// The combined total points a game-forcing bid must prove
    #[must_use]
    pub const fn to_bid(&self, goal: Goal) -> u8 {
        goal.hcp() - self.hcp
    }
}
