//! Prove a system consistent, or find exactly where it isn't.
//!
//! This walks the auction tree carrying the set of hands each player can still
//! hold, so every finding is exact and comes with an example.  Nothing here
//! knows which abstractions exist: rules reduce to sets of states, so a new
//! abstraction or rule is covered by re-running the check.

use crate::abstractions::abstraction::Abstraction;
use crate::abstractions::fit::is_fit;
use crate::abstractions::state::{HandState, Layer, StateSet, Universe};
use crate::system::{Claim, Position, Rule, System, When};
use contract_bridge::auction::{Auction, Call, IllegalCall};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;

/// A way a system or abstraction is inconsistent
#[derive(Debug, Error, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    ///
    /// For a generic node, `node` names it, and it can't fire anywhere.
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
    /// Two bids compete for hands and no discriminator decides between them
    #[error("{node}: {first} and {second} need a discriminator for {count} states, e.g. {example}")]
    NeedsDiscriminator {
        /// The auction
        node: String,
        /// One call
        first: Call,
        /// The other call
        second: Call,
        /// How many states are undecided
        count: usize,
        /// One of them
        example: HandState,
    },
    /// Discriminators go in a circle or contradict, so eligible hands have no winner
    #[error("{node}: discriminators leave no winner for {count} eligible states, e.g. {example}")]
    DiscriminatorCycle {
        /// The auction
        node: String,
        /// How many states are affected
        count: usize,
        /// One of them
        example: HandState,
    },
    /// A discriminator never decided anything
    #[error("discriminator {discriminator} never decides anything")]
    UnusedDiscriminator {
        /// The discriminator
        discriminator: String,
    },
    /// An availability test names a node the system doesn't have, so it
    /// never holds: a node renamed or removed
    #[error("{node}: availability names {name}, which isn't a node")]
    UnknownNode {
        /// The node whose availability, or "margin" for the game bars
        node: String,
        /// The missing name
        name: String,
    },
    /// A generic node declares no stage (see [`crate::system::view::Stage`])
    #[error("generic node {node} declares no stage")]
    NoStage {
        /// The generic node
        node: String,
    },
    /// A generic node's availability holds outside the one stage it declares
    #[error("generic node {node} declares {declared} but is available in {stage}, e.g. after {example}")]
    OutOfStage {
        /// The generic node
        node: String,
        /// The stage it declares
        declared: String,
        /// The stage it's also available in
        stage: String,
        /// An auction there
        example: String,
    },
    /// A generic node is never available anywhere the auction reaches
    #[error("generic node {node} is never available")]
    NeverAvailable {
        /// The generic node
        node: String,
    },
    /// An abstraction draws a boundary that core abstractions can't express
    #[error("abstraction {abstraction}: splits a core cell, separating {first} from {second}")]
    NotDefinable {
        /// The abstraction
        abstraction: String,
        /// A state in one class
        first: HandState,
        /// A state in another, indistinguishable by core abstractions
        second: HandState,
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
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Proof {
    /// The calls before this one
    pub auction: Vec<Call>,
    /// The call
    pub call: Call,
    /// Exactly the hands that make this call here
    pub hands: StateSet,
    /// Exactly the hands partner can still hold
    pub partner: StateSet,
    /// The universe layer `hands` and `partner` are in
    pub layer: Layer,
}

/// The outcome of checking a system
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Analysis {
    /// Everything inconsistent; empty means proved consistent
    pub findings: Vec<Finding>,
    /// What each reachable call proves, in tree order
    pub proofs: Vec<Proof>,
    /// The hands each seat can hold at each reachable point, by call
    /// order, and the universe layer they're in
    pub positions: Vec<(Vec<Call>, [StateSet; 4], Layer)>,
    /// Lookups by auction, built on first use: an analysis isn't changed
    /// once it's read
    #[serde(skip)]
    index: Lookup,
}

/// Where each auction's position and proofs are, by index
#[derive(Debug, Clone, Default)]
struct Lookup(std::sync::OnceLock<Index>);

#[derive(Debug, Clone, Default)]
struct Index {
    positions: HashMap<Vec<Call>, usize>,
    proofs: HashMap<Vec<Call>, Vec<usize>>,
}

/// Every lookup is the same: it only caches what the analysis holds
impl PartialEq for Lookup {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Lookup {}

impl Analysis {
    fn index(&self) -> &Index {
        self.index.0.get_or_init(|| {
            let mut index = Index::default();
            for (at, (calls, _, _)) in self.positions.iter().enumerate() {
                index.positions.entry(calls.clone()).or_insert(at);
            }
            for (at, proof) in self.proofs.iter().enumerate() {
                index.proofs.entry(proof.auction.clone()).or_default().push(at);
            }
            index
        })
    }

    /// The hands each seat can hold after these calls, by call order
    #[must_use]
    pub fn knowledge_at(&self, auction: &[Call]) -> Option<&[StateSet; 4]> {
        self.index().positions.get(auction).map(|&at| &self.positions[at].1)
    }

    /// The proofs of every call made after these calls
    pub fn proofs_at(&self, auction: &[Call]) -> impl Iterator<Item = &Proof> {
        self.index().proofs.get(auction).into_iter().flatten().map(|&at| &self.proofs[at])
    }

    /// The proof of this call after these calls, if it's made
    #[must_use]
    pub fn proof(&self, auction: &[Call], call: Call) -> Option<&Proof> {
        self.proofs_at(auction).find(|proof| proof.call == call)
    }

    /// The same analysis with every proof and position in the base layer:
    /// for checks that read only base facts (HCP, lengths), so key-card
    /// positions take part with their key cards forgotten
    #[must_use]
    pub fn in_base(&self, universe: &Universe) -> Self {
        use rayon::prelude::*;
        let down = |set: &StateSet, layer: Layer| match layer {
            Layer::Base => set.clone(),
            // From a copy, so the analysis's own set stays packed.
            Layer::Slam => universe.convert(&set.packed(), layer, Layer::Base).packed(),
        };
        Self {
            findings: self.findings.clone(),
            proofs: self
                .proofs
                .par_iter()
                .map(|proof| Proof {
                    hands: down(&proof.hands, proof.layer),
                    partner: down(&proof.partner, proof.layer),
                    layer: Layer::Base,
                    ..proof.clone()
                })
                .collect(),
            positions: self
                .positions
                .par_iter()
                .map(|(calls, knowledge, layer)| (calls.clone(), knowledge.clone().map(|set| down(&set, *layer)), Layer::Base))
                .collect(),
            index: Lookup::default(),
        }
    }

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

/// Prove an abstraction costs nothing: its classes are unions of core cells
///
/// A core cell is the hands that every core abstraction treats alike.  If an
/// abstraction never splits one, it can be written in terms of the core.  If
/// it does, it needs its own scope, or a wider base.
#[must_use]
pub fn check_definable(
    abstraction: &Abstraction,
    core: &[Arc<Abstraction>],
    universe: &Universe,
) -> Option<Finding> {
    let mut cells = HashMap::new();

    for state in universe.iter(&universe.all()) {
        let cell: Vec<Option<usize>> = core.iter().map(|core| core.classify(state)).collect();
        let (first, class) = *cells.entry(cell).or_insert((*state, abstraction.classify(state)));

        if class != abstraction.classify(state) {
            return Some(Finding::NotDefinable {
                abstraction: abstraction.name.clone(),
                first,
                second: *state,
            });
        }
    }
    None
}

/// Check a system and the abstractions it stands on
#[must_use]
pub fn check(system: &System, abstractions: &[Arc<Abstraction>], universe: &Universe) -> Analysis {
    let walker = Walker {
        system,
        universe,
        index: system.positions.iter().enumerate().rev().map(|(at, node)| (node.auction.as_slice(), at)).collect(),
    };
    let mut out = Walked::default();

    for abstraction in abstractions {
        out.analysis.findings.extend(abstraction.check(universe));
    }

    walker.walk(&mut out, &[], core::array::from_fn(|_| universe.all()), Layer::Base);

    let mut visited = vec![false; system.positions.len()];
    for at in out.visited {
        visited[at] = true;
    }
    for (node, _) in system.positions.iter().zip(&visited).filter(|(_, seen)| !**seen) {
        out.analysis.findings.push(Finding::UnreachableNode {
            node: node_name(&node.auction),
        });
    }
    out.analysis
}

struct Walker<'a> {
    system: &'a System,
    universe: &'a Universe,
    /// Each position by its auction: the first, where two share one
    index: HashMap<&'a [Call], usize>,
}

/// What walking one subtree finds, in tree order: subtrees walked apart
/// are joined in order, so the result is the same as one walk
#[derive(Default)]
struct Walked {
    visited: Vec<usize>,
    analysis: Analysis,
}

impl Walked {
    fn join(&mut self, later: Self) {
        self.visited.extend(later.visited);
        self.analysis.findings.extend(later.analysis.findings);
        self.analysis.proofs.extend(later.analysis.proofs);
        self.analysis.positions.extend(later.analysis.positions);
    }
}

/// Subtrees this shallow are walked in parallel; deeper ones in one walk
const PARALLEL_DEPTH: usize = 16;

impl<'a> Walker<'a> {
    fn node_at(&self, auction: &[Call]) -> Option<usize> {
        self.index.get(auction).copied()
    }

    /// Check the node at this auction, if any, then the nodes below it
    ///
    /// `knowledge` holds the hands each position can have, by call order.
    /// Opponents are assumed silent: their passes prove nothing.
    ///
    /// `from` is the layer `knowledge` is in: it moves to the position's own.
    ///
    /// Every auction is reached by one path, so each position is walked once.
    fn walk(&self, out: &mut Walked, auction: &[Call], knowledge: [StateSet; 4], from: Layer) {
        let Some(index) = self.node_at(auction) else {
            return;
        };
        let system = self.system;
        let node = &system.positions[index];
        out.visited.push(index);

        let layer = node.layer;
        let knowledge = if from == layer {
            knowledge
        } else {
            let mut moved = knowledge.map(|set| self.universe.convert(&set, from, layer));
            self.universe.layer(layer).within_deal(&mut moved);
            moved
        };
        let universe = self.universe.layer(layer);
        out.analysis.positions.push((auction.to_vec(), knowledge.each_ref().map(StateSet::packed), layer));

        let position = auction.len() % 4;
        let reach = &knowledge[position];
        let partner = knowledge[(position + 2) % 4].clone();
        let sets = rule_sets(universe, node, reach);

        check_coverage(out, universe, node, reach, &sets);

        let mut live = Vec::new();

        for (rule_index, (rule, hands)) in node.rules.iter().zip(sets).enumerate() {
            if hands.is_empty() {
                if rule.origin.is_none() {
                    out.analysis.findings.push(Finding::DeadRule {
                        node: node_name(auction),
                        call: rule.call,
                    });
                }
                continue;
            }

            check_legal(out, auction, rule);
            check_claims(out, universe, auction, rule, &hands, &partner);

            out.analysis.proofs.push(Proof {
                auction: auction.to_vec(),
                call: rule.call,
                // Kept packed: there are hundreds of thousands.
                hands: hands.packed(),
                partner: partner.packed(),
                layer,
            });
            live.push((rule.call, hands, node.layer_after(rule_index)));
        }

        let child = |out: &mut Walked, (call, hands, next_layer): (Call, StateSet, Layer)| {
            let mut after = knowledge.clone();
            after[position] = hands;
            universe.within_deal(&mut after);
            // The call leads into the layer the compiler gave it.
            let after = if next_layer == layer { after } else { after.map(|set| self.universe.convert(&set, layer, next_layer)) };

            let mut next = auction.to_vec();
            next.push(call);
            // A position with rules records itself when walked, in its own layer.
            if self.node_at(&next).is_none() {
                out.analysis.positions.push((next.clone(), after.each_ref().map(StateSet::packed), next_layer));
                next.push(Call::Pass);
            }
            self.walk(out, &next, after, next_layer);
        };
        if auction.len() < PARALLEL_DEPTH && live.len() > 1 {
            use rayon::prelude::*;
            let parts: Vec<Walked> = live
                .into_par_iter()
                .map(|each| {
                    let mut part = Walked::default();
                    child(&mut part, each);
                    part
                })
                .collect();
            for part in parts {
                out.join(part);
            }
        } else {
            for each in live {
                child(out, each);
            }
        }
    }
}

/// The hands making each rule's call, before overlaps are resolved
fn rule_sets(universe: &Universe, node: &Position, reach: &StateSet) -> Vec<StateSet> {
        let explicit: Vec<Option<StateSet>> = node
            .rules
            .iter()
            .map(|rule| match &rule.when {
                When::Pred(pred) => Some(pred.within(universe, reach)),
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

fn check_coverage(out: &mut Walked, universe: &Universe, node: &Position, reach: &StateSet, sets: &[StateSet]) {
        let name = node_name(&node.auction);

        for (index, (first, first_set)) in node.rules.iter().zip(sets).enumerate() {
            for (second, second_set) in node.rules.iter().zip(sets).skip(index + 1) {
                if first.call == second.call {
                    out.analysis.findings.push(Finding::DuplicateCall {
                        node: name.clone(),
                        call: first.call,
                    });
                }

                let shared = first_set.and(second_set);
                if let Some(example) = universe.example(&shared) {
                    out.analysis.findings.push(Finding::Overlap {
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
        if let Some(example) = universe.example(&uncovered) {
            out.analysis.findings.push(Finding::Hole {
                node: name,
                count: uncovered.count(),
                example,
            });
        }
    }

fn check_legal(out: &mut Walked, auction: &[Call], rule: &Rule) {
        let mut replay = Auction::new();

        // Earlier calls were checked when their own rules were visited.
        if replay.try_extend(auction.iter().copied()).is_err() {
            return;
        }
        if let Err(source) = replay.can_push(rule.call) {
            out.analysis.findings.push(Finding::IllegalCall {
                node: node_name(auction),
                call: rule.call,
                source,
            });
        }
    }

fn check_claims(out: &mut Walked, universe: &Universe, auction: &[Call], rule: &Rule, hands: &StateSet, partner: &StateSet) {

        for claim in &rule.claims {
            let test = claim_test(claim, partner, universe);
            let broken = universe.set_where(|state| !test(state)).and(hands);

            if let Some(example) = universe.example(&broken) {
                out.analysis.findings.push(Finding::UnsoundClaim {
                    node: node_name(auction),
                    call: rule.call,
                    claim: claim.to_string(),
                    count: broken.count(),
                    example,
                });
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
        Claim::PartnershipPoints(needed) => {
            let minimum = universe.iter(partner).map(|other| other.points()).min().unwrap_or(0);
            Box::new(move |state| state.points() + minimum >= *needed)
        }
        Claim::Fit(suit) => {
            let lengths = universe.iter(partner).map(|other| other.len(*suit));
            let minimum = lengths.min().unwrap_or(0);
            Box::new(move |state| is_fit(state.len(*suit), minimum))
        }
    }
}
