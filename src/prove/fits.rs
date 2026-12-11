//! Where a constructive auction can stop in a suit part score without a fit.
//!
//! A suit contract is acceptable when our side holds at least 6-0, 5-2 or
//! 4-4 in trumps, either way round: 4-3, 5-1 and shorter are not.  Over every
//! uncontested auction (the opponents always pass) this finds the lines that
//! stop in a suit where the two hands, as the auction leaves them, can hold
//! an unacceptable fit.  Notrump contracts are out of scope, and so are the
//! auctions with a single bid (an opening passed out).
//!
//! The hands are a rectangle, as in [`super::goals`]: every hand the declaring
//! side's bidder can hold, against every hand partner can hold when passing.
//! Pairs are counted independently, so a pair needing more than 13 cards in
//! some suit can count; that only overstates.

use crate::abstractions::state::{HandState, StateSet, Universe};
use crate::check::node_name;
use crate::system::author::Authored;
use contract_bridge::auction::Call;
use contract_bridge::{Bid, Suit};
use core::fmt;
use std::collections::HashSet;

pub use crate::abstractions::fit::is_acceptable;

/// One constructive line that can stop in an unacceptable suit contract
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unacceptable {
    /// The whole auction, up to partner's pass of the contract
    pub auction: Vec<Call>,
    /// The contract
    pub contract: Bid,
    /// Pairs of states (bidder, passer) with an unacceptable fit
    pub pairs: u64,
    /// Every pair of states
    pub total: u64,
    /// One unacceptable pair: the bidder's hand, then partner's
    pub example: (HandState, HandState),
}

impl fmt::Display for Unacceptable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (bidder, passer) = &self.example;
        let suit = self.contract.strain.suit().expect("a suit contract");
        write!(
            f,
            "{}: {} in {} of {} pairs, e.g. {}-{} ({bidder} opposite {passer})",
            node_name(&self.auction),
            self.contract,
            self.pairs,
            self.total,
            bidder.len(suit),
            passer.len(suit),
        )
    }
}

/// Whether the side not making the call at `index` only passes
fn silent_opponents(auction: &[Call], index: usize) -> bool {
    auction.iter().enumerate().filter(|(at, _)| (at + index) % 2 == 1).all(|(_, call)| *call == Call::Pass)
}

/// Pairs with an unacceptable fit in this suit, and an example
fn unacceptable_pairs(bidder: &StateSet, passer: &StateSet, suit: Suit, universe: &Universe) -> (u64, u64, Option<(HandState, HandState)>) {
    let histogram = |set: &StateSet| {
        let mut counts = [0u64; 14];
        let mut examples: [Option<HandState>; 14] = Default::default();
        for state in universe.iter(set) {
            let length = usize::from(state.len(suit));
            counts[length] += 1;
            examples[length].get_or_insert(*state);
        }
        (counts, examples)
    };
    let (mine, my_examples) = histogram(bidder);
    let (theirs, their_examples) = histogram(passer);
    let mut pairs = 0;
    let mut example = None;
    for (a, count_a) in mine.iter().enumerate().filter(|(_, count)| **count > 0) {
        for (b, count_b) in theirs.iter().enumerate().filter(|(_, count)| **count > 0) {
            #[allow(clippy::cast_possible_truncation)]
            if a + b <= 13 && !is_acceptable(a as u8, b as u8) {
                pairs += count_a * count_b;
                if example.is_none() {
                    example = my_examples[a].zip(their_examples[b]);
                }
            }
        }
    }
    let total = mine.iter().sum::<u64>() * theirs.iter().sum::<u64>();
    (pairs, total, example)
}

/// Every constructive line that can stop in an unacceptable suit contract
#[must_use]
pub fn check_unacceptable(authored: &Authored, universe: &Universe) -> Vec<Unacceptable> {
    check_unacceptable_in(&crate::prove::Context::new(authored, universe))
}

/// [`check_unacceptable`] over a system already compiled
#[must_use]
pub fn check_unacceptable_in(context: &crate::prove::Context<'_>) -> Vec<Unacceptable> {
    let (universe, analysis) = (context.universe, &context.base);
    let authored_at = |auction: &[Call]| context.position(auction).is_some();
    let mut seen = HashSet::new();
    let mut found = Vec::new();

    let mut judge = |auction: Vec<Call>, bidder: &StateSet, passer: &StateSet| {
        let Some(index) = auction.iter().rposition(|call| matches!(call, Call::Bid(_))) else { return };
        let Call::Bid(contract) = auction[index] else { return };
        let Some(suit) = contract.strain.suit() else { return };
        let bids = auction.iter().filter(|call| matches!(call, Call::Bid(_))).count();
        if bids < 2 || !silent_opponents(&auction, index) || !seen.insert(auction.clone()) {
            return;
        }
        let (pairs, total, example) = unacceptable_pairs(bidder, passer, suit, universe);
        if let Some(example) = example {
            found.push(Unacceptable { auction, contract, pairs, total, example });
        }
    };

    // Partner passes the bid, by a rule
    for proof in &analysis.proofs {
        let n = proof.auction.len();
        if proof.call != Call::Pass || n < 2 || proof.auction[n - 1] != Call::Pass || !matches!(proof.auction[n - 2], Call::Bid(_)) {
            continue;
        }
        let mut auction = proof.auction.clone();
        auction.push(Call::Pass);
        judge(auction, &proof.partner, &proof.hands);
    }

    // Partner passes the bid because nothing is authored for them
    for (auction, knowledge, _) in &analysis.positions {
        let n = auction.len();
        if n == 0 || !matches!(auction[n - 1], Call::Bid(_)) {
            continue;
        }
        let mut turn = auction.clone();
        turn.push(Call::Pass);
        if authored_at(&turn) {
            continue;
        }
        let bidder = &knowledge[(n - 1) % 4];
        let passer = &knowledge[(n + 1) % 4];
        turn.push(Call::Pass);
        judge(turn, bidder, passer);
    }
    found
}
