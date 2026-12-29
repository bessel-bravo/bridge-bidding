//! Judge the bidding toward a goal, such as a major game, working backwards
//! from where the auction stops.
//!
//! The verdicts are indicative, not obligations the system must meet: points and
//! fit alone don't settle game, so they flag lines worth a look.
//!
//! The hands that reach a point in the auction are a rectangle: every hand one
//! partner can hold, against every hand the other can.  Each partner's calls
//! depend only on their own hand and the public auction, so nothing ties the
//! two sides together.  A goal is a threshold on the pair, so it reads the
//! rectangle directly:
//!
//! - A hand proving the threshold with a fit, opposite every hand partner
//!   holds, must bid game or force.
//! - A hand where it's ruled out must stop below game: it mustn't bid game,
//!   invite it, or let the auction stop there.
//! - Otherwise game is open: bidding it is allowed, and stopping short misses
//!   it, except where the system allows a wider margin for passing.
//!
//! Combined values ignore the cards the two hands can't both hold, past the
//! 13 cards of a suit and 40 HCP.  Pairs where either hand is a wow hand are
//! left out until wow hands get their own treatment.

use super::{Context, is_game};
use crate::abstractions::private::ShapeClass;
use crate::abstractions::state::{HandState, MAX_UPGRADE, StateSet, Universe};
use crate::abstractions::vocabulary;
use crate::check::{Analysis, node_name};
use crate::system::author::{Authored, Forcing};
use crate::system::goal::{Goal, Toward};
use crate::system::view::AuctionView;
use contract_bridge::auction::{Auction, Call};
use contract_bridge::{Bid, Strain, Suit};
use core::fmt;

/// The majors
const MAJORS: [Suit; 2] = [Suit::Spades, Suit::Hearts];

/// The cards a major fit needs
const FIT: u8 = 8;

/// Most HCP two hands can hold between them
const DECK_HCP: u8 = 40;

/// What a balanced hand holds in the majors, as notrump cover sees it:
/// length and whether it stops each, in [`MAJORS`] order
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Cover {
    lengths: [u8; 2],
    stops: [bool; 2],
}

impl Cover {
    fn of(hand: &HandState) -> Self {
        Self {
            lengths: MAJORS.map(|suit| hand.len(suit)),
            stops: MAJORS.map(|suit| hand.stops(suit)),
        }
    }

    /// Whether the two hands cover both majors: 5+ cards between them, or a
    /// stopper (4+ cards included) in either
    fn with(self, other: Self) -> bool {
        (0..2).all(|i| self.lengths[i] + other.lengths[i] >= 5 || self.stops[i] || other.stops[i])
    }
}

fn balanced(hand: &HandState) -> bool {
    hand.shape() == ShapeClass::Balanced
}

/// What one side of the rectangle can hold, for questions about pairs
struct Side {
    /// Fewest total points
    min_hcp: u8,
    /// Most total points
    max_hcp: u8,
    /// Fewest real HCP, for what the deck allows
    fewest_real_hcp: u8,
    /// Whether every hand is balanced
    all_balanced: bool,
    /// For the balanced hands, each cover held and its total points, as bits
    notrump: Vec<(Cover, u64)>,
    /// Every cover held, balanced or not
    covers: Vec<Cover>,
    /// Fewest cards in each suit, in [`Suit::ASC`] order
    min_len: [u8; 4],
    /// For each suit and exact length, the total points held, as bits
    hcp_by_len: [[u64; 14]; 4],
}

impl Side {
    fn of(hands: &StateSet, universe: &Universe) -> Self {
        let mut side = Self {
            min_hcp: u8::MAX,
            max_hcp: 0,
            fewest_real_hcp: u8::MAX,
            all_balanced: true,
            notrump: Vec::new(),
            covers: Vec::new(),
            min_len: [u8::MAX; 4],
            hcp_by_len: [[0; 14]; 4],
        };
        for state in universe.iter(hands) {
            side.min_hcp = side.min_hcp.min(state.points());
            side.max_hcp = side.max_hcp.max(state.points());
            side.fewest_real_hcp = side.fewest_real_hcp.min(state.hcp);
            let cover = Cover::of(state);
            if !side.covers.contains(&cover) {
                side.covers.push(cover);
            }
            if balanced(state) {
                let cover = Cover::of(state);
                match side.notrump.iter_mut().find(|(held, _)| *held == cover) {
                    Some((_, bits)) => *bits |= 1 << state.points(),
                    None => side.notrump.push((cover, 1 << state.points())),
                }
            } else {
                side.all_balanced = false;
            }
            for suit in Suit::ASC {
                let length = state.len(suit);
                side.min_len[suit as usize] = side.min_len[suit as usize].min(length);
                side.hcp_by_len[suit as usize][usize::from(length)] |= 1 << state.points();
            }
        }
        side
    }

