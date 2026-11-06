//! Prove a system consistent, or find exactly where it isn't.
//!
//! This walks the auction tree carrying the set of hands each player can still
//! hold, so every finding is exact and comes with an example.  Nothing here
//! knows which abstractions exist: rules reduce to sets of states, so a new
//! abstraction or rule is covered by re-running the check.

use crate::abstractions::abstraction::Abstraction;
use crate::abstractions::fit::is_fit;
use crate::abstractions::state::{HandState, StateSet, Universe};
use crate::system::{Claim, Node, Rule, System, When};
use contract_bridge::auction::{Auction, Call, IllegalCall};
use std::sync::Arc;
use thiserror::Error;

/// A way a system or abstraction is inconsistent
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Finding {
    /// Two calls take the same hands
    #[error("{node}: {first} and {second} overlap on {count} states, e.g. {example}")]
    Overlap {
        /// The auction
        node: String,
        /// One call
        first: Call,
        /// The other call
        second: Call,
        /// How many states they share
        count: usize,
        /// One of them
        example: HandState,
    },
    /// Some hands have no call
    #[error("{node}: no call for {count} states, e.g. {example}")]
    Hole {
        /// The auction
        node: String,
        /// How many states are uncovered
        count: usize,
        /// One of them
        example: HandState,
    },
    /// No hand can make this call, given what was already proved
    #[error("{node}: {call} can never be made")]
    DeadRule {
        /// The auction
        node: String,
        /// The call
        call: Call,
    },
    /// A hand makes the call without the claim being true
    #[error("{node}: {call} claims \"{claim}\", false for {count} states, e.g. {example}")]
    UnsoundClaim {
        /// The auction
        node: String,
        /// The call
        call: Call,
        /// The claim
        claim: String,
        /// How many states break it
        count: usize,
        /// One of them
        example: HandState,
    },
    /// The rule's call breaks the laws of bridge
    #[error("{node}: {call} is illegal here: {source}")]
    IllegalCall {
        /// The auction
        node: String,
        /// The call
        call: Call,
        /// The law it breaks
        source: IllegalCall,
    },
    /// The same call has two rules
    #[error("{node}: {call} has more than one rule")]
    DuplicateCall {
        /// The auction
        node: String,
        /// The call
        call: Call,
    },
    /// No auction reaches this node
    #[error("{node}: no rule leads to this node")]
    UnreachableNode {
        /// The auction
        node: String,
    },
    /// An abstraction leaves a state inside its scope unclassified
    #[error("abstraction {abstraction}: no class for {example}, inside its scope")]
    Unclassified {
        /// The abstraction
        abstraction: String,
        /// The state
        example: HandState,
    },
    /// An abstraction reaches outside its scope
    #[error("abstraction {abstraction}: classifies {example}, outside its scope")]
    ScopeLeak {
        /// The abstraction
        abstraction: String,
        /// The state
        example: HandState,
    },
    /// An abstraction names a class it doesn't list
    #[error("abstraction {abstraction}: unknown class {class}")]
    UnknownClass {
        /// The abstraction
        abstraction: String,
        /// The class index
        class: usize,
    },
    /// No hand falls in a class
    #[error("abstraction {abstraction}: class {class} is empty")]
    EmptyClass {
        /// The abstraction
        abstraction: String,
        /// The class
        class: String,
    },
}

/// What one call proves
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// The calls before this one
    pub auction: Vec<Call>,
    /// The call
    pub call: Call,
    /// Exactly the hands that make this call here
    pub hands: StateSet,
    /// Exactly the hands partner can still hold
    pub partner: StateSet,
}

/// The outcome of checking a system
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Analysis {
    /// Everything inconsistent; empty means proved consistent
    pub findings: Vec<Finding>,
    /// What each reachable call proves, in tree order
    pub proofs: Vec<Proof>,
}

/// Print an auction, naming the root
#[must_use]
pub fn node_name(auction: &[Call]) -> String {
    if auction.is_empty() {
        return "opening".to_owned();
    }
    let calls: Vec<String> = auction.iter().map(ToString::to_string).collect();
    calls.join(" ")
}

/// Check a system and the abstractions it stands on
#[must_use]
pub fn check(system: &System, abstractions: &[Arc<Abstraction>], universe: &Universe) -> Analysis {
    let mut walker = Walker {
        system,
        universe,
        visited: vec![false; system.nodes.len()],
        analysis: Analysis::default(),
    };

    for abstraction in abstractions {
        walker.analysis.findings.extend(abstraction.check(universe));
    }

    walker.walk(&[], core::array::from_fn(|_| universe.all()));

    for (node, _) in system.nodes.iter().zip(&walker.visited).filter(|(_, seen)| !**seen) {
        walker.analysis.findings.push(Finding::UnreachableNode {
            node: node_name(&node.auction),
        });
    }
    walker.analysis
}

struct Walker<'a> {
    system: &'a System,
    universe: &'a Universe,
    visited: Vec<bool>,
    analysis: Analysis,
}

