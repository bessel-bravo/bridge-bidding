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

use super::author::{Authored, Bound, FitAction, FitEffect, GenericNode, PassKind};
use crate::abstractions::fit::SIDED_FITS;
use crate::abstractions::knowledge::Status;
use contract_bridge::Suit;
use super::view::{AuctionView, Stage, Who};
use super::{Position, Rule, System};
use crate::abstractions::state::{Layer, StateSet, Universe};
use crate::check::{Finding, node_name};
use crate::constraint::{Pred, all, any, never, not};
use contract_bridge::auction::{Auction, Call};
use std::collections::{BTreeMap, BTreeSet};

/// The origin of a pass no node names: every pass should say what it means
/// ([`PassKind`](super::author::PassKind)), so these are reported
pub const UNAUTHORED_PASS: &str = "unauthored pass";

/// The origin of a pass no hand makes, where no node names one: a forced
/// answer, say
pub const NO_PASS: &str = "no hand passes";

/// The output of compiling
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Compiled {
    /// The literal tree
    pub system: System,
    /// Problems only visible before compiling
    pub findings: Vec<Finding>,
    /// Every pass, compiled or implicit, and which nodes name it
    pub passes: Vec<PassRecord>,
}

/// A pass at one point in the auction, and what names it
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PassRecord {
    /// The calls before the pass
    pub auction: Vec<Call>,
    /// Whether no bid was on offer, so the point isn't compiled: an
    /// implicit pass
    pub implicit: bool,
    /// The nodes naming the pass, joined, or [`UNAUTHORED_PASS`]
    pub origin: String,
    /// The hands passing that no node names
    pub unauthored: usize,
    /// One of them
    pub example: Option<crate::abstractions::state::HandState>,
    /// The most total points among every hand passing here
    pub strongest: u8,
    /// Where it is, for grouping: who called last and what kind of call,
    /// filled in only where some pass is unauthored
    pub situation: String,
}

/// Compile an authored system
///
/// Each node is offered only in its stage, checked first and cheaply; a
/// node's availability holding outside its stage isn't looked for (see
/// [`compile_checking_stages`]).
#[must_use]
pub fn compile(authored: &Authored, universe: &Universe) -> Compiled {
    compile_with(authored, universe, false)
}

/// Compile an authored system, also reporting each node whose availability
/// (ignoring its stage) holds in another stage: for `findings` and `check`
#[must_use]
pub fn compile_checking_stages(authored: &Authored, universe: &Universe) -> Compiled {
    compile_with(authored, universe, true)
}