    /// Whether this hand can sit opposite some hand on this side at all: 40 TP
    /// and 13 cards in each suit between them, judged from the minimums
    fn can_face(&self, hand: &HandState) -> bool {
        hand.hcp + self.fewest_real_hcp <= DECK_HCP
            && Suit::ASC.iter().all(|suit| hand.len(*suit) + self.min_len[*suit as usize] <= 13)
    }

    /// Whether this hand proves the goal in this suit, opposite every hand on this side
    fn proves(&self, hand: &HandState, suit: Suit, hcp: u8, fit: u8) -> bool {
        hand.points() + self.min_hcp >= hcp && hand.len(suit) + self.min_len[suit as usize] >= fit
    }

    /// The majors this hand proves the goal in
    fn proven(&self, hand: &HandState, hcp: u8, fit: u8) -> Vec<Suit> {
        MAJORS.into_iter().filter(|suit| self.proves(hand, *suit, hcp, fit)).collect()
    }

    /// A pair this hand makes with some hand on this side, holding the goal:
    /// the major, partner's HCP, and partner's length in it
    fn allows(&self, hand: &HandState, hcp: u8, fit: u8) -> Option<(Suit, u8, u8)> {
        self.allows_in(&MAJORS, hand, hcp, fit)
    }

    /// The partner HCP totals that take this hand to `hcp`, as bits
    fn wanted(hand: &HandState, hcp: u8) -> Option<u64> {
        let low = hcp.saturating_sub(hand.points());
        // Partner's real HCP leave the deck's rest, and the upgrade adds 3 at most.
        let high = (DECK_HCP + MAX_UPGRADE).saturating_sub(hand.hcp).min(63);
        (low <= high).then(|| (u64::MAX >> (63 - high)) & (u64::MAX << low))
    }

    /// Whether this hand proves notrump game opposite every hand on this side
    fn proves_notrump(&self, hand: &HandState, hcp: u8) -> bool {
        balanced(hand)
            && self.all_balanced
            && hand.points() + self.min_hcp >= hcp
            && self.notrump.iter().all(|(cover, _)| Cover::of(hand).with(*cover))
    }

    /// A balanced hand on this side that makes notrump game with this one:
    /// its cover and HCP
    fn allows_notrump(&self, hand: &HandState, hcp: u8) -> Option<(Cover, u8)> {
        let wanted = Self::wanted(hand, hcp)?;
        if !balanced(hand) {
            return None;
        }
        self.notrump.iter().find_map(|(cover, bits)| {
            let held = bits & wanted;
            #[allow(clippy::cast_possible_truncation, reason = "bit positions are below 64")]
            (held != 0 && Cover::of(hand).with(*cover)).then(|| (*cover, held.trailing_zeros() as u8))
        })
    }

    /// The same, in one of these suits only
    fn allows_in(&self, suits: &[Suit], hand: &HandState, hcp: u8, fit: u8) -> Option<(Suit, u8, u8)> {
        let wanted = Self::wanted(hand, hcp)?;

        suits.iter().copied().find_map(|suit| {
            let mine = hand.len(suit);
            (fit.saturating_sub(mine)..=13 - mine).find_map(|length| {
                let held = self.hcp_by_len[suit as usize][usize::from(length)] & wanted;
                #[allow(clippy::cast_possible_truncation, reason = "bit positions are below 64")]
                (held != 0).then(|| (suit, held.trailing_zeros() as u8, length))
            })
        })
    }
}

/// How unusual a hand's shape is, for choosing examples: flatter first
fn oddness(state: &HandState) -> [u8; 4] {
    state.pattern()
}

