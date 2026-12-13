//! Lines reaching 3NT with a suspect major unstopped: a report, not a rule.
//!
//! A major is suspect where neither partner has shown 4+ in it and the
//! partnership can't prove 5+ (one hand's cards plus what the other has
//! shown).  A pair is unsafe in 3NT when the hands aren't both balanced and
//! some suspect major is stopped (A, Kx, Qxx, or 4+ cards) by neither.
//!
//! Only uncontested auctions ending in our 3NT, made by a node that isn't a
//! book game, are judged.  Pairs are counted over the hidden base (each side's
//! states at the final pass, wow hands left out); the deck's limits between
//! the two hands are ignored.

use super::Context;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::state::{HandState, StateSet, Universe};
use crate::abstractions::vocabulary;
use crate::check::node_name;
use contract_bridge::auction::{Auction, Call};
use contract_bridge::{Strain, Suit};
use std::collections::HashMap;

const MAJORS: [Suit; 2] = [Suit::Hearts, Suit::Spades];

/// One line ending in 3NT, with its unsafe pairs
#[derive(Debug, Clone)]
pub struct SuspectLine {
    /// The auction, ending in 3NT and passes
    pub auction: Vec<Call>,
    /// The node that bid 3NT
    pub node: String,
    /// Pairs where a suspect major is unstopped and the hands aren't both balanced
    pub unsafe_pairs: u64,
    /// Every pair reaching the line
    pub pairs: u64,
    /// One unsafe pair
    pub example: String,
}

/// What a hand shows about the majors, for this report
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    balanced: bool,
    lengths: [u8; 2],
    stops: [bool; 2],
}

impl Key {
    fn of(hand: &HandState) -> Self {
        Self {
            balanced: hand.shape() == ShapeClass::Balanced,
            lengths: MAJORS.map(|suit| hand.len(suit)),
            stops: MAJORS.map(|suit| hand.stops(suit)),
        }
    }
}

fn shown_min(set: &StateSet, universe: &Universe) -> [u8; 2] {
    universe.iter(set).fold([13, 13], |min, state| [min[0].min(state.len(MAJORS[0])), min[1].min(state.len(MAJORS[1]))])
}

fn classes<'a>(set: &'a StateSet, universe: &'a Universe) -> HashMap<Key, (u64, &'a HandState)> {
    let mut found: HashMap<Key, (u64, &HandState)> = HashMap::new();
    for state in universe.iter(set) {
        found.entry(Key::of(state)).or_insert((0, state)).0 += 1;
    }
    found
}

/// Whether this pair is unsafe in 3NT, given what each has shown
fn unsafe_pair(mine: Key, theirs: Key, shown_mine: [u8; 2], shown_theirs: [u8; 2]) -> bool {
    if mine.balanced && theirs.balanced {
        return false;
    }
    (0..2).any(|i| {
        let suspect = shown_mine[i] < 4
            && shown_theirs[i] < 4
            && mine.lengths[i] + shown_theirs[i] < 5
            && theirs.lengths[i] + shown_mine[i] < 5;
        suspect && !mine.stops[i] && !theirs.stops[i]
    })
}

/// Whether passing here ends the auction, with silent opponents
fn pass_ends(auction: &[Call]) -> bool {
    let mut replay = Auction::new();
    if replay.try_extend(auction.iter().copied()).is_err() || replay.has_ended() {
        return false;
    }
    for _ in 0..2 {
        if replay.try_push(Call::Pass).is_err() {
            return false;
        }
        if replay.has_ended() {
            return true;
        }
    }
    false
}