impl Walker<'_> {
    fn node_at(&self, auction: &[Call]) -> Option<usize> {
        self.system.nodes.iter().position(|node| node.auction == auction)
    }

    /// Check the node at this auction, if any, then the nodes below it
    ///
    /// `knowledge` holds the hands each position can have, by call order.
    /// Opponents are assumed silent: their passes prove nothing.
    fn walk(&mut self, auction: &[Call], knowledge: [StateSet; 4]) {
        let Some(index) = self.node_at(auction) else {
            return;
        };
        let system = self.system;
        let node = &system.nodes[index];

        if core::mem::replace(&mut self.visited[index], true) {
            return;
        }

        let position = auction.len() % 4;
        let reach = &knowledge[position];
        let partner = knowledge[(position + 2) % 4].clone();
        let sets = self.rule_sets(node, reach);

        self.check_coverage(node, reach, &sets);

        let mut live = Vec::new();

        for (rule, hands) in node.rules.iter().zip(sets) {
            if hands.is_empty() {
                self.analysis.findings.push(Finding::DeadRule {
                    node: node_name(auction),
                    call: rule.call,
                });
                continue;
            }

            self.check_legal(auction, rule);
            self.check_claims(auction, rule, &hands, &partner);

            self.analysis.proofs.push(Proof {
                auction: auction.to_vec(),
                call: rule.call,
                hands: hands.clone(),
                partner: partner.clone(),
            });
            live.push((rule.call, hands));
        }

        for (call, hands) in live {
            let mut after = knowledge.clone();
            after[position] = hands;

            let mut next = auction.to_vec();
            next.push(call);
            if self.node_at(&next).is_none() {
                next.push(Call::Pass);
            }
            self.walk(&next, after);
        }
    }

    /// The hands making each rule's call, before overlaps are resolved
    fn rule_sets(&self, node: &Node, reach: &StateSet) -> Vec<StateSet> {
        let universe = self.universe;
        let explicit: Vec<Option<StateSet>> = node
            .rules
            .iter()
            .map(|rule| match &rule.when {
                When::Pred(pred) => Some(reach.and(&pred.set(universe))),
                When::Otherwise => None,
            })
            .collect();

        let remainder = explicit
            .iter()
            .flatten()
            .fold(reach.clone(), |rest, set| rest.minus(set));

        explicit
            .into_iter()
            .map(|set| set.unwrap_or_else(|| remainder.clone()))
            .collect()
    }

    fn check_coverage(&mut self, node: &Node, reach: &StateSet, sets: &[StateSet]) {
        let name = node_name(&node.auction);

        for (index, (first, first_set)) in node.rules.iter().zip(sets).enumerate() {
            for (second, second_set) in node.rules.iter().zip(sets).skip(index + 1) {
                if first.call == second.call {
                    self.analysis.findings.push(Finding::DuplicateCall {
                        node: name.clone(),
                        call: first.call,
                    });
                }

                let shared = first_set.and(second_set);
                if let Some(example) = self.universe.example(&shared) {
                    self.analysis.findings.push(Finding::Overlap {
                        node: name.clone(),
                        first: first.call,
                        second: second.call,
                        count: shared.count(),
                        example,
                    });
                }
            }
        }

        let uncovered = sets.iter().fold(reach.clone(), |rest, set| rest.minus(set));
        if let Some(example) = self.universe.example(&uncovered) {
            self.analysis.findings.push(Finding::Hole {
                node: name,
                count: uncovered.count(),
                example,
            });
        }
    }

    fn check_legal(&mut self, auction: &[Call], rule: &Rule) {
        let mut replay = Auction::new();

        // Earlier calls were checked when their own rules were visited.
        if replay.try_extend(auction.iter().copied()).is_err() {
            return;
        }
        if let Err(source) = replay.can_push(rule.call) {
            self.analysis.findings.push(Finding::IllegalCall {
                node: node_name(auction),
                call: rule.call,
                source,
            });
        }
    }

    fn check_claims(&mut self, auction: &[Call], rule: &Rule, hands: &StateSet, partner: &StateSet) {
        let universe = self.universe;

        for claim in &rule.claims {
            let test = claim_test(claim, partner, universe);
            let broken = universe.set_where(|state| !test(state)).and(hands);

            if let Some(example) = universe.example(&broken) {
                self.analysis.findings.push(Finding::UnsoundClaim {
                    node: node_name(auction),
                    call: rule.call,
                    claim: claim.to_string(),
                    count: broken.count(),
                    example,
                });
            }
        }
    }
}

/// A test of whether a claim is true for a hand against every hand partner holds
///
/// Strength and fit only grow with partner's values, so partner's minimums decide
/// them.  The hands are bounded independently, which can only make a claim harder
/// to prove, never easier.
fn claim_test<'a>(
    claim: &'a Claim,
    partner: &StateSet,
    universe: &Universe,
) -> Box<dyn Fn(&HandState) -> bool + 'a> {
    match claim {
        Claim::Own(pred) => Box::new(|state| pred.holds(state)),
        Claim::PartnershipHcp(needed) => {
            let minimum = universe.iter(partner).map(|other| other.hcp).min().unwrap_or(0);
            Box::new(move |state| state.hcp + minimum >= *needed)
        }
        Claim::Fit(suit) => {
            let lengths = universe.iter(partner).map(|other| other.len(*suit));
            let minimum = lengths.min().unwrap_or(0);
            Box::new(move |state| is_fit(state.len(*suit), minimum))
        }
    }
}
