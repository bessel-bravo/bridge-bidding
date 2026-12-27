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
use crate::check::{Analysis, check, node_name};
use crate::constraint::{Pred, all};
use crate::abstractions::knowledge::combined_points;
use crate::system::author::{Authored, Forcing, GenericNode};
use crate::system::goal::Goal;
use crate::system::compile::{UNAUTHORED_PASS, compile};
use crate::system::calls;
use contract_bridge::auction::{Auction, Call};
use contract_bridge::{Bid, Strain, Suit};
use core::fmt;
use std::collections::BTreeMap;

pub mod fits;
pub mod goals;
pub mod suspect;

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
            let Some(proof) = analysis.proof(&assertion.auction, assertion.call) else {
                return Outcome::Unreachable;
            };

            let universe = universe.layer(proof.layer);
            let satisfying = assertion.proves.resolve(&proof.partner, universe).within(universe, &proof.hands);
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
/// A system compiled and checked once, for running several checks over it
pub struct Context<'a> {
    /// The authored system
    pub authored: &'a Authored,
    /// The universe it was compiled in
    pub universe: &'a Universe,
    /// The compiled system: the literal tree, findings and passes
    pub compiled: crate::system::compile::Compiled,
    /// The checker's analysis, every layer
    pub analysis: Analysis,
    /// The same, projected to the base layer
    pub base: Analysis,
    /// Each position of the tree by its auction
    positions: std::collections::HashMap<Vec<Call>, usize>,
}

impl<'a> Context<'a> {
    /// Compile and check
    #[must_use]
    pub fn new(authored: &'a Authored, universe: &'a Universe) -> Self {
        let compiled = compile(authored, universe);
        let analysis = check(&compiled.system, &vocabulary::all(), universe);
        Self::of(authored, universe, compiled, analysis)
    }

    /// Compile and check a named system (see [`crate::systems::by_name`]),
    /// or read it from the disk cache ([`crate::cache`])
    #[must_use]
    pub fn cached(name: &str, authored: &'a Authored, universe: &'a Universe) -> Self {
        let (compiled, analysis) = crate::cache::compiled_and_checked(name, authored, universe, false);
        Self::of(authored, universe, compiled, analysis)
    }

    fn of(authored: &'a Authored, universe: &'a Universe, compiled: crate::system::compile::Compiled, analysis: Analysis) -> Self {
        let base = analysis.in_base(universe);
        let positions = compiled.system.positions.iter().enumerate().map(|(at, position)| (position.auction.clone(), at)).collect();
        Self { authored, universe, compiled, analysis, base, positions }
    }

    /// The tree's position after these calls, if it has rules
    #[must_use]
    pub fn position(&self, auction: &[Call]) -> Option<&crate::system::Position> {
        self.positions.get(auction).map(|&at| &self.compiled.system.positions[at])
    }

    /// The generic node that made each call of an auction, where known:
    /// [`System::history`], by the index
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

    /// The generic node that made this call here, if any
    #[must_use]
    pub fn node_of(&self, auction: &[Call], call: Call) -> Option<&'a GenericNode> {
        let origin = self.position(auction)?.rules.iter().find(|rule| rule.call == call)?.origin.clone()?;
        self.authored.nodes.iter().find(|node| node.name == origin)
    }
}

/// For use in tests: an assertion about a system is a test case.
///
/// # Panics
///
/// When the assertion is disproved or its call is unreachable.
pub fn assert_proves(authored: &Authored, assertion: &Assertion) {
    let universe = Universe::new();
    assert_proves_in(&Context::new(authored, &universe), assertion);
}