/// The most ordinary hand on the other side of a pair, for an example
fn partner_with(hands: &StateSet, universe: &Universe, suit: Suit, hcp: u8, length: u8) -> Option<HandState> {
    universe
        .iter(hands)
        .filter(|state| state.points() == hcp && state.len(suit) == length)
        .min_by_key(|state| oddness(state))
        .copied()
}

/// The most ordinary balanced hand with this cover and HCP, for an example
fn partner_covering(hands: &StateSet, universe: &Universe, cover: Cover, hcp: u8) -> Option<HandState> {
    universe
        .iter(hands)
        .filter(|state| state.points() == hcp && balanced(state) && Cover::of(state) == cover)
        .min_by_key(|state| oddness(state))
        .copied()
}

/// What a bid does about a major fit, read from what it proves
///
/// - Confirms: the partnership's 8 cards are proven after the bid, not before.
/// - Rules out: they were possible before and aren't after.
/// - Explores: still open, but the bid narrowed which major lengths the bidder
///   can hold (taken jointly, so "a 4-card major" explores both).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FitMove {
    /// Majors whose fit the bid proves
    pub confirms: Vec<Suit>,
    /// Majors whose fit the bid rules out
    pub rules_out: Vec<Suit>,
    /// Majors whose fit stays open but which the bid tells partner more about
    pub explores: Vec<Suit>,
    /// Majors whose fit was open before the bid
    pub open_before: Vec<Suit>,
}

impl FitMove {
    /// Whether the bid did something about a fit that was open
    #[must_use]
    pub fn moves(&self) -> bool {
        !(self.confirms.is_empty() && self.rules_out.is_empty() && self.explores.is_empty())
    }
}

fn length_range(hands: &StateSet, universe: &Universe, suit: Suit) -> (u8, u8) {
    universe.iter(hands).fold((u8::MAX, 0), |(low, high), state| (low.min(state.len(suit)), high.max(state.len(suit))))
}

fn major_lengths(hands: &StateSet, universe: &Universe) -> Vec<(u8, u8)> {
    let mut pairs: Vec<(u8, u8)> =
        universe.iter(hands).map(|state| (state.len(Suit::Hearts), state.len(Suit::Spades))).collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// What a bid does about each major fit: `before` and `after` are what the
/// bidder had shown before it and shows with it, `partner` what partner has shown
#[must_use]
pub fn fit_move(before: &StateSet, after: &StateSet, partner: &StateSet, universe: &Universe) -> FitMove {
    let mut found = FitMove::default();
    if after.is_empty() || partner.is_empty() {
        return found;
    }
    let narrowed = major_lengths(before, universe) != major_lengths(after, universe);
    for suit in MAJORS {
        let theirs = length_range(partner, universe, suit);
        let (was, now) = (length_range(before, universe, suit), length_range(after, universe, suit));
        let proven = |(low, _): (u8, u8)| low + theirs.0 >= FIT;
        let possible = |(_, high): (u8, u8)| high + theirs.1 >= FIT;
        if proven(was) || !possible(was) {
            continue;
        }
        found.open_before.push(suit);
        if proven(now) {
            found.confirms.push(suit);
        } else if !possible(now) {
            found.rules_out.push(suit);
        } else if narrowed {
            found.explores.push(suit);
        }
    }
    found
}

/// What went right or wrong at one call, for one goal
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The auction stops in game, proven for every pair
    Reached,
    /// The auction stops in game, where some hands rule it out
    BadGame,
    /// The auction stops below game, and some pairs could hold it
    Missed,
    /// Hands that prove the goal's full threshold made a call that's neither game nor forcing
    NotBid,
    /// Hands bid or invite game where the goal's threshold is ruled out
    RuledOut,
    /// A game-forcing auction stops below 3NT
    ForceDropped,
    /// Game is live and a major fit open, but the bid neither explores nor settles it
    Unexplored,
    /// 3NT, where some pair holds an 8-card major fit
    NotrumpWithMajorFit,
    /// 3NT, where some pair leaves a major uncovered (no 5 cards between
    /// them, no stopper or 4 cards in either hand)
    NotrumpUncovered,
    /// Stops below 4M and 3NT where some pair holds 26+
    ClearMiss,
}