fn compile_with(authored: &Authored, universe: &Universe, check_stages: bool) -> Compiled {
    let compiler = Compiler {
        authored,
        universe,
        lengths: length_sets(universe),
        key_card_lengths: std::sync::Mutex::new(std::collections::HashMap::new()),
    };
    let mut fragment = Fragment::new(check_stages);
    compiler.descend(&mut fragment, &[], Vec::new(), core::array::from_fn(|_| universe.all()), Layer::Base, false);
    let mut compiler = fragment;

    let mut findings = core::mem::take(&mut compiler.compiled.findings);
    for name in authored.discriminator_names() {
        if !compiler.used.contains(&name) {
            findings.push(Finding::UnusedDiscriminator { discriminator: name });
        }
    }
    let known: std::collections::HashSet<&str> = authored.nodes.iter().map(|node| node.name.as_str()).collect();
    let margins = authored.margin.wider_for_bidding.iter().chain(&authored.margin.wider_for_passing).map(|(at, _)| ("margin", at)).chain(authored.margin.without_room.iter().map(|at| ("margin", at)));
    for (node, available) in authored.nodes.iter().map(|node| (node.name.as_str(), node.availability())).chain(margins) {
        for name in available.node_names() {
            if !known.contains(name) {
                findings.push(Finding::UnknownNode { node: node.to_owned(), name: name.to_owned() });
            }
        }
    }
    for node in &authored.nodes {
        if node.declared_stage().is_none() {
            findings.push(Finding::NoStage { node: node.name.clone() });
        }
    }
    for ((node, stage), example) in &compiler.stages.strays {
        let declared = authored.nodes.iter().find(|n| n.name == *node).and_then(GenericNode::declared_stage);
        if let Some(declared) = declared {
            findings.push(Finding::OutOfStage {
                node: node.clone(),
                declared: declared.to_string(),
                stage: stage.to_string(),
                example: example.clone(),
            });
        }
    }
    for node in &authored.nodes {
        // A copy in another stage binds under its menu's name: it's checked
        // only for being available somewhere.
        if node.menu() != node.name {
            if !compiler.stages.seen.contains(&node.name) {
                findings.push(Finding::NeverAvailable { node: node.name.clone() });
            }
            continue;
        }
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
    let offers: Vec<Offer> = bids(authored, calls, universe, &nothing_shown, Vec::new(), &mut StageRecord::default())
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
    stages: &mut StageRecord,
) -> Vec<Bound> {
    let mut auction = Auction::new();

    if auction.try_extend(calls.iter().copied()).is_err() || auction.has_ended() {
        return Vec::new();
    }
    let view = view_of(authored, calls, universe, shown, history);
    let bar = authored.game_bar(&view);
    // Nodes reading key cards bind only in the slam layer, and nodes
    // reading controls only in the slam layer.
    let layer = universe.layer_of();
    let slam = layer == Layer::Slam;
    // Each node's availability is read once: where it holds outside the
    // node's stage, that's recorded, to be reported.
    let stage = view.stage();
    let mut available = Vec::new();
    for node in &authored.nodes {
        let in_stage = node.declared_stage() == Some(stage);
        // The stage first, cheaply: elsewhere only when checking stages.
        if !(in_stage || stages.check) || !node.holds_anywhere(&view) {
            continue;
        }
        if in_stage {
            stages.seen.insert(node.name.clone());
            available.push(node);
        } else {
            stages.strays.entry((node.name.clone(), stage)).or_insert_with(|| node_name(calls));
        }
    }
    available
        .into_iter()
        .filter(|node| slam || !node.reads_a_layer())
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
    let forcing = last_bid_forcing(authored, calls, &history);
    let view = AuctionView::new(calls, universe, shown).with_history(history);
    let invited = view
        .last_bid_node(Who::Partner)
        .and_then(|name| authored.nodes.iter().find(|node| node.name == name))
        .and_then(GenericNode::toward)
        .is_some_and(|(toward, _)| toward == crate::system::goal::Toward::Invites);
    view.with_partner_invited(invited)
        .with_game_forced(forced)
        .with_last_bid_artificial(artificial)
        .with_last_bid_forcing(forcing)
}

/// Whether the latest bid came from a node declared artificial
fn last_bid_artificial(authored: &Authored, calls: &[Call], history: &[Option<String>]) -> bool {
    let Some(index) = calls.iter().rposition(|call| matches!(call, Call::Bid(_))) else { return false };
    history.get(index).and_then(Option::as_deref).is_some_and(|origin| {
        authored.nodes.iter().any(|node| node.is_artificial() && super::origin_includes(origin, &node.name))
    })
}

/// Where a pass is, for grouping unauthored passes: who called last, and
/// what kind of call
fn pass_situation(view: &AuctionView<'_>) -> String {
    let level = if view.contract.is_some_and(crate::prove::is_game) { "game or higher" } else { "below game" };
    match view.last_call() {
        None => "nobody has opened".to_owned(),
        Some((Who::Partner, Call::Bid(_))) if view.last_bid_forcing() => "partner's forcing bid".to_owned(),
        Some((Who::Partner, Call::Bid(_))) if view.game_forced() => "partner's bid, game forced".to_owned(),
        Some((Who::Partner, Call::Bid(_))) if view.last_bid_artificial() => "partner's artificial bid".to_owned(),
        Some((Who::Partner, Call::Bid(_))) => format!("partner's natural bid, {level}"),
        Some((Who::Partner, _)) => "partner's double".to_owned(),
        Some((Who::Me, _)) => "my own call, passed round".to_owned(),
        Some((_, Call::Bid(_))) => format!("their bid, {level}"),
        Some(_) => "their double".to_owned(),
    }
}

/// Whether the latest bid came from a node that forces
fn last_bid_forcing(authored: &Authored, calls: &[Call], history: &[Option<String>]) -> bool {
    let Some(index) = calls.iter().rposition(|call| matches!(call, Call::Bid(_))) else { return false };
    history.get(index).and_then(Option::as_deref).is_some_and(|origin| {
        authored.nodes.iter().any(|node| node.forcing().is_some() && super::origin_includes(origin, &node.name))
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
        // Any game: 4NT (a quantitative invitation, say) is past 3NT.
        !calls[start..].iter().any(|call| matches!(call, Call::Bid(bid) if crate::prove::is_game(*bid)))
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
#[derive(Clone)]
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

/// What compiling reads: shared, unchanged, by every subtree compiled
struct Compiler<'a> {
    authored: &'a Authored,
    universe: &'a Universe,
    /// The hands holding at least each length in each suit, for fit effects
    lengths: Vec<(Suit, u8, StateSet)>,
    /// `lengths` in each slam layer, worked out when first needed
    key_card_lengths: std::sync::Mutex<std::collections::HashMap<Layer, Vec<(Suit, u8, StateSet)>>>,
}

/// What compiling one subtree produces, in tree order: subtrees compiled
/// apart are joined in order, so the result is the same as one walk
struct Fragment {
    compiled: Compiled,
    used: BTreeSet<String>,
    /// Whether each bid of each generic node fired anywhere
    live: BTreeMap<(String, String), (Call, bool)>,
    /// Where each node's availability held, by stage
    stages: StageRecord,
}

impl Fragment {
    fn new(check: bool) -> Self {
        Self {
            compiled: Compiled::default(),
            used: BTreeSet::new(),
            live: BTreeMap::new(),
            stages: StageRecord { check, ..StageRecord::default() },
        }
    }

    /// Append a later subtree's output, as if compiled after this one
    fn join(&mut self, later: Self) {
        self.compiled.system.positions.extend(later.compiled.system.positions);
        self.compiled.findings.extend(later.compiled.findings);
        self.compiled.passes.extend(later.compiled.passes);
        self.used.extend(later.used);
        for (key, (call, fired)) in later.live {
            self.live.entry(key).or_insert((call, false)).1 |= fired;
        }
        self.stages.seen.extend(later.stages.seen);
        for (key, example) in later.stages.strays {
            self.stages.strays.entry(key).or_insert(example);
        }
    }
}

/// Subtrees this shallow are compiled in parallel; deeper ones in one walk
const PARALLEL_DEPTH: usize = 16;

/// Where each node's availability held, by stage
#[derive(Default)]
struct StageRecord {
    /// Whether to look for nodes available outside their stage
    check: bool,
    /// Nodes available here, in their own stage
    seen: BTreeSet<String>,
    /// Nodes whose availability holds outside their stage, by the stage,
    /// with an auction there
    strays: BTreeMap<(String, Stage), String>,
}

impl Compiler<'_> {

    /// The bids some hand reaching here can make, partnership facts resolved
    ///
    /// A bid no hand can make here is dropped, so a point where every bid is
    /// like that (generic games are available almost everywhere) isn't
    /// compiled at all: it's an implicit pass.  Dropped bids are still
    /// recorded, so a node that can never be made anywhere is still found.
    ///
    /// Also says whether a bid was on offer that no hand here can make.
    fn live_bids(&self, out: &mut Fragment, calls: &[Call], history: &[Option<String>], knowledge: &[StateSet; 4], layer: Layer) -> (Vec<Bound>, bool) {
        let universe = self.universe.layer(layer);
        let position = calls.len() % 4;
        let reach = &knowledge[position];
        let partner = &knowledge[(position + 2) % 4];
        let mut live = Vec::new();
        let mut unaffordable = false;
        for mut bid in bids(self.authored, calls, universe, knowledge, history.to_vec(), &mut out.stages) {
            bid.eligible = bid.eligible.resolve(partner, universe);
            if bid.eligible.within(universe, reach).is_empty() {
                unaffordable |= bid.call != Call::Pass;
                out.live.entry((bid.node.clone(), bid.call.to_string())).or_insert((bid.call, false));
            } else {
                live.push(bid);
            }
        }
        (live, unaffordable)
    }

    /// Whether a point is a menu every hand is too weak for: the overcall
    /// menu, its bids on offer but none affordable (a passed hand over
    /// 1♦ P 1♠, say), so its too-weak pass takes every hand
    ///
    /// Recorded as a position (2026-12-26), so the pass reads as the menu's
    /// too-weak branch rather than an implicit pass.
    fn too_weak_for_all(calls: &[Call], bids: &[Bound], unaffordable: bool) -> bool {
        unaffordable
            && Stage::after(calls) == Stage::Overcalling
            && bids.iter().any(|bid| bid.pass_kind == Some(PassKind::TooWeak))
    }

    /// Compile the next point with bids on offer: here, or after a silent opponent
    ///
    /// A point where the only bids are deliberate passes (no defence yet,
    /// say) is quiet, like one with no bids at all: it's recorded, so the
    /// pass says why, but two quiet points in a row end the line, as two
    /// silent seats always have.  `quiet` says the point before was quiet.
    ///
    /// `layer` is the universe layer `knowledge` is in.  A point where a node
    /// reading key cards is on offer is compiled in the slam layer.
    ///
    /// `history` names the generic node that made each call so far, where known.
    fn descend(&self, out: &mut Fragment, calls: &[Call], history: Vec<Option<String>>, knowledge: [StateSet; 4], layer: Layer, quiet: bool) {
        // Labels never make a position on their own.
        let (knowledge, layer) = self.enter(calls, &history, knowledge, layer);
        let (bids, unaffordable) = self.live_bids(out, calls, &history, &knowledge, layer);
        let too_weak = Self::too_weak_for_all(calls, &bids, unaffordable);
        if too_weak || bids.iter().any(|bid| !bid.label) {
            self.compile_position(out, calls, history, knowledge, bids, quiet, layer, too_weak);
            return;
        }
        self.implicit_pass(out, calls, &history, &knowledge, &bids, layer);
        if quiet {
            return;
        }

        let mut next = calls.to_vec();
        next.push(Call::Pass);
        // No position here, so no node made this pass.
        let mut history = history;
        history.push(None);
        let (knowledge, layer) = self.enter(&next, &history, knowledge, layer);
        let (bids, unaffordable) = self.live_bids(out, &next, &history, &knowledge, layer);
        let too_weak = Self::too_weak_for_all(&next, &bids, unaffordable);
        if too_weak || bids.iter().any(|bid| !bid.label) {
            self.compile_position(out, &next, history, knowledge, bids, true, layer, too_weak);
        } else {
            self.implicit_pass(out, &next, &history, &knowledge, &bids, layer);
        }
    }

    /// Name a pass where no bid is on offer: only authored and punitive
    /// passes can (a pass to play or not competing declines bids on offer),
    /// and any hands they don't take are unauthored
    fn implicit_pass(&self, out: &mut Fragment, calls: &[Call], history: &[Option<String>], knowledge: &[StateSet; 4], bids: &[Bound], layer: Layer) {
        let universe = self.universe.layer(layer);
        let reach = &knowledge[calls.len() % 4];
        let ended = calls.len() >= 4 && calls[calls.len() - 3..].iter().all(|call| *call == Call::Pass);
        if reach.is_empty() || ended {
            return;
        }
        let naming: Vec<&Bound> =
            bids.iter().filter(|bid| bid.call == Call::Pass && bid.pass_kind.is_some_and(|kind| !kind.declines())).collect();
        // A pass naming only what's left stands aside where another names it.
        let others = naming.iter().any(|bid| !bid.nothing_else);
        let mut covered = universe.none();
        let mut names: Vec<&str> = Vec::new();
        for bid in naming.into_iter().filter(|bid| !(others && bid.nothing_else)) {
            out.live.entry((bid.node.clone(), bid.call.to_string())).or_insert((bid.call, false)).1 = true;
            covered = covered.or(&bid.eligible.within(universe, reach));
            if !names.contains(&bid.node.as_str()) {
                names.push(&bid.node);
            }
        }
        let origin = names.join(super::ORIGIN_SEPARATOR);
        let left = reach.minus(&covered);
        self.record_pass(out, calls, history, knowledge, layer, true, origin, &left, reach);
    }

    /// Record a pass, and what's unauthored about it
    #[allow(clippy::too_many_arguments, reason = "one record, from two callers")]
    fn record_pass(
        &self,
        out: &mut Fragment,
        calls: &[Call],
        history: &[Option<String>],
        knowledge: &[StateSet; 4],
        layer: Layer,
        implicit: bool,
        origin: String,
        left: &StateSet,
        passing: &StateSet,
    ) {
        let universe = self.universe.layer(layer);
        let strongest = universe.ranges(passing).map_or(0, |((_, most), _)| most);
        let situation = if left.is_empty() {
            String::new()
        } else {
            pass_situation(&view_of(self.authored, calls, universe, knowledge, history.to_vec()))
        };
        let origin = match (origin.is_empty(), left.is_empty()) {
            (true, true) => NO_PASS.to_owned(),
            (true, false) => UNAUTHORED_PASS.to_owned(),
            (false, true) => origin,
            (false, false) => format!("{origin}{}{UNAUTHORED_PASS}", super::ORIGIN_SEPARATOR),
        };
        out.compiled.passes.push(PassRecord {
            auction: calls.to_vec(),
            implicit,
            origin,
            unauthored: left.count(),
            example: universe.example(left).map(|state| state.base()),
            strongest,
            situation,
        });
    }

    /// The knowledge and layer to compile this point in: lifted to the
    /// slam layer if a node reading key cards is on offer here, or to
    /// the slam layer if one reading controls is
    fn enter(&self, calls: &[Call], history: &[Option<String>], knowledge: [StateSet; 4], layer: Layer) -> ([StateSet; 4], Layer) {
        if layer != Layer::Base || !self.authored.nodes.iter().any(GenericNode::reads_a_layer) {
            return (knowledge, layer);
        }
        let mut auction = Auction::new();
        if auction.try_extend(calls.iter().copied()).is_err() || auction.has_ended() {
            return (knowledge, layer);
        }
        let view = view_of(self.authored, calls, self.universe, &knowledge, history.to_vec());
        let needs = |reads: fn(&GenericNode) -> bool| self.authored.nodes.iter().any(|node| reads(node) && node.is_available(&view));
        // Key cards are for an agreed major: without one, no key-card node binds.
        let wanted = needs(GenericNode::reads_controls)
            || (view.agreed_major().is_some() && needs(GenericNode::reads_key_cards));
        if !wanted {
            return (knowledge, layer);
        }
        let to = Layer::Slam;
        let mut lifted = knowledge.map(|set| self.universe.convert(&set, Layer::Base, to));
        self.universe.layer(to).within_deal(&mut lifted);
        (lifted, to)
    }

    /// The hands holding each sided-fit length, in a layer
    fn lengths(&self, layer: Layer) -> Vec<(Suit, u8, StateSet)> {
        match layer {
            Layer::Base => self.lengths.clone(),
            Layer::Slam => {
                let universe = self.universe;
                let mut cache = self.key_card_lengths.lock().expect("no panic while held");
                cache.entry(layer).or_insert_with(|| length_sets(universe.layer(layer))).clone()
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

    #[allow(clippy::too_many_arguments, reason = "the walk's state")]
    fn compile_position(
        &self,
        out: &mut Fragment,
        calls: &[Call],
        history: Vec<Option<String>>,
        knowledge: [StateSet; 4],
        mut bids: Vec<Bound>,
        quiet_before: bool,
        layer: Layer,
        too_weak_for_all: bool,
    ) {
        // A pass to play or not competing declines the bids on offer, and a
        // pass naming only what's left with nothing on offer stands aside
        // where something is.  Bids on offer that no hand here can afford
        // still count: the too-weak pass declines them.
        let developing = too_weak_for_all || bids.iter().any(|bid| bid.call != Call::Pass);
        bids.retain(|bid| developing || !bid.pass_kind.is_some_and(PassKind::declines));
        let others = bids.iter().any(|bid| !bid.nothing_else);
        bids.retain(|bid| !(others && bid.nothing_else));
        let quiet = !developing;
        let universe = self.universe.layer(layer);
        let name = node_name(calls);
        let position = calls.len() % 4;
        let reach = knowledge[position].clone();
        let partner = &knowledge[(position + 2) % 4];

        let lengths = self.lengths(layer);
        for bid in &mut bids {
            let hands = bid.eligible.within(universe, &reach);
            bid.fits = fit_actions(&hands, partner, &lengths);
        }

        let eligible: Vec<StateSet> = bids
            .iter()
            .map(|bid| bid.eligible.within(universe, &reach))
            .collect();

        // Bids of the same call (a strong and a takeout double, say) never
        // need deciding between: either way, the call is made.
        let mut steps = BTreeMap::new();
        let partner_summary = std::cell::OnceCell::new();
        for (index, x) in bids.iter().enumerate() {
            for (offset, y) in bids.iter().enumerate().skip(index + 1) {
                if x.call == y.call {
                    continue;
                }
                // Resolved against partner here: a step may read the
                // partnership (the game suits' longest fit, say).
                let pair: Vec<Step> = self
                    .steps(x, y)
                    .into_iter()
                    .map(|step| {
                        if !step.x_wins.mentions_partner() && !step.y_wins.mentions_partner() {
                            return step;
                        }
                        let summary = partner_summary.get_or_init(|| universe.summary(partner));
                        Step {
                            x_wins: step.x_wins.resolve_summarised(summary.as_ref()),
                            y_wins: step.y_wins.resolve_summarised(summary.as_ref()),
                            ..step
                        }
                    })
                    .collect();
                self.decide(out, &name, &pair, x, y, eligible[index].and(&eligible[offset]), universe);
                steps.insert((index, offset), pair);
            }
        }

        let mut rules = Vec::new();
        let mut sets: Vec<StateSet> = Vec::new();
        for (index, x) in bids.iter().enumerate() {
            let mut parts = vec![x.eligible.clone()];
            let mut rivals = Vec::new();

            for (offset, y) in bids.iter().enumerate().filter(|(_, y)| y.call != x.call) {
                // From Y's side: the hands where Y wins.
                let theirs = if index < offset { swapped(&steps[&(index, offset)]) } else { steps[&(offset, index)].clone() };
                let beaten = beats(&theirs);
                parts.push(any(vec![not(y.eligible.clone()), not(beaten)]));
                rivals.push(super::Rival {
                    node: y.node.clone(),
                    call: y.call,
                    eligible: y.eligible.resolve(partner, universe),
                    steps: theirs
                        .iter()
                        .map(|step| {
                            (step.name.clone(), step.y_wins.resolve(partner, universe), step.x_wins.resolve(partner, universe))
                        })
                        .collect(),
                });
            }
            let why = super::Why { node: x.node.clone(), eligible: x.eligible.resolve(partner, universe), rivals };

            let pred = all(parts).resolve(partner, universe);
            let hands = pred.within(universe, &reach);

            let key = (x.node.clone(), x.call.to_string());
            out.live.entry(key).or_insert((x.call, false)).1 |= !hands.is_empty();

            // One rule per call: a call several nodes make shows any of them.
            if let Some(same) = rules.iter().position(|rule: &Rule| rule.call == x.call) {
                let rule: &mut Rule = &mut rules[same];
                if let super::When::Pred(earlier) = &rule.when {
                    rule.when = super::When::Pred(any(vec![earlier.clone(), pred]));
                }
                let origin = rule.origin.take().unwrap_or_default();
                rule.origin = Some(format!("{origin}{}{}", super::ORIGIN_SEPARATOR, x.node));
                rule.why.push(why);
                sets[same] = sets[same].or(&hands);
                continue;
            }
            sets.push(hands);
            let mut rule = Rule::new(x.call, pred).from_generic(x.node.clone());
            rule.why.push(why);
            rules.push(rule);
        }

        let won = sets.iter().fold(universe.none(), |so_far, set| so_far.or(set));
        let contested = eligible.iter().fold(universe.none(), |so_far, set| so_far.or(set));
        let lost = contested.minus(&won);

        if let Some(example) = universe.example(&lost) {
            out.compiled.findings.push(Finding::DiscriminatorCycle {
                node: name,
                count: lost.count(),
                example,
            });
        }

        // The pass takes every hand no bid takes.  The pass nodes name it
        // (to play, say); hands none of them takes are unauthored.
        let mut origin = String::new();
        let mut named = universe.none();
        if let Some(index) = rules.iter().position(|rule| rule.call == Call::Pass) {
            origin = rules.remove(index).origin.unwrap_or_default();
            named = sets.remove(index);
        }
        let won = sets.iter().fold(universe.none(), |so_far, set| so_far.or(set));
        let passes = reach.minus(&won);
        self.record_pass(out, calls, &history, &knowledge, layer, false, origin, &passes.minus(&named), &passes);
        let origin = out.compiled.passes.last().map(|record| record.origin.clone()).unwrap_or_default();
        rules.push(Rule::otherwise(Call::Pass).from_generic(origin));
        sets.push(passes);

        // In the slam layer, only the calls of nodes reading key cards
        // keep the line there; the rest go back to the base, so ordinary
        // lines don't pay for the layer.  The cost: a call there proves
        // something about key cards (a 4♠ that didn't ask holds none), which
        // the base forgets, so a few lines below it no deal reaches.
        // Likewise in the slam layer, for the nodes reading controls.
        let reads = |node: &GenericNode| match layer {
            Layer::Base => false,
            Layer::Slam => node.reads_a_layer(),
        };
        let keeps = |rule: &Rule| {
            rule.origin.as_deref().is_some_and(|origin| {
                self.authored.nodes.iter().any(|node| reads(node) && super::origin_includes(origin, &node.name))
            })
        };
        let leads_into: Vec<Layer> =
            rules.iter().map(|rule| if keeps(rule) { layer } else { Layer::Base }).collect();
        let children: Vec<(Call, Option<String>, StateSet, Layer)> = rules
            .iter()
            .zip(sets)
            .zip(leads_into.iter().copied())
            .map(|((rule, set), next)| (rule.call, rule.origin.clone(), set, next))
            .filter(|(_, _, set, _)| !set.is_empty())
            .collect();

        out.compiled.system.positions.push(Position {
            auction: calls.to_vec(),
            rules,
            layer,
            leads_into,
        });

        if quiet && quiet_before {
            return;
        }
        let child = |out: &mut Fragment, (call, origin, hands, next_layer): (Call, Option<String>, StateSet, Layer)| {
            let mut after = knowledge.clone();
            after[position] = hands;
            universe.within_deal(&mut after);
            if next_layer != layer {
                after = after.map(|set| self.universe.convert(&set, layer, next_layer));
            }

            let mut next = calls.to_vec();
            next.push(call);
            let mut history = history.clone();
            history.push(origin);
            self.descend(out, &next, history, after, next_layer, quiet);
        };
        if calls.len() < PARALLEL_DEPTH && children.len() > 1 {
            use rayon::prelude::*;
            let check = out.stages.check;
            let parts: Vec<Fragment> = children
                .into_par_iter()
                .map(|each| {
                    let mut part = Fragment::new(check);
                    child(&mut part, each);
                    part
                })
                .collect();
            for part in parts {
                out.join(part);
            }
        } else {
            for each in children {
                child(out, each);
            }
        }
    }

    /// Run the steps over the contested hands, reporting any left undecided
    fn decide(&self, out: &mut Fragment, position: &str, steps: &[Step], x: &Bound, y: &Bound, contested: StateSet, universe: &Universe) {
        let mut remaining = contested;

        for step in steps {
            let opinion = any(vec![step.x_wins.clone(), step.y_wins.clone()]);
            let decided = opinion.within(universe, &remaining);

            if !decided.is_empty() {
                out.used.insert(step.name.clone());
                remaining = remaining.minus(&decided);
            }
        }

        if let Some(example) = universe.example(&remaining) {
            out.compiled.findings.push(Finding::NeedsDiscriminator {
                node: position.to_owned(),
                first: x.call,
                second: y.call,
                count: remaining.count(),
                example,
            });
        }
    }
}
