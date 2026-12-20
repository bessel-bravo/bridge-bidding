//! A bidding system: nodes of the auction tree, each listing its calls.
//!
//! A rule says which hands make a call and what the call claims.  What a call
//! proves is the exact set of hands that reach it, so nothing is written twice.
//!
//! This literal tree is what gets proved.  Systems are written as generic nodes
//! in [`author`], then turned into it by [`compile`].  [`flatten`] prints it
//! back as a plain if/else.

pub mod adjust;
pub mod author;
pub mod available;
pub mod compile;
pub mod dstar;
pub mod describe;
pub mod flatten;
pub mod goal;
pub mod line;
pub mod part_score;
pub mod view;

use crate::abstractions::state::HandState;
use crate::constraint::Pred;
use contract_bridge::Suit;
use contract_bridge::auction::Call;
use core::fmt;

/// Which hands make a call
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum When {
    /// Hands satisfying a predicate
    Pred(Pred),
    /// Every hand at this node that no other rule takes
    Otherwise,
}

/// Something a call asserts, which the checker must be able to prove
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum Claim {
    /// Every hand making the call satisfies this
    Own(Pred),
    /// The partnership holds at least this much HCP
    PartnershipPoints(u8),
    /// The partnership has a fit in this suit
    Fit(Suit),
}

impl fmt::Display for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Own(pred) => write!(f, "hand has {pred}"),
            Self::PartnershipPoints(hcp) => write!(f, "partnership has {hcp}+ TP"),
            Self::Fit(suit) => write!(f, "partnership has a {suit} fit"),
        }
    }
}

/// One call available at a node
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Rule {
    /// The call
    pub call: Call,
    /// Which hands make it
    pub when: When,
    /// What it asserts
    pub claims: Vec<Claim>,
    /// The generic rule this was compiled from, if any
    ///
    /// A generic rule may be unable to fire at some positions it applies to,
    /// like a 13+ response by a passed hand.  That's only a problem if it can't
    /// fire anywhere, which compiling checks instead.
    pub origin: Option<String>,
    /// Why each generic node making this call makes it, for explaining a
    /// choice: empty for a literal rule
    pub why: Vec<Why>,
}

/// One generic node's case for a call: who may make it, and how it beats
/// each other bid on offer
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Why {
    /// The node
    pub node: String,
    /// Which hands may make it, ignoring the other bids
    pub eligible: Pred,
    /// Every other bid on offer and how they're decided
    pub rivals: Vec<Rival>,
}

/// Another bid on offer where a node's call is, and the discriminator steps between them
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Rival {
    /// Its node
    pub node: String,
    /// Its call
    pub call: Call,
    /// Which hands may make it
    pub eligible: Pred,
    /// Each step in order: its name, the hands where ours wins, where theirs does
    pub steps: Vec<(String, Pred, Pred)>,
}

impl Rule {
    /// Make a call on hands satisfying a predicate
    #[must_use]
    pub const fn new(call: Call, pred: Pred) -> Self {
        Self {
            call,
            when: When::Pred(pred),
            claims: Vec::new(),
            origin: None,
            why: Vec::new(),
        }
    }

    /// Make a call on every hand no other rule takes
    #[must_use]
    pub const fn otherwise(call: Call) -> Self {
        Self {
            call,
            when: When::Otherwise,
            claims: Vec::new(),
            origin: None,
            why: Vec::new(),
        }
    }

    /// Add claims
    #[must_use]
    pub fn claims(mut self, claims: Vec<Claim>) -> Self {
        self.claims = claims;
        self
    }

    /// Record the generic rule this came from
    #[must_use]
    pub fn from_generic(mut self, origin: impl Into<String>) -> Self {
        self.origin = Some(origin.into());
        self
    }
}

/// A point in the auction with rules for the player to act
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Position {
    /// The calls leading here
    pub auction: Vec<Call>,
    /// The calls available
    pub rules: Vec<Rule>,
    /// The universe layer its rules and proofs are in
    pub layer: crate::abstractions::state::Layer,
    /// The layer each rule's call leads into, by rule (empty: this one's)
    pub leads_into: Vec<crate::abstractions::state::Layer>,
}

impl Position {
    /// The layer a rule's call leads into
    #[must_use]
    pub fn layer_after(&self, rule: usize) -> crate::abstractions::state::Layer {
        self.leads_into.get(rule).copied().unwrap_or(self.layer)
    }
}

/// Parse a space-separated list of calls
///
/// # Panics
///
/// When a call is malformed, which is a bug in the system or test using it.
#[must_use]
pub fn calls(text: &str) -> Vec<Call> {
    text.split_whitespace()
        .map(|call| call.parse().expect("system calls are well formed"))
        .collect()
}

/// Between the names of the generic nodes a call came from, when several
/// nodes make the same call
pub const ORIGIN_SEPARATOR: &str = " / ";

/// Whether a rule's origin includes this generic node
#[must_use]
pub fn origin_includes(origin: &str, node: &str) -> bool {
    origin.split(ORIGIN_SEPARATOR).any(|part| part == node)
}

/// A bidding system as a literal tree
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct System {
    /// Every point in the auction with rules
    pub positions: Vec<Position>,
    /// Where each auction's position is, built on first use
    #[serde(skip)]
    index: std::sync::OnceLock<std::collections::HashMap<Vec<Call>, usize>>,
}

impl From<Vec<Position>> for System {
    fn from(positions: Vec<Position>) -> Self {
        Self { positions, index: std::sync::OnceLock::new() }
    }
}

impl System {
    /// The position after these calls, if it has rules
    #[must_use]
    pub fn position(&self, auction: &[Call]) -> Option<&Position> {
        let index = self.index.get_or_init(|| {
            // Reversed: the first, where two share an auction.
            self.positions.iter().enumerate().rev().map(|(at, position)| (position.auction.clone(), at)).collect()
        });
        index.get(auction).map(|&at| &self.positions[at])
    }

    /// The generic node that made each call of an auction, where known
    #[must_use]
    pub fn history(&self, auction: &[Call]) -> Vec<Option<String>> {
        (0..auction.len())
            .map(|index| {
                let position = self.position(&auction[..index])?;
                let rule = position.rules.iter().find(|rule| rule.call == auction[index])?;
                rule.origin.clone()
            })
            .collect()
    }

    /// The rule a hand follows after these calls, or `None` if unauthored
    #[must_use]
    pub fn choose(&self, auction: &[Call], state: &HandState) -> Option<&Rule> {
        let rules = &self.position(auction)?.rules;
        let matches = |rule: &&Rule| matches!(&rule.when, When::Pred(pred) if pred.holds(state));
        let otherwise = |rule: &&Rule| matches!(rule.when, When::Otherwise);

        rules.iter().find(matches).or_else(|| rules.iter().find(otherwise))
    }
}
