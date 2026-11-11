//! Where a generic node is available: an inspectable test of public information.
//!
//! Availability is data rather than code, so it can be printed and explained
//! like a node's `when`.  It reads only what's public: the auction, and what
//! each seat's calls have proved.  The facts it asks about are the same
//! predicates `when` uses; here they're asked of what a seat has shown.

use super::view::{AuctionView, Role, Who};
use crate::abstractions::knowledge::Status;
use crate::constraint::Pred;
use contract_bridge::Bid;
use core::fmt;
use core::ops::Not;

/// A test of public information at a point in the auction
#[derive(Debug, Clone)]
pub enum Available {
    /// Nowhere
    Never,
    /// The caller has this role
    Role(Role),
    /// Exactly this many calls have been made
    CallCount(usize),
    /// The opening bid came from this generic node
    OpeningWas(String),
    /// The opening bid was this bid
    OpeningBid(Bid),
    /// A seat has made a bid
    HasBid(Who),
    /// A seat's latest bid came from this generic node
    LastBidWas(Who, String),
    /// A seat's calls give this status to a fact about its hand
    Shows {
        /// The seat
        who: Who,
        /// The fact
        fact: Pred,
        /// The status
        status: Status,
    },
    /// Every part holds
    All(Vec<Self>),
    /// Some part holds
    Any(Vec<Self>),
    /// The part doesn't hold
    Not(Box<Self>),
}

/// The caller has this role
#[must_use]
pub const fn role(role: Role) -> Available {
    Available::Role(role)
}

/// Exactly this many calls have been made
#[must_use]
pub const fn call_count(calls: usize) -> Available {
    Available::CallCount(calls)
}

/// The opening bid came from this generic node: its proof held, and it was the bid made
#[must_use]
pub fn opening_was(node: &str) -> Available {
    Available::OpeningWas(node.to_owned())
}

/// The opening bid was this bid, such as `opening_bid("1C")`
///
/// # Panics
///
/// When the bid is malformed, which is a bug in the system using it.
#[must_use]
pub fn opening_bid(bid: &str) -> Available {
    Available::OpeningBid(bid.parse().expect("opening bids are well formed"))
}

/// A seat has made a bid
#[must_use]
pub const fn has_bid(who: Who) -> Available {
    Available::HasBid(who)
}

/// A seat's latest bid came from this generic node, such as
/// `last_bid_was(Who::Partner, "multi 2♦")`
#[must_use]
pub fn last_bid_was(who: Who, node: &str) -> Available {
    Available::LastBidWas(who, node.to_owned())
}

/// A seat's calls have proved this fact about its hand
#[must_use]
pub const fn shows(who: Who, fact: Pred) -> Available {
    Available::Shows {
        who,
        fact,
        status: Status::Proven,
    }
}

/// A seat's calls give this status to a fact about its hand
#[must_use]
pub const fn shows_status(who: Who, fact: Pred, status: Status) -> Available {
    Available::Shows { who, fact, status }
}

impl Available {
    /// Whether this holds at this point in the auction
    #[must_use]
    pub fn holds(&self, view: &AuctionView<'_>) -> bool {
        match self {
            Self::Never => false,
            Self::Role(role) => view.role == *role,
            Self::CallCount(calls) => view.calls == *calls,
            Self::OpeningWas(node) => view.opening_node() == Some(node.as_str()),
            Self::OpeningBid(bid) => view.opening == Some(*bid),
            Self::HasBid(who) => view.bids_by(*who) > 0,
            Self::LastBidWas(who, node) => view.last_bid_node(*who) == Some(node.as_str()),
            Self::Shows { who, fact, status } => view.status(*who, fact) == *status,
            Self::All(parts) => parts.iter().all(|part| part.holds(view)),
            Self::Any(parts) => parts.iter().any(|part| part.holds(view)),
            Self::Not(part) => !part.holds(view),
        }
    }

    /// Both this and the other hold
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        match self {
            Self::All(mut parts) => {
                parts.push(other);
                Self::All(parts)
            }
            first => Self::All(vec![first, other]),
        }
    }

    /// This or the other holds
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        match self {
            Self::Any(mut parts) => {
                parts.push(other);
                Self::Any(parts)
            }
            first => Self::Any(vec![first, other]),
        }
    }
}

impl Not for Available {
    type Output = Self;

    fn not(self) -> Self {
        Self::Not(Box::new(self))
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unopened => "nobody has bid",
            Self::Opener => "opener",
            Self::Responder => "responder",
            Self::Defender => "defender",
        })
    }
}

impl fmt::Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Me => "I",
            Self::Lho => "LHO",
            Self::Partner => "partner",
            Self::Rho => "RHO",
        })
    }
}

fn join(f: &mut fmt::Formatter<'_>, parts: &[Available], separator: &str) -> fmt::Result {
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            f.write_str(separator)?;
        }
        match part {
            Available::All(_) | Available::Any(_) => write!(f, "({part})")?,
            _ => write!(f, "{part}")?,
        }
    }
    Ok(())
}

impl fmt::Display for Available {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Never => f.write_str("nowhere"),
            Self::Role(role) => write!(f, "{role}"),
            Self::CallCount(calls) => write!(f, "after {calls} calls"),
            Self::OpeningWas(node) => write!(f, "the opening was a {node}"),
            Self::OpeningBid(bid) => write!(f, "the opening was {bid}"),
            Self::HasBid(Who::Me) => f.write_str("I have bid"),
            Self::HasBid(who) => write!(f, "{who} has bid"),
            Self::LastBidWas(Who::Me, node) => write!(f, "my last bid was a {node}"),
            Self::LastBidWas(who, node) => write!(f, "{who}'s last bid was a {node}"),
            Self::Shows { who, fact, status: Status::Proven } => write!(f, "{who} showed {fact}"),
            Self::Shows { who, fact, status } => write!(f, "{who}'s {fact} is {status}"),
            Self::All(parts) => join(f, parts, " and "),
            Self::Any(parts) => join(f, parts, " or "),
            Self::Not(part) => write!(f, "not ({part})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstractions::state::{StateSet, Universe};
    use crate::abstractions::vocabulary::at_least;
    use crate::system::calls;
    use contract_bridge::Suit;

    #[test]
    fn reads_role_calls_and_proofs() {
        let universe = Universe::new();
        let diamonds = universe.set_where(|state| state.len(Suit::Diamonds) >= 4);
        let shown: [StateSet; 4] = [diamonds, universe.all(), universe.all(), universe.all()];
        let view = AuctionView::new(&calls("1D P"), &universe, &shown);

        let raise = role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 4)));
        assert!(raise.holds(&view));
        assert!(!(!raise.clone()).holds(&view));
        assert!(!role(Role::Opener).or(call_count(0)).holds(&view));
        assert!(call_count(2).holds(&view));
        assert!(!Available::Never.holds(&view));
        assert!(shows_status(Who::Partner, at_least(Suit::Diamonds, 5), Status::Open).holds(&view));
    }

    #[test]
    fn prints_what_it_tests() {
        let raise = role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 4)));
        assert_eq!(raise.to_string(), "responder and partner showed ♦ 4+");
        assert_eq!((!call_count(0)).to_string(), "not (after 0 calls)");
    }
}
