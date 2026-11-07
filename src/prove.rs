//! Statements a system should make true, proved or disproved over every hand.
//!
//! Rules say how to bid; assertions say what the bidding should then prove.
//! They aren't rules and change nothing.  The checker either proves each one
//! for every hand that can reach it, or returns the hands that break it.
//!
//! The same goes for discriminators: each is either needed, because dropping
//! it leaves hands with no single bid, or a choice that only changes bids.

use crate::abstractions::state::{StateSet, Universe};
use crate::abstractions::vocabulary;
use crate::check::{Analysis, Finding, check, node_name};
use crate::constraint::Pred;
use crate::system::author::Authored;
use crate::system::compile::compile;
use crate::system::calls;
use crate::system::System;
use contract_bridge::auction::Call;
use core::fmt;
use std::collections::HashSet;

/// A statement that a call, at a point in the auction, proves something
#[derive(Debug, Clone)]
pub struct Assertion {
    /// The calls before it
    pub auction: Vec<Call>,
    /// The call
    pub call: Call,
    /// What every hand making the call should satisfy
    pub proves: Pred,
}

impl Assertion {
    /// Assert that `call`, after the space-separated `auction`, proves `pred`
    ///
    /// # Panics
    ///
    /// When a call is malformed, which is a bug in the assertion.
    #[must_use]
    pub fn proves(auction: &str, call: &str, pred: Pred) -> Self {
        Self {
            auction: calls(auction),
            call: calls(call)[0],
            proves: pred,
        }
    }
}

impl fmt::Display for Assertion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} proves {}", node_name(&self.auction), self.call, self.proves)
    }
}

/// What the checker found for an assertion
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Every hand making the call satisfies it
    Proved,
    /// These hands make the call and break it
    Disproved(StateSet),
    /// No hand can make the call there
    Unreachable,
}

/// Prove or disprove each assertion against a checked system
#[must_use]
pub fn prove(assertions: &[Assertion], analysis: &Analysis, universe: &Universe) -> Vec<Outcome> {
    assertions
        .iter()
        .map(|assertion| {
            let Some(proof) = analysis
                .proofs
                .iter()
                .find(|proof| proof.auction == assertion.auction && proof.call == assertion.call)
            else {
                return Outcome::Unreachable;
            };

            let satisfying = assertion.proves.resolve(&proof.partner, universe).set(universe);
            let breaking = proof.hands.minus(&satisfying);
            if breaking.is_empty() {
                Outcome::Proved
            } else {
                Outcome::Disproved(breaking)
            }
        })
        .collect()
}

/// Panic, with every hand that breaks it, unless the assertion holds
///
/// For use in tests: an assertion about a system is a test case.
///
/// # Panics
///
/// When the assertion is disproved or its call is unreachable.
pub fn assert_proves(authored: &Authored, assertion: &Assertion) {
    let universe = Universe::new();
    let system = compile(authored, &universe).system;
    let analysis = check(&system, &vocabulary::all(), &universe);

    match &prove(core::slice::from_ref(assertion), &analysis, &universe)[0] {
        Outcome::Proved => {}
        Outcome::Unreachable => panic!("UNREACHABLE: {assertion}"),
        Outcome::Disproved(hands) => {
            let example = universe.example(hands).map(|state| state.to_string()).unwrap_or_default();
            let summary = universe.summary(hands).map(|summary| summary.to_string()).unwrap_or_default();
            panic!(
                "DISPROVED: {assertion}\n  by {} states, e.g. {example}\n  all of them: {summary}",
                hands.count()
            );
        }
    }
}

/// Whether a discriminator is needed, and what dropping it would do
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Necessity {
    /// The discriminator
    pub name: String,
    /// States left without a single call if it were dropped, summed over positions
    pub ties: usize,
    /// States whose call would change if it were dropped, summed over positions
    pub changes: usize,
    /// The positions in the auction compared
    pub positions: usize,
}

impl Necessity {
    /// Whether dropping it leaves ties
    #[must_use]
    pub const fn is_needed(&self) -> bool {
        self.ties > 0
    }
}

/// How many reachable states choose differently in two compiled systems
fn changed(before: &System, analysis: &Analysis, after: &System, universe: &Universe) -> usize {
    let mut counted = HashSet::new();
    let mut changes = 0;

    for (auction, knowledge) in &analysis.positions {
        if !counted.insert(auction.clone()) || !before.positions.iter().any(|node| node.auction == *auction) {
            continue;
        }
        for state in universe.iter(&knowledge[auction.len() % 4]) {
            let call = |system: &System| system.choose(auction, state).map(|rule| rule.call);
            changes += usize::from(call(before) != call(after));
        }
    }
    changes
}

/// States the compiler couldn't decide, summed over positions
fn undecided(findings: &[Finding]) -> usize {
    findings
        .iter()
        .filter_map(|finding| match finding {
            Finding::NeedsDiscriminator { count, .. } => Some(count),
            _ => None,
        })
        .sum()
}

/// Test each discriminator by dropping it and compiling again
///
/// Ties already present with every discriminator in place don't count: only
/// the ties a drop adds show that discriminator is needed.
#[must_use]
pub fn necessity(authored: &Authored, universe: &Universe) -> Vec<Necessity> {
    let compiled = compile(authored, universe);
    let baseline = undecided(&compiled.findings);
    let before = compiled.system;
    let analysis = check(&before, &vocabulary::all(), universe);
    let positions = before.positions.len();

    authored
        .discriminator_names()
        .into_iter()
        .map(|name| {
            let dropped = compile(&authored.without_discriminator(&name), universe);
            let ties = undecided(&dropped.findings).saturating_sub(baseline);
            let changes = changed(&before, &analysis, &dropped.system, universe);
            Necessity { name, ties, changes, positions }
        })
        .collect()
}
