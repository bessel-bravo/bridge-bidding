//! Proven, denied, or open: what a set of possible hands says about any fact.
//!
//! The auction narrows each seat to an exact set of hands.  A fact is proven
//! if every one satisfies it, denied if none does, and open otherwise.  This
//! works the same way for every abstraction and every seat.

use super::fit::{FIT_LENGTH, SidedFit};
use super::state::{MAX_POINTS, StateSet, Summary, Universe};
use super::vocabulary::{at_least, points};
use crate::constraint::{Pred, all, always, named, never, not};
use contract_bridge::Suit;
use core::fmt;

/// What the possible hands say about a fact
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Status {
    /// Every possible hand satisfies it
    Proven,
    /// No possible hand satisfies it
    Denied,
    /// Some do and some don't
    Open,
}

impl Status {
    /// The status of the hands in `satisfying`, among the `possible` hands
    #[must_use]
    pub fn of(possible: &StateSet, satisfying: &StateSet) -> Self {
        if possible.is_subset(satisfying) {
            Self::Proven
        } else if !possible.intersects(satisfying) {
            Self::Denied
        } else {
            Self::Open
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Proven => "proven",
            Self::Denied => "denied",
            Self::Open => "open",
        })
    }
}

/// The range of combined HCP between two sets of hands
#[must_use]
pub fn combined_points(a: &StateSet, b: &StateSet, universe: &Universe) -> Option<(u8, u8)> {
    let (a, b) = (universe.summary(a)?, universe.summary(b)?);
    Some((a.points.0 + b.points.0, a.points.1 + b.points.1))
}

/// The partnership has proved a fit: [`FIT_LENGTH`]+ cards between them in the
/// suit, given this hand and what partner has shown
///
/// Written in a node's `when`, it reads what partner's calls proved, so a
/// raise needs three cards opposite a five-card suit and four opposite four.
#[must_use]
pub fn fit(suit: Suit) -> Pred {
    named(
        format!("{suit} fit"),
        crate::constraint::partnership(PairFact::CombinedLength(suit, FIT_LENGTH), Status::Proven),
    )
}

/// The partnership has proved game values: enough combined total points for game
///
/// The bar comes from the goal and the system's margins at the position
/// (see `Margin::game_bar`), set when the system compiles, so the points a hand
/// needs falls out of what partner has shown: 10 opposite 15-17, 13 opposite
/// 11-12, and so on.  Until then it's the mandatory bar: 25 proven, or 24
/// with 27 possible.
#[must_use]
pub fn game_values() -> Pred {
    named("game values", crate::constraint::partnership(PairFact::GameValues, Status::Proven))
}

/// The suit is an acceptable part score, given this hand and what partner
/// has shown: 6-0, 5-2 or 4-4 or better
#[must_use]
pub fn acceptable(suit: Suit) -> Pred {
    named(
        format!("{suit} acceptable"),
        crate::constraint::partnership(PairFact::Acceptable(suit), Status::Proven),
    )
}

/// A fact about a partnership, which neither hand settles alone
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PairFact {
    /// The partnership holds at least this many total points
    CombinedPoints(u8),
    /// This sided fit, seen from the hand making the call
    Fit(Suit, SidedFit),
    /// The partnership holds at least this many cards in the suit
    CombinedLength(Suit, u8),
    /// The partnership holds game values: combined total points at the position's bar
    /// (the mandatory one until the system sets it)
    GameValues,
    /// The suit is an acceptable part score: 6-0, 5-2 or 4-4 or better
    /// (see [`is_acceptable`](super::fit::is_acceptable))
    Acceptable(Suit),
    /// The first suit's proven fit is as long as the second's and splits
    /// more evenly (4-4 beats 5-3 beats 6-2), from partner's proven lengths
    MoreEvenFit(Suit, Suit),
}

