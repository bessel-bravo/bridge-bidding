//! Turn an authored system into the literal tree that `check` proves.
//!
//! At each point in the auction, every available generic node binds to its
//! bids.  A bid's rule is: eligible, and not beaten by any other eligible bid.
//! That's an ordinary predicate, so the proofs apply to discriminators
//! unchanged.  A hand no discriminator decides makes every bid it's eligible
//! for, so `check` reports it as an overlap.  Hands no bid takes pass.
//!
//! This pass adds what only the authoring layer can see: which bids still need
//! a discriminator, which discriminators do nothing or conflict, and which
//! generic nodes are never available or can never fire.

use super::author::{Authored, Bound, FitAction, FitEffect, GenericNode};
use crate::abstractions::fit::SIDED_FITS;
use crate::abstractions::knowledge::Status;
use contract_bridge::Suit;
use super::view::AuctionView;
use super::{Position, Rule, System};
use crate::abstractions::state::{Layer, StateSet, Universe};
use crate::check::{Finding, node_name};
use crate::constraint::{Pred, all, any, never, not};
use contract_bridge::auction::{Auction, Call};
use std::collections::{BTreeMap, BTreeSet};

/// The origin of the pass compiled wherever no generic node's bid is chosen
pub const DEFAULT_PASS: &str = "default pass";

/// The output of compiling
#[derive(Debug, Clone, Default)]
pub struct Compiled {
    /// The literal tree
    pub system: System,
    /// Problems only visible before compiling
    pub findings: Vec<Finding>,
}

/// Compile an authored system
#[must_use]
pub fn compile(authored: &Authored, universe: &Universe) -> Compiled {
    let mut compiler = Compiler {
        authored,
        universe,
        compiled: Compiled::default(),
        used: BTreeSet::new(),
        lengths: length_sets(universe),
        live: BTreeMap::new(),
        index: std::collections::HashMap::new(),
        key_card_lengths: std::collections::HashMap::new(),
    };

    compiler.descend(&[], core::array::from_fn(|_| universe.all()), Layer::Base, false);

    let mut findings = core::mem::take(&mut compiler.compiled.findings);
    for name in authored.discriminator_names() {
        if !compiler.used.contains(&name) {
            findings.push(Finding::UnusedDiscriminator { discriminator: name });
        }
    }
    for node in &authored.nodes {
        let calls: Vec<_> = compiler.live.iter().filter(|((name, _), _)| *name == node.name).collect();
        if calls.is_empty() {
            findings.push(Finding::NeverAvailable { node: node.name.clone() });
        }
        for (_, (call, live)) in calls {
            if !live {
                findings.push(Finding::DeadRule {
                    node: node.name.clone(),
                    call: *call,
                });
            }
        }
    }
    compiler.compiled.findings = findings;
    compiler.compiled
}

/// One bid on offer, and the hands eligible for it
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The generic node offering it
    pub node: String,
    /// The call
    pub call: Call,
    /// The hands eligible to make it
    pub hands: StateSet,
}

/// How far eligibility alone is from choosing a bid
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ambiguity {
    /// Every bid on offer
    pub offers: Vec<Offer>,
    /// The hands with exactly this many eligible bids, by index
    pub by_count: Vec<StateSet>,
    /// Every pair of offers sharing hands, by index, and the hands they share
    pub contests: Vec<(usize, usize, StateSet)>,
}

/// Measure the available nodes at one point in the auction, ignoring discriminators
#[must_use]
pub fn ambiguity(authored: &Authored, calls: &[Call], universe: &Universe) -> Ambiguity {
    let partner = universe.all();
    let nothing_shown = core::array::from_fn(|_| universe.all());
    let offers: Vec<Offer> = bids(authored, calls, universe, &nothing_shown, Vec::new())
        .into_iter()
        .map(|bound| Offer {
            node: bound.node,
            call: bound.call,
            hands: bound.eligible.resolve(&partner, universe).set(universe),
        })
        .collect();

    let counts: Vec<usize> = (0..universe.len())
        .map(|index| offers.iter().filter(|offer| offer.hands.contains(index)).count())
        .collect();
    let by_count = (0..=offers.len())
        .map(|count| {
            let mut hands = universe.all();
            for (index, _) in counts.iter().enumerate().filter(|(_, found)| **found != count) {
                hands.remove(index);
            }
            hands
        })
        .collect();

    let mut contests = Vec::new();
    for (first, a) in offers.iter().enumerate() {
        for (second, b) in offers.iter().enumerate().skip(first + 1) {
            let shared = a.hands.and(&b.hands);
            if !shared.is_empty() {
                contests.push((first, second, shared));
            }
        }
    }

    Ambiguity {
        offers,
        by_count,
        contests,
    }
}