impl Verdict {
    /// Whether this flags a line worth a look
    #[must_use]
    pub const fn fails(&self) -> bool {
        !matches!(self, Self::Reached)
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Reached => "reaches game",
            Self::BadGame => "bad game",
            Self::Missed => "missed game",
            Self::NotBid => "proves game but doesn't bid it or force",
            Self::RuledOut => "bids or invites game where it's ruled out",
            Self::ForceDropped => "stops below game in a game-forcing auction",
            Self::Unexplored => "leaves an open major fit unexplored while game is live",
            Self::NotrumpWithMajorFit => "3NT with an 8-card major fit",
            Self::NotrumpUncovered => "3NT with a major uncovered",
            Self::ClearMiss => "stops below 4M and 3NT with 26+",
        })
    }
}

/// One finding about a goal, at one call
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalCheck {
    /// The goal judged
    pub goal: Goal,
    /// The calls before it
    pub auction: Vec<Call>,
    /// The call judged
    pub call: Call,
    /// Whether the call was made by no node: the auction simply stopped
    pub implicit: bool,
    /// What happened
    pub verdict: Verdict,
    /// How many of the caller's states it applies to
    pub states: usize,
    /// One pair, explained
    pub example: String,
}

impl fmt::Display for GoalCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let call = if self.implicit { "(P)".to_owned() } else { self.call.to_string() };
        write!(f, "{} {call}: {}, {} states, e.g. {}", node_name(&self.auction), self.verdict, self.states, self.example)
    }
}

/// One call made at a point in the auction, explicit or not
struct Decision {
    auction: Vec<Call>,
    call: Call,
    implicit: bool,
    hands: StateSet,
    partner: StateSet,
    /// The auction this call is made from, as recorded in the analysis
    known_at: Vec<Call>,
    /// What the caller had shown before this call
    shown_before: StateSet,
}

/// The last bid of an auction
fn contract(auction: &[Call]) -> Option<Bid> {
    auction.iter().rev().find_map(|call| match call {
        Call::Bid(bid) => Some(*bid),
        _ => None,
    })
}

/// Whether this side has made a game-forcing bid, and nobody has bid game since
///
/// Every bid in a game-forcing auction forces, so it needn't say so itself.
fn game_forced(authored: &Authored, context: &Context<'_>, auction: &[Call]) -> bool {
    let history = context.history(auction);
    let side = auction.len() % 2;
    let forced_at = history.iter().enumerate().position(|(index, origin)| {
        index % 2 == side
            && origin
                .as_ref()
                .and_then(|origin| authored.nodes.iter().find(|node| node.name == *origin))
                .is_some_and(|node| node.forcing() == Some(Forcing::Game))
    });
    forced_at.is_some_and(|start| {
        !auction[start..].iter().any(|call| matches!(call, Call::Bid(bid) if is_game(*bid)))
    })
}

/// Whether passing here ends the auction for this side, with silent opponents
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

/// Every call made, with the passes made where nothing is authored
fn decisions(context: &Context<'_>, analysis: &Analysis) -> Vec<Decision> {
    let mut found = Vec::new();

    for proof in &analysis.proofs {
        let Some(before) = analysis.knowledge_at(&proof.auction) else { continue };
        found.push(Decision {
            shown_before: before[proof.auction.len() % 4].clone(),
            auction: proof.auction.clone(),
            call: proof.call,
            implicit: false,
            hands: proof.hands.clone(),
            partner: proof.partner.clone(),
            known_at: proof.auction.clone(),
        });

        // After a bid, if nothing is authored for partner, partner passes.
        let Call::Bid(_) = proof.call else { continue };
        let mut next = proof.auction.clone();
        next.push(proof.call);
        let mut turn = next.clone();
        turn.push(Call::Pass);
        if context.position(&turn).is_some() || !pass_ends(&turn) {
            continue;
        }
        // Unless the opponent between always has a bid: then partner is never here.
        if context.position(&next).is_some() && analysis.proof(&next, Call::Pass).is_none() {
            continue;
        }
        let Some(knowledge) = analysis.knowledge_at(&next) else { continue };
        found.push(Decision {
            shown_before: knowledge[turn.len() % 4].clone(),
            hands: knowledge[turn.len() % 4].clone(),
            partner: proof.hands.clone(),
            auction: turn,
            call: Call::Pass,
            implicit: true,
            known_at: next,
        });
    }
    found
}