/// Every uncontested line ending in a non-book 3NT, with its unsafe pairs
/// (lines with none are left out), most unsafe pairs first
#[must_use]
pub fn suspect_notrump(context: &Context<'_>) -> Vec<SuspectLine> {
    let universe = context.universe;
    let analysis = &context.base;
    let wow = vocabulary::wow().set(universe);
    let mut lines = Vec::new();
    for proof in &analysis.proofs {
        // The final pass: by the 3NT bidder's partner, or (after it) the bidder
        for (auction, hands, partner, known_at) in final_passes(context, proof) {
            let Some(index) = auction.iter().rposition(|call| matches!(call, Call::Bid(_))) else { continue };
            let Call::Bid(bid) = auction[index] else { continue };
            if bid.level.get() != 3 || bid.strain != Strain::Notrump {
                continue;
            }
            // Ours, and uncontested: every opponent's call a pass.
            let side = index % 2;
            // The final pass is ours (not an opponent's pass after it).
            if auction.len() % 2 != side {
                continue;
            }
            if auction.iter().enumerate().any(|(at, call)| at % 2 != side && *call != Call::Pass) {
                continue;
            }
            // The rule's origin: one node, or several merged
            let origin = context
                .position(&auction[..index])
                .and_then(|position| position.rules.iter().find(|rule| rule.call == auction[index]))
                .and_then(|rule| rule.origin.clone())
                .unwrap_or_default();
            let book = context
                .authored
                .nodes
                .iter()
                .any(|node| node.is_book_game() && crate::system::origin_includes(&origin, &node.name));
            if book {
                continue;
            }
            let Some(knowledge) = analysis.knowledge_at(&known_at) else { continue };
            let seat = auction.len() % 4;
            let shown_mine = shown_min(&knowledge[seat], universe);
            let shown_theirs = shown_min(&knowledge[(seat + 2) % 4], universe);
            let (hands, partner) = (hands.minus(&wow), partner.minus(&wow));
            let mine = classes(&hands, universe);
            let theirs = classes(&partner, universe);
            let (mut unsafe_pairs, mut pairs, mut example) = (0, 0, None);
            for (key, (count, hand)) in &mine {
                for (other, (other_count, other_hand)) in &theirs {
                    pairs += count * other_count;
                    if unsafe_pair(*key, *other, shown_mine, shown_theirs) {
                        unsafe_pairs += count * other_count;
                        example.get_or_insert_with(|| format!("{hand} opposite {other_hand}"));
                    }
                }
            }
            if unsafe_pairs > 0 {
                lines.push(SuspectLine {
                    auction,
                    node: origin,
                    unsafe_pairs,
                    pairs,
                    example: example.unwrap_or_default(),
                });
            }
        }
    }
    lines.sort_by(|a, b| b.unsafe_pairs.cmp(&a.unsafe_pairs).then_with(|| node_name(&a.auction).cmp(&node_name(&b.auction))));
    lines
}

/// The passes that end the auction at this proof: its own call, if a pass
/// that ends it, and the implicit pass after its bid where nothing is authored
fn final_passes(context: &Context<'_>, proof: &crate::check::Proof) -> Vec<(Vec<Call>, StateSet, StateSet, Vec<Call>)> {
    let mut found = Vec::new();
    if proof.call == Call::Pass && pass_ends(&proof.auction) {
        found.push((proof.auction.clone(), proof.hands.clone(), proof.partner.clone(), proof.auction.clone()));
    }
    if let Call::Bid(_) = proof.call {
        let mut next = proof.auction.clone();
        next.push(proof.call);
        let mut turn = next.clone();
        turn.push(Call::Pass);
        if context.position(&turn).is_none() && pass_ends(&turn)
            && let Some(knowledge) = context.base.knowledge_at(&next)
        {
            // Partner of the bidder passes; the bidder's hands are the proof's.
            found.push((turn.clone(), knowledge[turn.len() % 4].clone(), proof.hands.clone(), next));
        }
    }
    found
}

impl core::fmt::Display for SuspectLine {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} ({}): {} of {} pairs; e.g. {}", node_name(&self.auction), self.node, self.unsafe_pairs, self.pairs, self.example)
    }
}