/// Every bid the generic nodes available here stand for, given what each seat
/// has shown and which node made each call, or none if the auction is over
fn bids(
    authored: &Authored,
    calls: &[Call],
    universe: &Universe,
    shown: &[StateSet; 4],
    history: Vec<Option<String>>,
) -> Vec<Bound> {
    let mut auction = Auction::new();

    if auction.try_extend(calls.iter().copied()).is_err() || auction.has_ended() {
        return Vec::new();
    }
    let view = view_of(authored, calls, universe, shown, history);
    let bar = authored.game_bar(&view);
    // Nodes reading key cards bind only in the key-card layer.
    let base = universe.layer_of() == Layer::Base;
    authored
        .nodes
        .iter()
        .filter(|node| !(base && node.reads_key_cards()))
        .filter(|node| node.is_available(&view))
        .filter(|node| !node.is_preemptive() || authored.adjustments.preempt_allowed(&view))
        .flat_map(|node| node.bind(&view, &auction, &authored.adjustments))
        .map(|mut bound| {
            bound.eligible = bound.eligible.with_game_bar(bar);
            bound
        })
        .collect()
}

/// The auction as the player to call sees it, with what only the compiler knows
fn view_of<'u>(
    authored: &Authored,
    calls: &[Call],
    universe: &'u Universe,
    shown: &'u [StateSet; 4],
    history: Vec<Option<String>>,
) -> AuctionView<'u> {
    let forced = game_forced(authored, calls, &history);
    let artificial = last_bid_artificial(authored, calls, &history);
    AuctionView::new(calls, universe, shown)
        .with_history(history)
        .with_game_forced(forced)
        .with_last_bid_artificial(artificial)
}

/// Whether the latest bid came from a node declared artificial
fn last_bid_artificial(authored: &Authored, calls: &[Call], history: &[Option<String>]) -> bool {
    let Some(index) = calls.iter().rposition(|call| matches!(call, Call::Bid(_))) else { return false };
    history.get(index).and_then(Option::as_deref).is_some_and(|origin| {
        authored.nodes.iter().any(|node| node.is_artificial() && super::origin_includes(origin, &node.name))
    })
}

/// Whether the side to call has made a game-forcing bid, and nobody has bid
/// game (3NT, 4M, 5m or higher) since
fn game_forced(authored: &Authored, calls: &[Call], history: &[Option<String>]) -> bool {
    let side = calls.len() % 2;
    let forces_game = |origin: &str| {
        authored.nodes.iter().any(|node| {
            node.forcing() == Some(super::author::Forcing::Game) && super::origin_includes(origin, &node.name)
        })
    };
    let start = history
        .iter()
        .enumerate()
        .position(|(index, origin)| index % 2 == side && origin.as_deref().is_some_and(forces_game));
    start.is_some_and(|start| {
        !calls[start..].iter().any(|call| {
            matches!(call, Call::Bid(bid) if bid.level.get() >= 5
                || (bid.level.get() == 4 && matches!(bid.strain, contract_bridge::Strain::Hearts | contract_bridge::Strain::Spades))
                || (bid.level.get() == 3 && bid.strain == contract_bridge::Strain::Notrump))
        })
    })
}

/// The hands holding at least each length that decides a sided fit, per suit
fn length_sets(universe: &Universe) -> Vec<(Suit, u8, StateSet)> {
    let mut lengths: Vec<u8> = SIDED_FITS.iter().flat_map(|kind| [kind.me, kind.partner]).collect();
    lengths.sort_unstable();
    lengths.dedup();

    Suit::DESC
        .into_iter()
        .flat_map(|suit| lengths.iter().map(move |&length| (suit, length)))
        .map(|(suit, length)| (suit, length, universe.set_where(|state| state.len(suit) >= length)))
        .collect()
}

/// What a bid made by these hands does to each sided fit, given partner's proofs
#[must_use]
pub fn fit_actions(hands: &StateSet, partner: &StateSet, lengths: &[(Suit, u8, StateSet)]) -> Vec<FitAction> {
    let holding = |suit: Suit, length: u8| {
        lengths
            .iter()
            .find(|(s, l, _)| *s == suit && *l == length)
            .map(|(_, _, set)| set)
            .expect("every sided-fit length is precomputed")
    };
    let mut actions = Vec::new();

    if hands.is_empty() {
        return actions;
    }
    for suit in Suit::DESC {
        for kind in SIDED_FITS {
            let mine = Status::of(hands, holding(suit, kind.me));
            let theirs = Status::of(partner, holding(suit, kind.partner));
            let effect = match (mine, theirs) {
                (Status::Proven, Status::Proven) => Some(FitEffect::Confirms),
                (Status::Proven, Status::Open) => Some(FitEffect::Proposes),
                (Status::Denied, _) => Some(FitEffect::Denies),
                _ => None,
            };
            actions.extend(effect.map(|effect| FitAction { suit, kind, effect }));
        }
    }
    actions
}