/// Whether partner, with silent opponents, never passes this bid: whatever
/// the bid is called, it doesn't stop there
///
/// This is how slam bidding reads without naming it: a key-card answer or a
/// cue bid isn't game in the agreed suit, but the auction always goes on.
fn never_passed(context: &Context<'_>, auction: &[Call], call: Call) -> bool {
    if !matches!(call, Call::Bid(_)) {
        return false;
    }
    let turn = [auction, &[call, Call::Pass]].concat();
    context.position(&turn).is_some() && context.base.proof(&turn, Call::Pass).is_none()
}

/// The hands making a call that name the suit they bid: with several nodes
/// making it (4♠, a cue bid with hearts agreed or game in spades), those
/// some natural one takes
fn naturally(context: &Context<'_>, universe: &Universe, decision: &Decision) -> StateSet {
    let Some(rule) =
        context.position(&decision.auction).and_then(|position| position.rules.iter().find(|rule| rule.call == decision.call))
    else {
        return decision.hands.clone();
    };
    // Artificial bids, and games bid on shape below the points bar.
    let artificial = |name: &str| context.authored.nodes.iter().any(|node| node.name == name && (node.is_artificial() || node.is_shape_game()));
    if !rule.why.iter().any(|why| artificial(&why.node)) {
        return decision.hands.clone();
    }
    rule.why
        .iter()
        .filter(|why| !artificial(&why.node))
        .fold(universe.none(), |hands, why| hands.or(&why.eligible.within(universe, &decision.hands)))
}

/// A game contract: 3NT, four of a major, or five of a minor
fn reaches_game(bid: Option<Bid>) -> bool {
    bid.is_some_and(is_game)
}

/// Where a game-forcing auction may stop: 3NT or higher, including the 4♣
/// and 4♦ escapes, until minor games are judged
fn honours_the_force(bid: Option<Bid>) -> bool {
    bid.is_some_and(|bid| bid.level.get() >= 4 || (bid.level.get() == 3 && bid.strain == Strain::Notrump))
}

/// Whether the side to call is passing out the opponents' contract doubled:
/// in a game-forcing auction, taking the penalty is as good as game
fn defending_doubled(auction: &[Call]) -> bool {
    let Some(at) = auction.iter().rposition(|call| matches!(call, Call::Bid(_))) else { return false };
    at % 2 != auction.len() % 2 && auction[at..].contains(&Call::Double)
}

/// Check the bidding toward a goal: every finding, and every game reached
///
/// - [`Goal::MajorGame`]: four of a major with an 8-card fit.
/// - [`Goal::NotrumpGame`]: 3NT, balanced opposite balanced with the majors
///   covered.  Bidding or inviting it is ruled out on points alone, since
///   game-forcing auctions fall back to 3NT whatever the shape.
/// - [`Goal::AnyGame`]: points alone.  A hand certain of 25 must bid game or
///   force, and a game-forcing auction mustn't stop below 3NT.
#[must_use]
pub fn check_goal(authored: &Authored, universe: &Universe, goal: Goal) -> Vec<GoalCheck> {
    check_goals(authored, universe, &[goal])
}

/// Check every goal
#[must_use]
pub fn check_games(authored: &Authored, universe: &Universe) -> Vec<GoalCheck> {
    check_goals(authored, universe, &Goal::ALL)
}

fn check_goals(authored: &Authored, universe: &Universe, goals: &[Goal]) -> Vec<GoalCheck> {
    check_goals_in(&crate::prove::Context::new(authored, universe), goals)
}

/// Check these goals over a system already compiled
#[must_use]
pub fn check_goals_in(context: &crate::prove::Context<'_>, goals: &[Goal]) -> Vec<GoalCheck> {
    let (authored, universe, analysis) = (context.authored, context.universe, &context.base);
    let decisions = decisions(context, analysis);
    let mut checks = Vec::new();
    for &goal in goals {
        checks.extend(judge(context, authored, universe, analysis, &decisions, goal));
    }
    checks
}

