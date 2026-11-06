//! A bidding system: nodes of the auction tree, each listing its calls.
//!
//! A rule says which hands make a call and what the call claims.  What a call
//! proves is the exact set of hands that reach it, so nothing is written twice.

pub mod demo;

use crate::abstractions::state::HandState;
use crate::constraint::Pred;
use contract_bridge::Suit;
use contract_bridge::auction::Call;
use core::fmt;

/// Which hands make a call
#[derive(Debug, Clone)]
pub enum When {
    /// Hands satisfying a predicate
    Pred(Pred),
    /// Every hand at this node that no other rule takes
    Otherwise,
}

/// Something a call asserts, which the checker must be able to prove
#[derive(Debug, Clone)]
pub enum Claim {
    /// Every hand making the call satisfies this
    Own(Pred),
    /// The partnership holds at least this much HCP
    PartnershipHcp(u8),
    /// The partnership has a fit in this suit
    Fit(Suit),
}

impl fmt::Display for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Own(pred) => write!(f, "hand has {pred}"),
            Self::PartnershipHcp(hcp) => write!(f, "partnership has {hcp}+ HCP"),
            Self::Fit(suit) => write!(f, "partnership has a {suit} fit"),
        }
    }
}

/// One call available at a node
#[derive(Debug, Clone)]
pub struct Rule {
    /// The call
    pub call: Call,
    /// Which hands make it
    pub when: When,
    /// What it asserts
    pub claims: Vec<Claim>,
}

impl Rule {
    /// Make a call on hands satisfying a predicate
    #[must_use]
    pub const fn new(call: Call, pred: Pred) -> Self {
        Self {
            call,
            when: When::Pred(pred),
            claims: Vec::new(),
        }
    }

    /// Make a call on every hand no other rule takes
    #[must_use]
    pub const fn otherwise(call: Call) -> Self {
        Self {
            call,
            when: When::Otherwise,
            claims: Vec::new(),
        }
    }

    /// Add claims
    #[must_use]
    pub fn claims(mut self, claims: Vec<Claim>) -> Self {
        self.claims = claims;
        self
    }
}

/// A point in the auction with rules for the player to act
#[derive(Debug, Clone)]
pub struct Node {
    /// The calls leading here
    pub auction: Vec<Call>,
    /// The calls available
    pub rules: Vec<Rule>,
}

/// A bidding system
#[derive(Debug, Clone, Default)]
pub struct System {
    /// Every authored point in the auction
    pub nodes: Vec<Node>,
}

impl System {
    /// The rule a hand follows after these calls, or `None` if unauthored
    #[must_use]
    pub fn choose(&self, auction: &[Call], state: &HandState) -> Option<&Rule> {
        let rules = &self.nodes.iter().find(|node| node.auction == auction)?.rules;
        let matches = |rule: &&Rule| matches!(&rule.when, When::Pred(pred) if pred.holds(state));
        let otherwise = |rule: &&Rule| matches!(rule.when, When::Otherwise);

        rules.iter().find(matches).or_else(|| rules.iter().find(otherwise))
    }
}