/// One discriminator's opinion on a pair of bids
struct Step {
    name: String,
    x_wins: Pred,
    y_wins: Pred,
}

/// The hands where X beats Y: the first step with an opinion decides
fn beats(steps: &[Step]) -> Pred {
    steps.iter().rev().fold(never(), |later, step| {
        any(vec![step.x_wins.clone(), all(vec![not(step.y_wins.clone()), later])])
    })
}

/// The same steps from Y's side
fn swapped(steps: &[Step]) -> Vec<Step> {
    steps
        .iter()
        .map(|step| Step {
            name: step.name.clone(),
            x_wins: step.y_wins.clone(),
            y_wins: step.x_wins.clone(),
        })
        .collect()
}

struct Compiler<'a> {
    authored: &'a Authored,
    universe: &'a Universe,
    compiled: Compiled,
    used: BTreeSet<String>,
    /// The hands holding at least each length in each suit, for fit effects
    lengths: Vec<(Suit, u8, StateSet)>,
    /// Whether each bid of each generic node fired anywhere
    live: BTreeMap<(String, String), (Call, bool)>,
    /// Where each compiled position is, by its auction
    index: std::collections::HashMap<Vec<Call>, usize>,
    /// `lengths` in each key-card layer, worked out when first needed
    key_card_lengths: std::collections::HashMap<Layer, Vec<(Suit, u8, StateSet)>>,
}