/// [`assert_proves`] over a system already compiled
///
/// # Panics
///
/// When the assertion is disproved or its call is unreachable.
pub fn assert_proves_in(context: &Context<'_>, assertion: &Assertion) {
    let universe = context.universe;
    match &prove(core::slice::from_ref(assertion), &context.analysis, universe)[0] {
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
    /// States whose call would change if it were dropped, summed over positions:
    /// a state left tied counts, as it would have two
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

    /// Whether dropping it changes nothing at all: no ties, no call
    #[must_use]
    pub const fn is_redundant(&self) -> bool {
        self.ties == 0 && self.changes == 0
    }
}

/// Test each discriminator by dropping it, one position at a time
#[must_use]
pub fn necessity(authored: &Authored, universe: &Universe) -> Vec<Necessity> {
    necessity_in(&Context::new(authored, universe))
}

/// [`necessity`] over a system already compiled
///
/// Nothing is compiled again.  Each rule keeps how it was decided against
/// every rival, so at each position the hands a discriminator decided are
/// known, and so is what the steps after it say about them.  With those
/// answers in its place, the hands making each call are worked out again and
/// compared, as sets, with the hands making it now.
///
/// Each position is judged with the calls before it as they are: what a
/// dropped discriminator would change further down isn't followed.
#[must_use]
pub fn necessity_in(context: &Context<'_>) -> Vec<Necessity> {
    use rayon::prelude::*;
    let positions = &context.compiled.system.positions;
    let totals = positions
        .par_iter()
        .map(|position| dropped_at(context, position))
        .reduce(BTreeMap::new, |mut totals, later| {
            for (name, (ties, changes)) in later {
                let total = totals.entry(name).or_default();
                total.0 += ties;
                total.1 += changes;
            }
            totals
        });
    context
        .authored
        .discriminator_names()
        .into_iter()
        .map(|name| {
            let (ties, changes) = totals.get(name.as_str()).copied().unwrap_or_default();
            Necessity { name, ties, changes, positions: positions.len() }
        })
        .collect()
}

/// For each discriminator deciding anything at a position: the states left
/// tied without it, and the states whose call would change
fn dropped_at<'c>(context: &'c Context<'_>, position: &'c crate::system::Position) -> BTreeMap<&'c str, (usize, usize)> {
    /// How one node fares against one rival
    struct Contest<'c> {
        /// The hands it loses to the rival
        lost: StateSet,
        /// By discriminator: the hands it would lose without it
        without: Vec<(&'c str, StateSet)>,
    }

    let mut found: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let Some(knowledge) = context.analysis.knowledge_at(&position.auction) else { return found };
    let universe = context.universe.layer(position.layer);
    // From a copy, so the analysis's own set stays packed.
    let reach = knowledge[position.auction.len() % 4].packed();

    // The pass takes what no bid takes, so it changes only as they do.
    let mut calls: Vec<Vec<(StateSet, Vec<Contest<'_>>)>> = Vec::new();
    for rule in position.rules.iter().filter(|rule| rule.call != Call::Pass) {
        let mut nodes = Vec::new();
        for why in &rule.why {
            let eligible = why.eligible.within(universe, &reach);
            let mut contests = Vec::new();
            for rival in why.rivals.iter().filter(|rival| !rival.steps.is_empty()) {
                let shared = rival.eligible.within(universe, &eligible);
                if shared.is_empty() {
                    continue;
                }
                // The hands lost from a step on, and those no step decides.
                let decide = |from: usize, hands: &StateSet| {
                    let (mut left, mut lost) = (hands.clone(), universe.none());
                    for (_, ours, theirs) in &rival.steps[from..] {
                        let beaten = theirs.within(universe, &left);
                        left = left.minus(&beaten);
                        left = left.minus(&ours.within(universe, &left));
                        lost = lost.or(&beaten);
                    }
                    (lost, left)
                };
                // Each pair of bids is met from both sides, but a pass's from one.
                let counted = rival.call == Call::Pass || (&why.node, rule.call.to_string()) < (&rival.node, rival.call.to_string());
                let (lost, _) = decide(0, &shared);
                let mut without = Vec::new();
                let mut left = shared;
                for (at, (name, ours, theirs)) in rival.steps.iter().enumerate() {
                    let beaten = theirs.within(universe, &left);
                    let decided = beaten.or(&ours.within(universe, &left));
                    if decided.is_empty() {
                        continue;
                    }
                    let (later, tied) = decide(at + 1, &decided);
                    if counted {
                        found.entry(name).or_default().0 += tied.count();
                    }
                    without.push((name.as_str(), lost.minus(&decided).or(&later)));
                    left = left.minus(&decided);
                }
                contests.push(Contest { lost, without });
            }
            nodes.push((eligible, contests));
        }
        calls.push(nodes);
    }

    let names: std::collections::BTreeSet<&str> =
        calls.iter().flatten().flat_map(|(_, contests)| contests).flat_map(|contest| &contest.without).map(|(name, _)| *name).collect();
    // The hands making a call: some node's, less those it loses to a rival.
    let making = |nodes: &[(StateSet, Vec<Contest<'_>>)], dropped: Option<&str>| {
        nodes.iter().fold(universe.none(), |making, (eligible, contests)| {
            let won = contests.iter().fold(eligible.clone(), |won, contest| {
                let other = contest.without.iter().find(|(name, _)| Some(*name) == dropped);
                won.minus(other.map_or(&contest.lost, |(_, lost)| lost))
            });
            making.or(&won)
        })
    };
    let now: Vec<StateSet> = calls.iter().map(|nodes| making(nodes, None)).collect();
    for name in names {
        let changed = calls.iter().zip(&now).fold(universe.none(), |changed, (nodes, now)| {
            if !nodes.iter().flat_map(|(_, contests)| contests).any(|contest| contest.without.iter().any(|(other, _)| *other == name)) {
                return changed;
            }
            let then = making(nodes, Some(name));
            changed.or(&now.minus(&then)).or(&then.minus(now))
        });
        found.entry(name).or_default().1 += changed.count();
    }
    found
}

/// One forcing bid, at one position, checked both ways
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForcingCheck {
    /// The generic node making the bid
    pub node: String,
    /// The calls before it
    pub auction: Vec<Call>,
    /// The bid
    pub call: Call,
    /// What it claims to force
    pub forcing: Forcing,
    /// Whether the combined total points the bids have shown bears it out
    pub points: Result<(), String>,
    /// Whether the compiled bidding bears it out, with silent opponents
    pub outcome: Result<(), String>,
}

/// Whether a final bid is game
#[must_use]
pub fn is_game(bid: Bid) -> bool {
    match bid.strain {
        Strain::Notrump => bid.level.get() >= 3,
        Strain::Spades | Strain::Hearts => bid.level.get() >= 4,
        Strain::Diamonds | Strain::Clubs => bid.level.get() >= 5,
    }
}

/// Every way the bidding can go from here, with silent opponents, reaches game
fn reaches_game(context: &Context<'_>, auction: &[Call]) -> Result<(), String> {
    let mut replay = Auction::new();
    if replay.try_extend(auction.iter().copied()).is_err() {
        return Ok(());
    }

    if replay.has_ended() {
        let last = auction.iter().rev().find_map(|call| match call {
            Call::Bid(bid) => Some(*bid),
            _ => None,
        });
        return match last {
            // A game force may end in 4m (agreed 2026-12-22): 3NT or higher.
            Some(bid) if bid.level.get() >= 4 || is_game(bid) => Ok(()),
            Some(bid) => Err(format!("can stop in {bid}: {}", node_name(auction))),
            None => Err(format!("can be passed out: {}", node_name(auction))),
        };
    }

    let Some(position) = context.position(auction) else {
        // Nothing is authored for whoever is to call, so they pass.
        let mut next = auction.to_vec();
        next.push(Call::Pass);
        return reaches_game(context, &next);
    };

    for rule in &position.rules {
        let made = context.base.proof(auction, rule.call).is_some();
        if made {
            let mut next = auction.to_vec();
            next.push(rule.call);
            reaches_game(context, &next)?;
        }
    }
    Ok(())
}

/// Partner, at their next turn with silent opponents, never passes
fn partner_bids(context: &Context<'_>, after: &[Call]) -> Result<(), String> {
    let mut turn = after.to_vec();
    turn.push(Call::Pass);

    if context.position(&turn).is_some() {
        let passes = context.base.proof(&turn, Call::Pass);
        return match passes.and_then(|proof| context.universe.example(&proof.hands)) {
            Some(example) => Err(format!("partner can pass with {example}")),
            None => Ok(()),
        };
    }
    Err(format!("nothing is authored for partner after {}, so partner passes", node_name(after)))
}

/// Check every forcing bid the system can make, both by points and by outcome
#[must_use]
pub fn check_forcing(authored: &Authored, universe: &Universe) -> Vec<ForcingCheck> {
    check_forcing_in(&Context::new(authored, universe))
}

/// [`check_forcing`] over a system already compiled
#[must_use]
pub fn check_forcing_in(context: &Context<'_>) -> Vec<ForcingCheck> {
    let (authored, universe, analysis) = (context.authored, context.universe, &context.base);
    let mut checks = Vec::new();

    for proof in &analysis.proofs {
        let Some(node) = context.node_of(&proof.auction, proof.call) else { continue };
        let Some(forcing) = node.forcing() else { continue };

        let (low, high) = combined_points(&proof.hands, &proof.partner, universe).unwrap_or((0, 0));
        // Game needs 25, less the system's margin, as when bidding a goal,
        // or the lower bar the system sets here (22 after a strong 2♣).
        let anything = core::array::from_fn(|_| universe.all());
        let history = context.history(&proof.auction);
        let view = crate::system::view::AuctionView::new(&proof.auction, universe, &anything).with_history(history);
        let game = authored.margin.to_bid(Goal::MajorGame).min(authored.margin.game_bar(&view, false).lowest());
        let points = match forcing {
            Forcing::Game if low < game => {
                Err(format!("combined total points can be as low as {low}"))
            }
            Forcing::OneRound if high < 25 => Err(format!("combined total points is at most {high}, so game is ruled out")),
            _ => Ok(()),
        };

        let mut after = proof.auction.clone();
        after.push(proof.call);
        let outcome = match forcing {
            Forcing::Game => reaches_game(context, &after),
            Forcing::OneRound => partner_bids(context, &after),
        };

        checks.push(ForcingCheck {
            node: node.name.clone(),
            auction: proof.auction.clone(),
            call: proof.call,
            forcing,
            points,
            outcome,
        });
    }
    checks
}

/// One pass-or-correct bid, at one position, checked
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassOrCorrectCheck {
    /// The generic node making the bid
    pub node: String,
    /// The calls before it
    pub auction: Vec<Call>,
    /// The bid
    pub call: Call,
    /// Whether partner, at their next turn with silent opponents, passes only
    /// with the bid's suit as one of their longest
    pub outcome: Result<(), String>,
}

/// Partner passes only holding this suit as one of their longest
fn passes_only_in_their_suit(context: &Context<'_>, after: &[Call], suit: Suit) -> Result<(), String> {
    let universe = context.universe;
    let mut turn = after.to_vec();
    turn.push(Call::Pass);
    if context.position(&turn).is_none() {
        return Err(format!("nothing is authored for partner after {}, so partner always passes", node_name(after)));
    }

    let longest = all(
        Suit::ASC
            .into_iter()
            .filter(|other| *other != suit)
            .map(|other| vocabulary::at_least_as_long(suit, other))
            .collect(),
    )
    .set(universe);
    let Some(passes) = context.base.proof(&turn, Call::Pass).map(|proof| proof.hands.minus(&longest))
    else {
        return Ok(());
    };
    match universe.example(&passes) {
        Some(example) => Err(format!(
            "partner can pass without {suit} as a longest suit, in {} states, e.g. {example}",
            passes.count()
        )),
        None => Ok(()),
    }
}

/// Check every pass-or-correct bid the system can make
#[must_use]
pub fn check_pass_or_correct(authored: &Authored, universe: &Universe) -> Vec<PassOrCorrectCheck> {
    check_pass_or_correct_in(&Context::new(authored, universe))
}

/// [`check_pass_or_correct`] over a system already compiled
#[must_use]
pub fn check_pass_or_correct_in(context: &Context<'_>) -> Vec<PassOrCorrectCheck> {
    let analysis = &context.base;
    let mut checks = Vec::new();

    for proof in &analysis.proofs {
        let Some(node) = context.node_of(&proof.auction, proof.call) else { continue };
        if !node.is_pass_or_correct() {
            continue;
        }

        let mut after = proof.auction.clone();
        after.push(proof.call);
        let outcome = match proof.call {
            Call::Bid(bid) => match bid.strain.suit() {
                Some(suit) => passes_only_in_their_suit(context, &after, suit),
                None => Err("pass or correct needs a suit bid".to_owned()),
            },
            _ => Err("pass or correct needs a bid".to_owned()),
        };
        checks.push(PassOrCorrectCheck {
            node: node.name.clone(),
            auction: proof.auction.clone(),
            call: proof.call,
            outcome,
        });
    }
    checks
}

/// Fewest cards a natural suit bid promises in its suit
pub const NATURAL_LENGTH: u8 = 3;

/// Whether a bid, made by exactly these hands, is natural: a suit bid
/// promising [`NATURAL_LENGTH`]+ cards, or a notrump bid promising balanced
#[must_use]
pub fn is_natural(bid: Bid, hands: &StateSet, universe: &Universe) -> bool {
    let promise = match bid.strain.suit() {
        Some(suit) => vocabulary::at_least(suit, NATURAL_LENGTH),
        None => vocabulary::shape(crate::abstractions::private::ShapeClass::Balanced),
    };
    hands.is_subset(&promise.set(universe))
}

/// One bid, at one position, natural or artificial
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtificialCheck {
    /// The generic node making the bid
    pub node: String,
    /// The calls before it
    pub auction: Vec<Call>,
    /// The bid
    pub call: Call,
    /// Whether the node declares it artificial
    pub declared: bool,
    /// Whether what it proves makes it natural
    pub natural: bool,
}

impl ArtificialCheck {
    /// Declared artificial, but natural after all
    #[must_use]
    pub const fn is_wrong(&self) -> bool {
        self.declared && self.natural
    }

    /// Artificial without declaring it
    #[must_use]
    pub const fn is_undeclared(&self) -> bool {
        !self.declared && !self.natural
    }
}

/// Every bid the system can make, natural or artificial, against what its node declares
#[must_use]
pub fn check_artificial(authored: &Authored, universe: &Universe) -> Vec<ArtificialCheck> {
    check_artificial_in(&Context::new(authored, universe))
}

/// [`check_artificial`] over a system already compiled
#[must_use]
pub fn check_artificial_in(context: &Context<'_>) -> Vec<ArtificialCheck> {
    let (universe, analysis) = (context.universe, &context.base);
    analysis
        .proofs
        .iter()
        .filter_map(|proof| {
            let Call::Bid(bid) = proof.call else { return None };
            let node = context.node_of(&proof.auction, proof.call)?;
            Some(ArtificialCheck {
                node: node.name.clone(),
                auction: proof.auction.clone(),
                call: proof.call,
                declared: node.is_artificial(),
                natural: is_natural(bid, &proof.hands, universe),
            })
        })
        .collect()
}

/// Where these nodes are available, the hands left to an unauthored pass
///
/// Wherever a named node has a rule, every hand should have a call authored
/// for it; any left to a pass no node names are returned, by position.
/// Empty means the nodes answer every hand that reaches them.
#[must_use]
pub fn falls_back_to_pass(authored: &Authored, universe: &Universe, nodes: &[&str]) -> Vec<(Vec<Call>, StateSet)> {
    falls_back_to_pass_in(&Context::new(authored, universe), nodes)
}

/// [`falls_back_to_pass`] over a system already compiled
#[must_use]
pub fn falls_back_to_pass_in(context: &Context<'_>, nodes: &[&str]) -> Vec<(Vec<Call>, StateSet)> {
    let (system, analysis) = (&context.compiled.system, &context.base);
    let origin = |rule: &crate::system::Rule| rule.origin.clone().unwrap_or_default();

    system
        .positions
        .iter()
        .filter(|position| position.rules.iter().any(|rule| nodes.contains(&origin(rule).as_str())))
        .filter(|position| position.rules.iter().any(|rule| rule.call == Call::Pass && crate::system::origin_includes(&origin(rule), UNAUTHORED_PASS)))
        .filter_map(|position| {
            let passes = analysis.proof(&position.auction, Call::Pass)?;
            (!passes.hands.is_empty()).then(|| (position.auction.clone(), passes.hands.clone()))
        })
        .collect()
}