fn judge(
    context: &Context<'_>,
    authored: &Authored,
    universe: &Universe,
    analysis: &Analysis,
    decisions: &[Decision],
    goal: Goal,
) -> Vec<GoalCheck> {
    use rayon::prelude::*;
    let margin = &authored.margin;
    let hcp = goal.hcp();

    // Wow hands will get their own treatment: leave out any pair with one.
    let wow = vocabulary::wow().set(universe);
    // Each decision is judged apart, in parallel, and kept in order.
    let judged: Vec<Vec<GoalCheck>> = decisions.par_iter().map(|decision| {
        let mut checks = Vec::new();
        let partner_hands = decision.partner.minus(&wow);
        if partner_hands.is_empty() {
            return checks;
        }
        let partner = Side::of(&partner_hands, universe);
        let knowledge = analysis.knowledge_at(&decision.known_at);
        let mut report = |verdict, hands: Vec<(&HandState, String)>| {
            if let Some((_, example)) = hands.iter().min_by_key(|(hand, _)| oddness(hand)) {
                checks.push(GoalCheck {
                    goal,
                    auction: decision.auction.clone(),
                    call: decision.call,
                    implicit: decision.implicit,
                    verdict,
                    states: hands.len(),
                    example: example.clone(),
                });
            }
        };
        // Hands that can't sit opposite partner's never meet them, so skip them.
        let own_hands = decision.hands.minus(&wow);
        let hands: Vec<&HandState> = universe.iter(&own_hands).filter(|hand| partner.can_face(hand)).collect();

        let node = context.node_of(&decision.auction, decision.call);
        let forced = game_forced(authored, context, &decision.auction);
        let forcing = node.and_then(|node| node.forcing()).is_some()
            || forced
            || never_passed(context, &decision.auction, decision.call);
        let made = match decision.call {
            Call::Bid(bid) => Some(bid),
            Call::Pass => contract(&decision.auction),
            _ => None,
        };
        let ends = decision.call == Call::Pass && pass_ends(&decision.auction);
        let stopped = contract(&decision.auction);

        // Hands proving the goal must bid it or force.
        let unbid: Vec<_> = hands
            .iter()
            .filter(|_| !forcing)
            .filter_map(|hand| {
                let why = match goal {
                    Goal::MajorGame => {
                        let proven = partner.proven(hand, hcp, goal.fit());
                        let suit = proven.first()?;
                        // A slam (6NT, say) is above the game it proves.
                        let in_game = |suit: Suit| {
                            made.is_some_and(|bid| {
                                bid.level.get() >= 6 || (bid.strain.suit() == Some(suit) && bid.level.get() >= goal.level())
                            })
                        };
                        (!proven.iter().any(|suit| in_game(*suit)))
                            .then(|| format!("{hand} proves {suit} game opposite every hand partner holds"))?
                    }
                    Goal::NotrumpGame => (partner.proves_notrump(hand, hcp) && !reaches_game(made))
                        .then(|| format!("{hand} proves notrump game opposite every hand partner holds"))?,
                    Goal::AnyGame => (hand.points() + partner.min_hcp >= hcp && !reaches_game(made))
                        .then(|| format!("{hand} proves {hcp} TP opposite every hand partner holds"))?,
                };
                Some((*hand, why))
            })
            .collect();
        report(Verdict::NotBid, unbid);

        // Hands bidding game where it's ruled out must stop in a part score:
        // ruled out under this position's bar (24, 22 after a splinter, ...).
        let lowest = knowledge.map_or(hcp, |knowledge| {
            let view = AuctionView::new(&decision.known_at, universe, knowledge).with_history(context.history(&decision.known_at));
            authored.game_bar(&view).lowest()
        });
        if let Call::Bid(bid) = decision.call {
            let hcp = lowest;
            let natural = naturally(context, universe, decision).minus(&wow);
            let hands: Vec<&HandState> = universe.iter(&natural).filter(|hand| partner.can_face(hand)).collect();
            let ruled_out: Vec<_> = match goal {
                Goal::MajorGame => match bid.strain.suit().filter(|suit| MAJORS.contains(suit)) {
                    Some(suit) if bid.level.get() >= goal.level() => hands
                        .iter()
                        .filter(|hand| partner.allows_in(&[suit], hand, hcp, goal.fit()).is_none())
                        .map(|hand| (*hand, format!("{hand} can't reach {hcp} TP with a {suit} fit")))
                        .collect(),
                    _ => Vec::new(),
                },
                Goal::NotrumpGame if bid.strain == Strain::Notrump && bid.level.get() == goal.level() => hands
                    .iter()
                    .filter(|hand| hand.points() + partner.max_hcp < hcp)
                    .map(|hand| (*hand, format!("{hand} can't reach {hcp} TP")))
                    .collect(),
                _ => Vec::new(),
            };
            report(Verdict::RuledOut, ruled_out);
        }

        // Where the auction stops: game proven, ruled out, or missed.
        if ends {
            match goal {
                Goal::MajorGame => match stopped {
                    Some(bid) if is_game(bid) => {
                        if let Some(suit) = bid.strain.suit().filter(|suit| MAJORS.contains(suit)) {
                            let short: Vec<_> = hands
                                .iter()
                                .filter(|hand| partner.allows_in(&[suit], hand, hcp, goal.fit()).is_none())
                                .map(|hand| (*hand, format!("{hand} can't reach {hcp} TP with a {suit} fit")))
                                .collect();
                            report_game(&mut report, short, &hands, &partner_hands, universe);
                        }
                    }
                    _ => {
                        let room = passing_room(margin, context, universe, &decision.known_at, knowledge);
                        // Many hands share an example partner: find each once.
                        let mut examples = std::collections::HashMap::new();
                        let missed: Vec<_> = hands
                            .iter()
                            .filter_map(|hand| {
                                let (suit, partner_hcp, length) = partner.allows(hand, hcp + room, goal.fit())?;
                                let other = (*examples
                                    .entry((suit, partner_hcp, length))
                                    .or_insert_with(|| partner_with(&partner_hands, universe, suit, partner_hcp, length)))?;
                                Some((
                                    *hand,
                                    format!(
                                        "{hand} opposite {other}: {} TP, {} {suit}",
                                        hand.points() + other.points(),
                                        hand.len(suit) + other.len(suit)
                                    ),
                                ))
                            })
                            .collect();
                        report(Verdict::Missed, missed);
                    }
                },
                Goal::NotrumpGame => match stopped {
                    Some(bid) if bid.strain == Strain::Notrump && bid.level.get() == goal.level() => {
                        let unsafe_: Vec<_> = hands
                            .iter()
                            .filter(|hand| partner.allows_notrump(hand, hcp).is_none())
                            .map(|hand| {
                                let why = if balanced(hand) { "no partner hand covers the majors with it at 25 TP" } else { "not balanced" };
                                (*hand, format!("{hand}: {why}"))
                            })
                            .collect();
                        report_game(&mut report, unsafe_, &hands, &partner_hands, universe);
                        let fitting: Vec<_> = hands
                            .iter()
                            .filter_map(|hand| {
                                let (suit, _, length) = partner.allows_in(&MAJORS, hand, 0, goal.fit())?;
                                Some((*hand, format!("{hand} opposite {length} {suit}")))
                            })
                            .collect();
                        report(Verdict::NotrumpWithMajorFit, fitting);
                        let uncovered: Vec<_> = hands
                            .iter()
                            .filter(|hand| partner.covers.iter().any(|cover| !Cover::of(hand).with(*cover)))
                            .map(|hand| (*hand, format!("{hand}: partner may not cover a major")))
                            .collect();
                        report(Verdict::NotrumpUncovered, uncovered);
                    }
                    bid if !reaches_game(bid) => {
                        let room = passing_room(margin, context, universe, &decision.known_at, knowledge);
                        // Many hands share an example partner: find each once.
                        let mut examples = std::collections::HashMap::new();
                        let missed: Vec<_> = hands
                            .iter()
                            .filter_map(|hand| {
                                let (cover, partner_hcp) = partner.allows_notrump(hand, hcp + room)?;
                                let other = (*examples
                                    .entry((cover, partner_hcp))
                                    .or_insert_with(|| partner_covering(&partner_hands, universe, cover, partner_hcp)))?;
                                Some((*hand, format!("{hand} opposite {other}: {} TP, both balanced, majors covered", hand.points() + other.points())))
                            })
                            .collect();
                        report(Verdict::Missed, missed);
                    }
                    _ => {}
                },
                Goal::AnyGame => {
                    if forced && !honours_the_force(stopped) && !defending_doubled(&decision.auction) {
                        let dropped = hands.iter().map(|hand| (*hand, format!("{hand} passes"))).collect();
                        report(Verdict::ForceDropped, dropped);
                    }
                    // 25+ between the hands must end in 4M or 3NT: minor games come later.
                    let major_or_notrump = stopped.is_some_and(|bid| {
                        (bid.strain == Strain::Notrump && bid.level.get() >= 3)
                            || (bid.strain.suit().is_some_and(|suit| MAJORS.contains(&suit)) && bid.level.get() >= 4)
                    });
                    if !major_or_notrump {
                        let room = passing_room(margin, context, universe, &decision.known_at, knowledge);
                        let missed: Vec<_> = hands
                            .iter()
                            .filter(|hand| hand.points() + partner.max_hcp >= hcp + room)
                            .map(|hand| (*hand, format!("{hand} opposite up to {} TP", partner.max_hcp)))
                            .collect();
                        report(Verdict::Missed, missed);
                        let clear: Vec<_> = hands
                            .iter()
                            .filter(|hand| hand.points() + partner.max_hcp > hcp + room)
                            .map(|hand| (*hand, format!("{hand} opposite up to {} TP", partner.max_hcp)))
                            .collect();
                        report(Verdict::ClearMiss, clear);
                    }
                }
            }
        }

        // While game is live, a bid below game should do something about an open major fit.
        if goal == Goal::MajorGame
            && !decision.implicit
            && let Call::Bid(bid) = decision.call
            && !is_game(bid)
            && !stopped.is_some_and(is_game)
        {
            let shown = decision.hands.minus(&wow);
            let moved = fit_move(&decision.shown_before.minus(&wow), &shown, &partner_hands, universe);
            let live = universe.iter(&shown).map(|state| state.points()).max().unwrap_or(0) + partner.max_hcp >= hcp;
            if live && !moved.open_before.is_empty() && !moved.moves() {
                let open: Vec<String> = moved.open_before.iter().map(ToString::to_string).collect();
                let idle = hands.iter().map(|hand| (*hand, format!("{hand}: {} fit open", open.join(" and ")))).collect();
                report(Verdict::Unexplored, idle);
            }
        }

        // An invitation needs game to be possible.
        let invites = node.and_then(|node| node.toward()) == Some((Toward::Invites, goal));
        if invites {
            let ruled_out: Vec<_> = match goal {
                Goal::MajorGame => {
                    let suits: Vec<Suit> = match made.and_then(|bid| bid.strain.suit()) {
                        Some(suit) if MAJORS.contains(&suit) => vec![suit],
                        _ => MAJORS.to_vec(),
                    };
                    hands
                        .iter()
                        .filter(|hand| partner.allows_in(&suits, hand, hcp, goal.fit()).is_none())
                        .map(|hand| (*hand, format!("{hand} invites, but can't reach {hcp} TP with a fit")))
                        .collect()
                }
                Goal::NotrumpGame | Goal::AnyGame => hands
                    .iter()
                    .filter(|hand| hand.points() + partner.max_hcp < hcp)
                    .map(|hand| (*hand, format!("{hand} invites, but can't reach {hcp} TP")))
                    .collect(),
            };
            report(Verdict::RuledOut, ruled_out);
        }
        checks
    }).collect();
    judged.into_iter().flatten().collect()
}

/// Report a game the auction stopped in: reached, or bad for these hands
fn report_game(
    report: &mut impl FnMut(Verdict, Vec<(&HandState, String)>),
    short: Vec<(&HandState, String)>,
    hands: &[&HandState],
    partner_hands: &StateSet,
    universe: &Universe,
) {
    if short.is_empty() {
        let bidder = universe.iter(partner_hands).min_by_key(|state| oddness(state));
        let reached = hands
            .iter()
            .map(|hand| (*hand, format!("{hand} opposite {}", bidder.map(ToString::to_string).unwrap_or_default())))
            .collect();
        report(Verdict::Reached, reached);
    } else {
        report(Verdict::BadGame, short);
    }
}

/// The wider margin for passing at this point, if the system allows one
fn passing_room(
    margin: &crate::system::goal::Margin,
    context: &Context<'_>,
    universe: &Universe,
    known_at: &[Call],
    knowledge: Option<&[StateSet; 4]>,
) -> u8 {
    knowledge.map_or(0, |knowledge| {
        let history = context.history(known_at);
        let view = AuctionView::new(known_at, universe, knowledge).with_history(history);
        margin.for_passing(&view)
    })
}
