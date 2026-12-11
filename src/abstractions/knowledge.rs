//! Proven, denied, or open: what a set of possible hands says about any fact.
//!
//! The auction narrows each seat to an exact set of hands.  A fact is proven
//! if every one satisfies it, denied if none does, and open otherwise.  This
//! works the same way for every abstraction and every seat.

use super::abstraction::Abstraction;
use super::fit::{FIT_LENGTH, SidedFit};
use super::state::{MAX_HCP, StateSet, Summary, Universe};
use super::vocabulary::{at_least, hcp};
use crate::constraint::{Pred, all, always, named, never, not};
use contract_bridge::Suit;
use core::fmt;

/// What the possible hands say about a fact
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
        if possible.minus(satisfying).is_empty() {
            Self::Proven
        } else if possible.and(satisfying).is_empty() {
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

/// The status of each class of an abstraction among the possible hands
#[must_use]
pub fn class_statuses(abstraction: &Abstraction, possible: &StateSet, universe: &Universe) -> Vec<Status> {
    (0..abstraction.classes.len())
        .map(|class| {
            let members = universe.set_where(|state| abstraction.classify(state) == Some(class));
            Status::of(possible, &members)
        })
        .collect()
}

/// The range of combined HCP between two sets of hands
#[must_use]
pub fn combined_hcp(a: &StateSet, b: &StateSet, universe: &Universe) -> Option<(u8, u8)> {
    let (a, b) = (universe.summary(a)?, universe.summary(b)?);
    Some((a.hcp.0 + b.hcp.0, a.hcp.1 + b.hcp.1))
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

/// The partnership has proved game values: enough combined HCP for game
///
/// The bar comes from the goal and the system's margins at the position
/// (see `Margin::game_bar`), set when the system compiles, so the HCP a hand
/// needs falls out of what partner has shown: 10 opposite 15-17, 13 opposite
/// 11-12, and so on.  Until then it's the mandatory bar: 25 proven, or 24
/// with 27 possible.
#[must_use]
pub fn game_values() -> Pred {
    named("game values", crate::constraint::partnership(PairFact::GameValues, Status::Proven))
}

/// No major fit is proven yet
#[must_use]
pub fn no_major_fit() -> Pred {
    named("no major fit", all(vec![not(fit(Suit::Spades)), not(fit(Suit::Hearts))]))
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairFact {
    /// The partnership holds at least this much HCP
    CombinedHcp(u8),
    /// This sided fit, seen from the hand making the call
    Fit(Suit, SidedFit),
    /// The partnership holds at least this many cards in the suit
    CombinedLength(Suit, u8),
    /// The partnership holds game values: combined HCP at the position's bar
    /// (the mandatory one until the system sets it)
    GameValues,
    /// The suit is an acceptable part score: 6-0, 5-2 or 4-4 or better
    /// (see [`is_acceptable`](super::fit::is_acceptable))
    Acceptable(Suit),
}

impl fmt::Display for PairFact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CombinedHcp(hcp) => write!(f, "combined {hcp}+ HCP"),
            Self::Fit(suit, kind) => write!(f, "{suit} {kind} fit"),
            Self::CombinedLength(suit, length) => write!(f, "combined {suit} {length}+"),
            Self::GameValues => f.write_str("game values"),
            Self::Acceptable(suit) => write!(f, "{suit} acceptable"),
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
                let proven = |hcp| Self::CombinedHcp(hcp).condition(Status::Proven, partner);
                let mut ways = vec![proven(bar.proven)];
                if let Some((low, possible)) = bar.with_room {
                    ways.push(all(vec![proven(low), not(Self::CombinedHcp(possible).condition(Status::Denied, partner))]));
                }
                return named("game values", crate::constraint::any(ways));
            }
            Self::CombinedHcp(needed) => {
                let (low, high) = partner.hcp;
                let proven = match needed.checked_sub(low) {
                    None | Some(0) => always(),
                    Some(own) if own > MAX_HCP => never(),
                    Some(own) => hcp(own..),
                };
                let denied = match needed.checked_sub(high) {
                    None | Some(0) => never(),
                    Some(own) => hcp(..own),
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
            Self::CombinedLength(suit, needed) => {
                let (low, high) = partner.length(suit);
                let own = |partner: u8| match needed.checked_sub(partner) {
                    None | Some(0) => always(),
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