impl fmt::Display for PairFact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CombinedPoints(hcp) => write!(f, "combined {hcp}+ TP"),
            Self::Fit(suit, kind) => write!(f, "{suit} {kind} fit"),
            Self::CombinedLength(suit, length) => write!(f, "combined {suit} {length}+"),
            Self::GameValues => f.write_str("game values"),
            Self::Acceptable(suit) => write!(f, "{suit} acceptable"),
            Self::MoreEvenFit(a, b) => write!(f, "{a} fit as long as {b}'s, split more evenly"),
        }
    }
}

impl PairFact {
    /// The hands this side can hold for the fact to have this status
    ///
    /// Partner's possible hands are fixed by the auction, so a partnership fact
    /// reduces to a fact about this hand alone.  Both facts only grow with
    /// partner's values, so partner's range decides them exactly.
    #[must_use]
    pub fn condition(self, wanted: Status, partner: &Summary) -> Pred {
        let (proven, denied) = match self {
            Self::GameValues => {
                // The mandatory bar, until the system sets one: 25 proven, or 24 with 27 possible.
                assert_eq!(wanted, Status::Proven, "game values can only be asked for as proven");
                let bar = crate::system::goal::GameBar::MANDATORY;
                let proven = |hcp| Self::CombinedPoints(hcp).condition(Status::Proven, partner);
                let mut ways = vec![proven(bar.proven)];
                if let Some((low, possible)) = bar.with_room {
                    ways.push(all(vec![proven(low), not(Self::CombinedPoints(possible).condition(Status::Denied, partner))]));
                }
                return named("game values", crate::constraint::any(ways));
            }
            Self::CombinedPoints(needed) => {
                let (low, high) = partner.points;
                let proven = match needed.checked_sub(low) {
                    None | Some(0) => always(),
                    Some(own) if own > MAX_POINTS => never(),
                    Some(own) => points(own..),
                };
                let denied = match needed.checked_sub(high) {
                    None | Some(0) => never(),
                    Some(own) => points(..own),
                };
                (proven, denied)
            }
            Self::Fit(suit, kind) => {
                let (low, high) = partner.length(suit);
                let proven = if low >= kind.partner { at_least(suit, kind.me) } else { never() };
                let denied = if high < kind.partner { always() } else { not(at_least(suit, kind.me)) };
                (proven, denied)
            }
            Self::Acceptable(suit) => {
                let (low, high) = partner.length(suit);
                // Acceptability only grows with either length: the fewest cards needed here
                let own = |partner: u8| match (0..=13).find(|own| super::fit::is_acceptable(*own, partner)) {
                    Some(0) => always(),
                    Some(own) => at_least(suit, own),
                    None => never(),
                };
                (own(low), not(own(high)))
            }
            Self::MoreEvenFit(a, b) => {
                let (pa, pb) = (partner.length(a).0, partner.length(b).0);
                // My length is exactly this (8 meaning 8+).
                let mine = |suit: Suit, length: u8| match length {
                    0 => not(at_least(suit, 1)),
                    8.. => at_least(suit, 8),
                    _ => crate::abstractions::vocabulary::exactly(suit, length),
                };
                let mut ways = Vec::new();
                for la in 0..=8u8 {
                    // Equal proven combined length: la + pa = lb + pb.
                    let Some(lb) = (la + pa).checked_sub(pb).filter(|lb| *lb <= 8) else { continue };
                    if la.min(pa) > lb.min(pb) {
                        ways.push(all(vec![mine(a, la), mine(b, lb)]));
                    }
                }
                let proven = if ways.is_empty() { never() } else { crate::constraint::any(ways) };
                (proven.clone(), not(proven))
            }
            Self::CombinedLength(suit, needed) => {
                let (low, high) = partner.length(suit);
                let own = |partner: u8| match needed.checked_sub(partner) {
                    None | Some(0) => always(),
                    // Beyond the top length band (8+): not expressible, so
                    // not counted (a 9-card fit opposite nothing shown).
                    Some(own) if own > 8 => never(),
                    Some(own) => at_least(suit, own),
                };
                (own(low), not(own(high)))
            }
        };

        let condition = match wanted {
            Status::Proven => proven,
            Status::Denied => denied,
            Status::Open => all(vec![not(proven), not(denied)]),
        };
        named(format!("{self} {wanted}"), condition)
    }
}