impl Compiler<'_> {
    /// The generic node that made each call so far, where known
    fn history(&self, calls: &[Call]) -> Vec<Option<String>> {
        let positions = &self.compiled.system.positions;
        (0..calls.len())
            .map(|at| {
                let position = &positions[*self.index.get(&calls[..at])?];
                position.rules.iter().find(|rule| rule.call == calls[at])?.origin.clone()
            })
            .collect()
    }

    /// The bids some hand reaching here can make, partnership facts resolved
    ///
    /// A bid no hand can make here is dropped, so a point where every bid is
    /// like that (generic games are available almost everywhere) isn't
    /// compiled at all: it's an implicit pass.  Dropped bids are still
    /// recorded, so a node that can never be made anywhere is still found.
    fn live_bids(&mut self, calls: &[Call], knowledge: &[StateSet; 4], layer: Layer) -> Vec<Bound> {
        let universe = self.universe.layer(layer);
        let position = calls.len() % 4;
        let reach = &knowledge[position];
        let partner = &knowledge[(position + 2) % 4];
        let history = self.history(calls);
        let mut live = Vec::new();
        for mut bid in bids(self.authored, calls, universe, knowledge, history) {
            bid.eligible = bid.eligible.resolve(partner, universe);
            if bid.eligible.set(universe).and(reach).is_empty() {
                self.live.entry((bid.node.clone(), bid.call.to_string())).or_insert((bid.call, false));
            } else {
                live.push(bid);
            }
        }
        // Labels never make a position on their own.
        if live.iter().all(|bid| bid.label) {
            for bid in &live {
                self.live.entry((bid.node.clone(), bid.call.to_string())).or_insert((bid.call, false)).1 = true;
            }
            live.clear();
        }
        live
    }

    /// Compile the next point with bids on offer: here, or after a silent opponent
    ///
    /// A point where the only bids are deliberate passes (no defence yet,
    /// say) is quiet, like one with no bids at all: it's recorded, so the
    /// pass says why, but two quiet points in a row end the line, as two
    /// silent seats always have.  `quiet` says the point before was quiet.
    ///
    /// `layer` is the universe layer `knowledge` is in.  A point where a node
    /// reading key cards is on offer is compiled in the key-card layer.
    fn descend(&mut self, calls: &[Call], knowledge: [StateSet; 4], layer: Layer, quiet: bool) {
        let (knowledge, layer) = self.enter(calls, knowledge, layer);
        let bids = self.live_bids(calls, &knowledge, layer);
        if !bids.is_empty() {
            self.compile_position(calls, knowledge, bids, quiet, layer);
            return;
        }
        if quiet {
            return;
        }

        let mut next = calls.to_vec();
        next.push(Call::Pass);
        let (knowledge, layer) = self.enter(&next, knowledge, layer);
        let bids = self.live_bids(&next, &knowledge, layer);
        if !bids.is_empty() {
            self.compile_position(&next, knowledge, bids, true, layer);
        }
    }

    /// The knowledge and layer to compile this point in: lifted to the
    /// key-card layer if a node reading key cards is on offer here
    fn enter(&self, calls: &[Call], knowledge: [StateSet; 4], layer: Layer) -> ([StateSet; 4], Layer) {
        if layer != Layer::Base || !self.authored.nodes.iter().any(GenericNode::reads_key_cards) {
            return (knowledge, layer);
        }
        let mut auction = Auction::new();
        if auction.try_extend(calls.iter().copied()).is_err() || auction.has_ended() {
            return (knowledge, layer);
        }
        let view = view_of(self.authored, calls, self.universe, &knowledge, self.history(calls));
        let needed = self.authored.nodes.iter().any(|node| node.reads_key_cards() && node.is_available(&view));
        // The layer of the major agreed: key cards are for trumps.
        let Some(trumps) = view.agreed_major().filter(|_| needed) else {
            return (knowledge, layer);
        };
        let to = Layer::KeyCards(trumps);
        let mut lifted = knowledge.map(|set| self.universe.convert(&set, Layer::Base, to));
        self.universe.layer(to).within_deal(&mut lifted);
        (lifted, to)
    }

    /// The hands holding each sided-fit length, in a layer
    fn lengths(&mut self, layer: Layer) -> Vec<(Suit, u8, StateSet)> {
        match layer {
            Layer::Base => self.lengths.clone(),
            Layer::KeyCards(_) => {
                let universe = self.universe;
                self.key_card_lengths.entry(layer).or_insert_with(|| length_sets(universe.layer(layer))).clone()
            }
        }
    }

    /// The discriminator steps deciding between two bids, X's side first
    fn steps(&self, x: &Bound, y: &Bound) -> Vec<Step> {
        let authored = self.authored;

        if x.node == y.node {
            if x.suits.is_empty() || y.suits.is_empty() {
                return Vec::new();
            }
            let node = authored.nodes.iter().find(|node| node.name == x.node);
            return node
                .map(GenericNode::suit_discriminators)
                .unwrap_or_default()
                .iter()
                .map(|discriminator| Step {
                    name: format!("{}: {}", x.node, discriminator.name),
                    x_wins: discriminator.prefers(x, y),
                    y_wins: discriminator.prefers(y, x),
                })
                .collect();
        }

        // Every discriminator naming both nodes, in the order listed.
        authored
            .discriminators
            .iter()
            .filter(|discriminator| discriminator.covers(&x.node, &y.node))
            .map(|discriminator| Step {
                name: discriminator.name.clone(),
                x_wins: discriminator.beats(x, y),
                y_wins: discriminator.beats(y, x),
            })
            .collect()
    }

    fn compile_position(&mut self, calls: &[Call], knowledge: [StateSet; 4], mut bids: Vec<Bound>, quiet_before: bool, layer: Layer) {
        let quiet = bids.iter().all(|bid| bid.call == Call::Pass);
        let universe = self.universe.layer(layer);
        let name = node_name(calls);
        let position = calls.len() % 4;
        let reach = knowledge[position].clone();
        let partner = &knowledge[(position + 2) % 4];

        let lengths = self.lengths(layer);
        for bid in &mut bids {
            let hands = bid.eligible.set(universe).and(&reach);
            bid.fits = fit_actions(&hands, partner, &lengths);
        }

        let eligible: Vec<StateSet> = bids
            .iter()
            .map(|bid| bid.eligible.set(universe).and(&reach))
            .collect();

        // Bids of the same call (a strong and a takeout double, say) never
        // need deciding between: either way, the call is made.
        let mut steps = BTreeMap::new();
        for (index, x) in bids.iter().enumerate() {
            for (offset, y) in bids.iter().enumerate().skip(index + 1) {
                if x.call == y.call {
                    continue;
                }
                let pair = self.steps(x, y);
                self.decide(&name, &pair, x, y, eligible[index].and(&eligible[offset]), universe);
                steps.insert((index, offset), pair);
            }
        }

        let mut rules = Vec::new();
        let mut sets: Vec<StateSet> = Vec::new();
        for (index, x) in bids.iter().enumerate() {
            let mut parts = vec![x.eligible.clone()];

            for (offset, y) in bids.iter().enumerate().filter(|(_, y)| y.call != x.call) {
                let beaten = if index < offset {
                    beats(&swapped(&steps[&(index, offset)]))
                } else {
                    beats(&steps[&(offset, index)])
                };
                parts.push(any(vec![not(y.eligible.clone()), not(beaten)]));
            }

            let pred = all(parts).resolve(partner, universe);
            let hands = pred.set(universe).and(&reach);

            let key = (x.node.clone(), x.call.to_string());
            self.live.entry(key).or_insert((x.call, false)).1 |= !hands.is_empty();

            // One rule per call: a call several nodes make shows any of them.
            if let Some(same) = rules.iter().position(|rule: &Rule| rule.call == x.call) {
                let rule: &mut Rule = &mut rules[same];
                if let super::When::Pred(earlier) = &rule.when {
                    rule.when = super::When::Pred(any(vec![earlier.clone(), pred]));
                }
                let origin = rule.origin.take().unwrap_or_default();
                rule.origin = Some(format!("{origin}{}{}", super::ORIGIN_SEPARATOR, x.node));
                sets[same] = sets[same].or(&hands);
                continue;
            }
            sets.push(hands);
            rules.push(Rule::new(x.call, pred).from_generic(x.node.clone()));
        }

        let won = sets.iter().fold(universe.none(), |so_far, set| so_far.or(set));
        let contested = eligible.iter().fold(universe.none(), |so_far, set| so_far.or(set));
        let lost = contested.minus(&won);

        if let Some(example) = universe.example(&lost) {
            self.compiled.findings.push(Finding::DiscriminatorCycle {
                node: name,
                count: lost.count(),
                example,
            });
        }

        // The default: never authored, so never a mistake if nothing reaches
        // it.  A pass made on purpose (a penalty pass) joins it: its hands
        // are already beaten nowhere else, so the default takes them too.
        let mut origin = DEFAULT_PASS.to_owned();
        if let Some(index) = rules.iter().position(|rule| rule.call == Call::Pass) {
            let chosen = rules.remove(index);
            sets.remove(index);
            origin = format!("{}{}{DEFAULT_PASS}", chosen.origin.unwrap_or_default(), super::ORIGIN_SEPARATOR);
        }
        let won = sets.iter().fold(universe.none(), |so_far, set| so_far.or(set));
        rules.push(Rule::otherwise(Call::Pass).from_generic(origin));
        sets.push(reach.minus(&won));

        // In the key-card layer, only the calls of nodes reading key cards
        // keep the line there; the rest go back to the base, so ordinary
        // lines don't pay for the layer.  The cost: a call there proves
        // something about key cards (a 4♠ that didn't ask holds none), which
        // the base forgets, so a few lines below it no deal reaches.
        let keeps = |rule: &Rule| {
            layer != Layer::Base
                && rule.origin.as_deref().is_some_and(|origin| {
                    self.authored.nodes.iter().any(|node| node.reads_key_cards() && super::origin_includes(origin, &node.name))
                })
        };
        let leads_into: Vec<Layer> =
            rules.iter().map(|rule| if keeps(rule) { layer } else { Layer::Base }).collect();
        let children: Vec<(Call, StateSet, Layer)> =
            rules.iter().map(|rule| rule.call).zip(sets).zip(leads_into.iter().copied()).map(|((call, set), next)| (call, set, next)).collect();

        self.index.insert(calls.to_vec(), self.compiled.system.positions.len());
        self.compiled.system.positions.push(Position {
            auction: calls.to_vec(),
            rules,
            layer,
            leads_into,
        });

        if quiet && quiet_before {
            return;
        }
        for (call, hands, next_layer) in children {
            if !hands.is_empty() {
                let mut after = knowledge.clone();
                after[position] = hands;
                universe.within_deal(&mut after);
                if next_layer != layer {
                    after = after.map(|set| self.universe.convert(&set, layer, next_layer));
                }

                let mut next = calls.to_vec();
                next.push(call);
                self.descend(&next, after, next_layer, quiet);
            }
        }
    }

    /// Run the steps over the contested hands, reporting any left undecided
    fn decide(&mut self, position: &str, steps: &[Step], x: &Bound, y: &Bound, contested: StateSet, universe: &Universe) {
        let mut remaining = contested;

        for step in steps {
            let opinion = any(vec![step.x_wins.clone(), step.y_wins.clone()]);
            let decided = remaining.and(&opinion.set(universe));

            if !decided.is_empty() {
                self.used.insert(step.name.clone());
                remaining = remaining.minus(&decided);
            }
        }

        if let Some(example) = universe.example(&remaining) {
            self.compiled.findings.push(Finding::NeedsDiscriminator {
                node: position.to_owned(),
                first: x.call,
                second: y.call,
                count: remaining.count(),
                example,
            });
        }
    }
}
