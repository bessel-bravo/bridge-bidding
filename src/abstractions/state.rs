//! The hidden base: every distinguishable hand, and sets of them.
//!
//! Rules never read this directly.  It's the ground truth the checker
//! enumerates, which turns "is this consistent?" into exact set arithmetic.
//! An abstraction can only see what a [`HandState`] records, so one needing
//! more (controls, say) means widening this type, as stoppers did.

use super::private::{ShapeClass, WrongCardCount, sorted_pattern};
use contract_bridge::eval::{self, HandEvaluator, SimpleEvaluator};
use contract_bridge::{Hand, Holding, Rank, Suit};
use core::fmt;
use crate::system::ORIGIN_SEPARATOR;

/// Most honors a hand can hold: AKQ in each suit plus a jack
pub const MAX_HCP: u8 = 37;

/// Most total points a hand can hold: as many as HCP, since the hands near
/// the most HCP are too flat to upgrade past it (checked by the universe's tests)
pub const MAX_POINTS: u8 = MAX_HCP;

/// The suits whose stoppers a state records
///
/// All four (minors added 2026-12-30): 81,488 base states, not 52,072, at
/// no measurable compile time.
pub const STOPPER_SUITS: [Suit; 4] = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs];

/// Whether a holding stops the suit on its own: A, Kx or Qxx
///
/// Recorded only for 1-3 cards: four or more cover the suit by length (Jxxx
/// included), which [`HandState::stops`] counts without a bit.
fn honour_stopper(holding: Holding) -> bool {
    let length = holding.len();
    holding.contains(Rank::A)
        || (holding.contains(Rank::K) && length >= 2)
        || (holding.contains(Rank::Q) && length >= 3)
}

/// Where a suit stands for the upgrade: the longest (5+ counts its
/// honours), the second longest (4+), or another
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Longest,
    Second,
    Other,
}

/// Each suit's [`Role`], in [`Suit::ASC`] order: ties go to the
/// higher-ranking suit, as bidding order would
fn roles(lengths: [u8; 4]) -> [Role; 4] {
    let mut order: Vec<usize> = (0..4).rev().collect();
    // Stable: equal lengths keep spades first.
    order.sort_by_key(|&suit| core::cmp::Reverse(lengths[suit]));
    let mut roles = [Role::Other; 4];
    roles[order[0]] = Role::Longest;
    roles[order[1]] = Role::Second;
    roles
}

/// One suit's part of the upgrade, in half points: shortness and length,
/// and the honours of the two longest suits
///
/// Honours are bits: ace 1, king 2, queen 4.  Never negative: a singleton
/// ace or king takes back exactly the singleton's half point.
fn suit_halves(length: u8, honours: u8, role: Role) -> u8 {
    let (ace, king, queen) = (honours & 1 != 0, honours & 2 != 0, honours & 4 != 0);
    let mut halves: i8 = match length {
        0 => 3,
        1 | 9.. => 1,
        _ => 0,
    };
    if length == 1 && (ace || king) {
        halves -= 1;
    }
    match role {
        Role::Longest if length >= 5 => halves += i8::from(ace) + i8::from(king) + i8::from(ace && king && queen),
        Role::Second if length >= 4 => halves += i8::from(ace) + i8::from(ace && king && queen),
        _ => {}
    }
    debug_assert!(halves >= 0, "a suit never takes points off");
    halves.unsigned_abs()
}

/// The most the upgrade counts
pub const MAX_UPGRADE: u8 = 3;

/// The most the upgrade counts, in half points
const MAX_HALVES: u8 = 2 * MAX_UPGRADE;

/// Half points to the upgrade: capped at 3, then rounded down
const fn upgrade_of(halves: u8) -> u8 {
    let capped = if halves > MAX_HALVES { MAX_HALVES } else { halves };
    capped / 2
}

/// Which universe a set of states lives in: the base, or the base refined
/// by honours for slam bidding
///
/// The base serves the whole tree.  The slam layer adds each suit's ace
/// and king and each major's queen, for the few positions where slam
/// bidding reads them (key cards, controls, cue bids): positions are
/// compiled and checked in the layer they need, and sets move between
/// layers exactly ([`Universe::convert`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, serde::Serialize, serde::Deserialize)]
pub enum Layer {
    /// HCP, lengths and short-suit stoppers
    #[default]
    Base,
    /// The base, and each suit's ace and king and each major's queen: key
    /// cards for either major, controls (A=2, K=1), and first- and
    /// second-round control (with the lengths)
    Slam,
}

/// Each suit's ace and king, and each major's queen, a bit per suit in
/// [`Suit::ASC`] order, or unknown outside the slam layer
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct Controls {
    aces: u8,
    kings: u8,
    /// The majors' queens only
    queens: u8,
}

impl Controls {
    /// Not recorded: the base's states
    pub const UNKNOWN: Self = Self { aces: u8::MAX, kings: u8::MAX, queens: u8::MAX };
    /// The suits whose queen is recorded: the majors
    const QUEEN_SUITS: u8 = 1 << Suit::Hearts as u8 | 1 << Suit::Spades as u8;

    fn of(hand: Hand) -> Self {
        let bits = |rank| Suit::ASC.iter().filter(|&&suit| hand[suit].contains(rank)).fold(0, |bits, &suit| bits | 1 << suit as u8);
        Self { aces: bits(Rank::A), kings: bits(Rank::K), queens: bits(Rank::Q) & Self::QUEEN_SUITS }
    }

    /// Whether these are recorded: a slam layer state, or a real hand
    #[must_use]
    pub const fn known(self) -> bool {
        self.aces != u8::MAX
    }

    /// Controls: two an ace, one a king
    #[must_use]
    pub const fn count(self) -> u8 {
        #[allow(clippy::cast_possible_truncation, reason = "at most four of each")]
        let count = 2 * self.aces.count_ones() as u8 + self.kings.count_ones() as u8;
        count
    }

    /// Whether the suit's ace is held
    #[must_use]
    pub const fn ace(self, suit: Suit) -> bool {
        self.aces >> suit as u8 & 1 == 1
    }

    /// Whether the suit's king is held
    #[must_use]
    pub const fn king(self, suit: Suit) -> bool {
        self.kings >> suit as u8 & 1 == 1
    }

    /// Whether a major's queen is held (never a minor's: not recorded)
    #[must_use]
    pub const fn queen(self, suit: Suit) -> bool {
        self.queens >> suit as u8 & 1 == 1
    }

    /// How many aces
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "at most four")]
    pub const fn ace_count(self) -> u8 {
        self.aces.count_ones() as u8
    }
}

/// How well a hand controls a suit (agreed 2026-12-12): the first round
/// with the ace or a void, the second with the king or a singleton
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SuitControl {
    /// Neither
    None,
    /// The king or a singleton, without the ace or a void
    Second,
    /// The ace or a void
    First,
}

/// A hand reduced to its HCP, its upgrade to total points, exact suit
/// lengths, and short-suit stoppers, and in the slam layer its key cards
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct HandState {
    /// High card points: shown, but bids read [`points`](Self::points)
    pub hcp: u8,
    /// Suit lengths in [`Suit::ASC`] order
    lengths: [u8; 4],
    /// Bit per suit ([`Suit::ASC`] order): an honour stopper in a short
    /// holding of one of the [`STOPPER_SUITS`]
    stoppers: u8,
    /// What shape and long-suit honours add to the HCP, 0-3: see
    /// [`points`](Self::points)
    upgrade: u8,
    /// Each suit's ace and king and each major's queen, unknown in the base
    /// (last, so the base sorts as before)
    controls: Controls,
}

impl HandState {
    /// Reduce a hand to its state
    ///
    /// # Errors
    ///
    /// When the hand does not hold exactly 13 cards.
    pub fn of(hand: Hand) -> Result<Self, WrongCardCount> {
        if hand.len() != 13 {
            return Err(WrongCardCount(hand.len()));
        }

        // A suit of a 13-card hand holds at most 13 cards, so the cast is safe.
        #[allow(clippy::cast_possible_truncation)]
        let lengths = Suit::ASC.map(|suit| hand[suit].len() as u8);
        let hcp = SimpleEvaluator(eval::hcp::<u8>).eval(hand);
        let stoppers = STOPPER_SUITS
            .iter()
            .filter(|&&suit| (1..=3).contains(&hand[suit].len()) && honour_stopper(hand[suit]))
            .fold(0, |bits, &suit| bits | 1 << suit as u8);
        let roles = roles(lengths);
        let halves: u8 = Suit::ASC
            .iter()
            .map(|&suit| {
                let holding = hand[suit];
                let honours = [Rank::A, Rank::K, Rank::Q]
                    .iter()
                    .enumerate()
                    .filter(|(_, rank)| holding.contains(**rank))
                    .fold(0, |bits, (bit, _)| bits | 1 << bit);
                suit_halves(lengths[suit as usize], honours, roles[suit as usize])
            })
            .sum();
        Ok(Self { hcp, lengths, stoppers, upgrade: upgrade_of(halves), controls: Controls::of(hand) })
    }

    /// Total points: HCP and the upgrade, which every bid reads
    ///
    /// The upgrade counts half points: +0.5 a singleton, +1.5 a void, +0.5 a
    /// suit of 9+; in the longest suit (5+) +0.5 for the ace, +0.5 for the
    /// king and +0.5 more for AKQ; in the second longest (4+) +0.5 for the
    /// ace and +0.5 more for AKQ (ties go to the higher-ranking suit); a
    /// singleton ace or king -0.5.  Capped at 3, then rounded down.
    #[must_use]
    pub const fn points(&self) -> u8 {
        self.hcp + self.upgrade
    }

    /// What total points add to the HCP, 0-3
    #[must_use]
    pub const fn upgrade(&self) -> u8 {
        self.upgrade
    }

    /// The same hand in the base layer: honours forgotten
    #[must_use]
    pub const fn base(&self) -> Self {
        Self { controls: Controls::UNKNOWN, ..*self }
    }

    /// The same hand as a layer records it
    #[must_use]
    pub const fn in_layer(&self, layer: Layer) -> Self {
        match layer {
            Layer::Base => self.base(),
            Layer::Slam => *self,
        }
    }

    /// Each suit's ace and king, if recorded
    #[must_use]
    pub const fn controls(&self) -> Option<Controls> {
        if self.controls.known() { Some(self.controls) } else { None }
    }

    /// Controls (A=2, K=1), if recorded
    #[must_use]
    pub const fn control_count(&self) -> Option<u8> {
        if self.controls.known() { Some(self.controls.count()) } else { None }
    }

    /// How well this hand controls a suit, if recorded: first round with
    /// the ace or a void, second with the king or a singleton
    #[must_use]
    pub const fn suit_control(&self, suit: Suit) -> Option<SuitControl> {
        if !self.controls.known() {
            return None;
        }
        let length = self.len(suit);
        Some(if length == 0 || self.controls.ace(suit) {
            SuitControl::First
        } else if length == 1 || self.controls.king(suit) {
            SuitControl::Second
        } else {
            SuitControl::None
        })
    }

    /// Key cards for a major as trumps: the four aces and its king, if recorded
    #[must_use]
    pub fn key_cards(&self, trumps: Suit) -> Option<u8> {
        let controls = self.controls()?;
        Some(controls.ace_count() + u8::from(controls.king(trumps)))
    }

    /// Whether this hand holds a major's queen, if recorded
    #[must_use]
    pub fn holds_queen(&self, trumps: Suit) -> Option<bool> {
        let controls = self.controls()?;
        (Controls::QUEEN_SUITS >> trumps as u8 & 1 == 1).then_some(controls.queen(trumps))
    }

    /// How many aces, if recorded
    #[must_use]
    pub fn aces(&self) -> Option<u8> {
        self.controls().map(Controls::ace_count)
    }

    /// Whether this hand covers the suit: an A, Kx or Qxx, or 4+ cards
    ///
    /// Only the [`STOPPER_SUITS`] record honours: in the others, only length counts.
    #[must_use]
    pub const fn stops(&self, suit: Suit) -> bool {
        self.lengths[suit as usize] >= 4 || self.stoppers >> suit as u8 & 1 == 1
    }

    /// Length of a suit
    #[must_use]
    pub const fn len(&self, suit: Suit) -> u8 {
        self.lengths[suit as usize]
    }

    /// Suit lengths sorted longest first
    #[must_use]
    pub fn pattern(&self) -> [u8; 4] {
        sorted_pattern(self.lengths)
    }

    /// Broad shape category
    #[must_use]
    pub fn shape(&self) -> ShapeClass {
        ShapeClass::of(self.pattern())
    }
}

impl fmt::Display for HandState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [s, h, d, c] = Suit::DESC.map(|suit| self.len(suit));
        write!(f, "{} TP ({} HCP) {s}={h}={d}={c}", self.points(), self.hcp)?;
        for suit in Suit::DESC {
            if self.stoppers >> suit as u8 & 1 == 1 {
                write!(f, " {suit}stop")?;
            }
        }
        if let Some(controls) = self.controls() {
            write!(f, " {}c", controls.count())?;
            for suit in Suit::DESC {
                for (held, rank) in [(controls.ace(suit), "A"), (controls.king(suit), "K"), (controls.queen(suit), "Q")] {
                    if held {
                        write!(f, " {rank}{suit}")?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// One suit's possible holdings of a given length: (HCP, stopper bit,
/// upgrade half points, ace, king, queen), deduplicated
///
/// A suit has 4 honors (A, K, Q, J as bits 0-3) and 9 other cards, which
/// bounds how few honors a long suit can hold.  The stopper bit is set only
/// when `stoppers` and 1-3 cards.
fn suit_holdings(length: u8, stoppers: bool, role: Role) -> Vec<(u8, bool, u8, bool, bool, bool)> {
    let length_usize = usize::from(length);
    let mut holdings: Vec<(u8, bool, u8, bool, bool, bool)> = (0u8..16)
        .filter(|honors| {
            let count = honors.count_ones() as usize;
            count <= length_usize && length_usize - count <= 9
        })
        .map(|honors| {
            let points = [4, 3, 2, 1].iter().enumerate().filter(|(bit, _)| honors >> bit & 1 == 1).map(|(_, points)| points).sum();
            let stopped = honors & 1 == 1 || (honors & 2 == 2 && length >= 2) || (honors & 4 == 4 && length >= 3);
            let stop = stoppers && (1..=3).contains(&length) && stopped;
            let halves = suit_halves(length, honors & 7, role);
            (points, stop, halves, honors & 1 == 1, honors & 2 == 2, honors & 4 == 4)
        })
        .collect();
    holdings.sort_unstable();
    holdings.dedup();
    holdings
}

/// A total points range, and a length range per suit in [`Suit::ASC`] order
pub type Ranges = ((u8, u8), [(u8, u8); 4]);

/// Every [`HandState`] an actual hand can have, in sorted order
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Universe {
    states: Vec<HandState>,
    /// Which layer these states are
    layer: Layer,
    /// For the slam layer: each state's base state, by index
    base_of: std::sync::Arc<Vec<u32>>,
    /// For the slam layer: where each base state's refinements begin, by
    /// base index, then the layer's length
    base_start: std::sync::Arc<Vec<u32>>,
    /// For the base: its slam layer, built the first time it's needed
    slam: SlamLayer,
    class_sets: ClassSets,
    /// `hcp_at_most[h]`: the states with at most h HCP
    hcp_at_most: std::sync::Arc<Vec<StateSet>>,
    /// `points_at_most[p]`: the states with at most p total points
    points_at_most: std::sync::Arc<Vec<StateSet>>,
    /// `length_at_most[suit][n]`: the states with at most n cards in the suit
    length_at_most: std::sync::Arc<[Vec<StateSet>; 4]>,
    /// In the slam layer: the states holding each ace, then each king, then
    /// each major's queen (by suit, [`Suit::ASC`] order)
    honour_sets: std::sync::Arc<Option<Vec<StateSet>>>,
    /// In the slam layer: the states with exactly n aces
    ace_counts: std::sync::Arc<Option<[StateSet; 5]>>,
    /// Each state's values, for reading a set's ranges off its states
    values: std::sync::Arc<Vec<Values>>,
}

/// The ranges of a set of states' values, and the honours (in the order of
/// [`Universe::honour_sets`]) every state holds and some state holds
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Values {
    hcp: (u8, u8),
    points: (u8, u8),
    lengths: [(u8, u8); 4],
    aces: (u8, u8),
    every: u16,
    some: u16,
}

impl Values {

    fn merge(&mut self, other: &Self) {
        let widen = |a: &mut (u8, u8), b: (u8, u8)| *a = (a.0.min(b.0), a.1.max(b.1));
        widen(&mut self.hcp, other.hcp);
        widen(&mut self.points, other.points);
        for (a, b) in self.lengths.iter_mut().zip(other.lengths) {
            widen(a, b);
        }
        widen(&mut self.aces, other.aces);
        self.every &= other.every;
        self.some |= other.some;
    }
}

/// The states in each class of each abstraction, worked out once per
/// abstraction name and shared by clones of the universe
#[derive(Default, Clone)]
struct ClassSets(
    std::sync::Arc<std::sync::RwLock<std::collections::HashMap<String, std::sync::Arc<Vec<StateSet>>>>>,
    /// The union of some classes, by the abstraction's key and the classes
    std::sync::Arc<std::sync::RwLock<ClassUnions>>,
);

/// Unions of classes, by the abstraction's key and the classes
type ClassUnions = std::collections::HashMap<(String, Vec<usize>), std::sync::Arc<StateSet>>;

impl core::fmt::Debug for ClassSets {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("ClassSets")
    }
}

/// A cache: every universe holds the same states, so caches never differ
impl PartialEq for ClassSets {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for ClassSets {}

/// The slam layer, built on first use and shared by clones
#[derive(Default, Clone)]
struct SlamLayer(std::sync::Arc<std::sync::OnceLock<Universe>>);

impl core::fmt::Debug for SlamLayer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("SlamLayer")
    }
}

/// A cache: every base builds the same layer
impl PartialEq for SlamLayer {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for SlamLayer {}

/// Every 13-card split of lengths, in [`Suit::ASC`] order
fn all_lengths() -> impl Iterator<Item = [u8; 4]> {
    (0..=13u8).flat_map(|clubs| {
        (0..=13 - clubs).flat_map(move |diamonds| {
            (0..=13 - clubs - diamonds).map(move |hearts| [clubs, diamonds, hearts, 13 - clubs - diamonds - hearts])
        })
    })
}

impl Default for Universe {
    fn default() -> Self {
        Self::new()
    }
}

impl Universe {
    /// Enumerate every reachable state
    #[must_use]
    pub fn new() -> Self {
        let mut states = Vec::new();
        for lengths in all_lengths() {
            let roles = roles(lengths);
            // (hcp, stoppers, upgrade half points capped) so far
            let mut partial: Vec<(u8, u8, u8)> = vec![(0, 0, 0)];
            for suit in Suit::ASC {
                let mut holdings: Vec<(u8, bool, u8)> =
                    suit_holdings(lengths[suit as usize], STOPPER_SUITS.contains(&suit), roles[suit as usize])
                        .into_iter()
                        .map(|(points, stop, halves, ..)| (points, stop, halves))
                        .collect();
                holdings.dedup();
                let mut next: Vec<(u8, u8, u8)> = partial
                    .iter()
                    .flat_map(|&(hcp, stoppers, halves)| {
                        holdings.iter().map(move |&(points, stop, more)| {
                            (hcp + points, stoppers | u8::from(stop) << suit as u8, (halves + more).min(MAX_HALVES))
                        })
                    })
                    .collect();
                next.sort_unstable();
                next.dedup();
                partial = next;
            }
            let mut found: Vec<HandState> = partial
                .into_iter()
                .map(|(hcp, stoppers, halves)| HandState { hcp, lengths, stoppers, upgrade: upgrade_of(halves), controls: Controls::UNKNOWN })
                .collect();
            found.sort_unstable();
            found.dedup();
            states.extend(found);
        }
        Self::of_states(states, Layer::Base, Vec::new())
    }

    fn of_states(mut states: Vec<HandState>, layer: Layer, base_of: Vec<u32>) -> Self {
        states.sort_unstable();
        let mut universe = Self {
            states,
            layer,
            base_start: std::sync::Arc::default(),
            base_of: std::sync::Arc::new(base_of),
            slam: SlamLayer::default(),
            class_sets: ClassSets::default(),
            hcp_at_most: std::sync::Arc::default(),
            points_at_most: std::sync::Arc::default(),
            length_at_most: std::sync::Arc::default(),
            honour_sets: std::sync::Arc::new(None),
            ace_counts: std::sync::Arc::new(None),
            values: std::sync::Arc::default(),
        };
        // Each set is its own pass over the states: in parallel, as the
        // slam layer's 1.2 million states make these most of its build.
        use rayon::prelude::*;
        let built = &universe;
        let (hcp_at_most, (points_at_most, length_at_most)) = rayon::join(
            || (0..=40u8).into_par_iter().map(|hcp| built.set_where(|state| state.hcp <= hcp)).collect::<Vec<_>>(),
            || {
                rayon::join(
                    || (0..=MAX_POINTS).into_par_iter().map(|points| built.set_where(|state| state.points() <= points)).collect::<Vec<_>>(),
                    || {
                        let flat: Vec<StateSet> = (0..4 * 14)
                            .into_par_iter()
                            .map(|at| {
                                #[allow(clippy::cast_possible_truncation, reason = "lengths to 13")]
                                let length = (at % 14) as u8;
                                built.set_where(|state| state.len(Suit::ASC[at / 14]) <= length)
                            })
                            .collect();
                        let mut by_suit = flat.chunks(14).map(<[StateSet]>::to_vec);
                        core::array::from_fn::<_, 4, _>(|_| by_suit.next().expect("four suits"))
                    },
                )
            },
        );
        universe.hcp_at_most = std::sync::Arc::new(hcp_at_most);
        universe.points_at_most = std::sync::Arc::new(points_at_most);
        universe.length_at_most = std::sync::Arc::new(length_at_most);
        if layer == Layer::Slam {
            let held = |state: &HandState, bit: usize| {
                let suit = Suit::ASC[bit % 4];
                state.controls().is_some_and(|c| match bit / 4 {
                    0 => c.ace(suit),
                    1 => c.king(suit),
                    _ => c.queen(suit),
                })
            };
            // The minors' queens aren't recorded: no set for them.
            let bits: Vec<usize> = (0..12).filter(|bit| bit / 4 < 2 || Controls::QUEEN_SUITS >> (bit % 4) & 1 == 1).collect();
            let built = &universe;
            let sets = bits.into_par_iter().map(|bit| built.set_where(|state| held(state, bit))).collect();
            #[allow(clippy::cast_possible_truncation, reason = "at most four aces")]
            let counts: Vec<StateSet> = (0..5).into_par_iter().map(|n| built.set_where(|state| state.aces() == Some(n as u8))).collect();
            let mut counts = counts.into_iter();
            let counts = core::array::from_fn(|_| counts.next().expect("five counts"));
            universe.honour_sets = std::sync::Arc::new(Some(sets));
            universe.ace_counts = std::sync::Arc::new(Some(counts));
        }
        let honours: Vec<usize> =
            (0..12).filter(|bit| bit / 4 < 2 || Controls::QUEEN_SUITS >> (bit % 4) & 1 == 1).collect();
        let values: Vec<Values> = universe
            .states
            .par_iter()
            .map(|state| {
                let mask = honours.iter().enumerate().fold(0u16, |mask, (at, &bit)| {
                    let suit = Suit::ASC[bit % 4];
                    let held = state.controls().is_some_and(|c| match bit / 4 {
                        0 => c.ace(suit),
                        1 => c.king(suit),
                        _ => c.queen(suit),
                    });
                    mask | u16::from(held) << at
                });
                let aces = state.aces().unwrap_or(0);
                Values {
                    hcp: (state.hcp, state.hcp),
                    points: (state.points(), state.points()),
                    lengths: state.lengths.map(|length| (length, length)),
                    aces: (aces, aces),
                    every: mask,
                    some: mask,
                }
            })
            .collect();
        universe.values = std::sync::Arc::new(values);
        universe
    }

    /// The values of a few states together, or `None` if there are none
    fn values_of(&self, few: &[u32]) -> Option<Values> {
        let (first, rest) = few.split_first()?;
        let mut found = self.values[*first as usize];
        for &index in rest {
            found.merge(&self.values[index as usize]);
        }
        Some(found)
    }

    /// The fewest and most HCP in a non-empty set: the first and last
    /// states', as states sort by HCP first
    fn hcp_span(&self, hands: &StateSet) -> (u8, u8) {
        let Repr::Dense(dense) = hands.repr() else { unreachable!("dense") };
        let first = dense.iter().position(|&word| word != 0).expect("not empty");
        let last = dense.iter().rposition(|&word| word != 0).expect("not empty");
        let low = first * 64 + dense[first].trailing_zeros() as usize;
        let high = last * 64 + 63 - dense[last].leading_zeros() as usize;
        (self.states[low].hcp, self.states[high].hcp)
    }

    /// Which layer this universe's states are
    #[must_use]
    pub const fn layer_of(&self) -> Layer {
        self.layer
    }

    /// The universe of a layer: this one for the base, or its slam layer,
    /// built the first time
    ///
    /// # Panics
    ///
    /// Asked of the slam layer for anything but itself.
    #[must_use]
    pub fn layer(&self, layer: Layer) -> &Self {
        if layer == self.layer {
            return self;
        }
        assert_eq!(self.layer, Layer::Base, "layers are reached from the base");
        match layer {
            Layer::Base => self,
            // Built in parallel, on a thread and pool of its own, the caller
            // just joining it.  The caller may be a worker of the global
            // pool: waiting inside rayon it would take other work, which can
            // ask for this layer again and wait on itself; and the global
            // pool's other workers may be blocked here.
            Layer::Slam => self.slam.0.get_or_init(|| {
                std::thread::scope(|scope| {
                    scope
                        .spawn(|| {
                            let pool = rayon::ThreadPoolBuilder::new().build().expect("a thread pool for the slam layer");
                            pool.install(|| self.build_slam())
                        })
                        .join()
                        .expect("building the slam layer doesn't panic")
                })
            }),
        }
    }

    /// Every slam state: each base state with every holding of the four
    /// aces and kings and the majors' queens
    fn build_slam(&self) -> Self {
        use rayon::prelude::*;
        // Each suit-length pattern's states are built on their own, in parallel.
        let patterns: Vec<[u8; 4]> = all_lengths().collect();
        let mut states: Vec<HandState> = patterns.into_par_iter().flat_map_iter(|lengths| {
            let roles = roles(lengths);
            // (hcp, stoppers, upgrade half points capped, aces, kings, queens) so far
            let mut partial: Vec<(u8, u8, u8, u8, u8, u8)> = vec![(0, 0, 0, 0, 0, 0)];
            for suit in Suit::ASC {
                let holdings = suit_holdings(lengths[suit as usize], STOPPER_SUITS.contains(&suit), roles[suit as usize]);
                let bit = 1 << suit as u8;
                let queen_bit = bit & Controls::QUEEN_SUITS;
                let mut next: Vec<(u8, u8, u8, u8, u8, u8)> = partial
                    .iter()
                    .flat_map(|&(hcp, stoppers, halves, aces, kings, queens)| {
                        holdings.iter().map(move |&(points, stop, more, ace, king, queen)| {
                            (
                                hcp + points,
                                stoppers | u8::from(stop) << suit as u8,
                                (halves + more).min(MAX_HALVES),
                                if ace { aces | bit } else { aces },
                                if king { kings | bit } else { kings },
                                if queen { queens | queen_bit } else { queens },
                            )
                        })
                    })
                    .collect();
                next.sort_unstable();
                next.dedup();
                partial = next;
            }
            partial.into_iter().map(move |(hcp, stoppers, halves, aces, kings, queens)| HandState {
                hcp,
                lengths,
                stoppers,
                upgrade: upgrade_of(halves),
                controls: Controls { aces, kings, queens },
            })
        }).collect();
        states.par_sort_unstable();
        states.dedup();
        #[allow(clippy::cast_possible_truncation, reason = "the base has fewer than 2^32 states")]
        let base_of =
            states.par_iter().map(|state| self.index(&state.base()).expect("every slam state refines a base one") as u32).collect();
        let mut layer = Self::of_states(states, Layer::Slam, base_of);
        let mut base_start = vec![0u32; self.len() + 1];
        for &base in layer.base_of.iter() {
            base_start[base as usize + 1] += 1;
        }
        for base in 0..self.len() {
            base_start[base + 1] += base_start[base];
        }
        layer.base_start = std::sync::Arc::new(base_start);
        layer
    }

    /// A base set in a slam layer: every state of its hands there
    #[must_use]
    pub fn lift(&self, set: &StateSet, to: Layer) -> StateSet {
        let layer = self.layer(to);
        // A base state's refinements are contiguous: the layer sorts by the base first.
        let refined = |base: usize| layer.base_start[base]..layer.base_start[base + 1];
        if set.is_sparse() {
            let few = set.indices().flat_map(refined).collect();
            return StateSet::from_sorted(layer.words(), few).expanded();
        }
        let mut words = vec![0u64; layer.len().div_ceil(64)];
        for index in set.indices().flat_map(refined) {
            words[index as usize / 64] |= 1 << (index % 64);
        }
        StateSet::from_words(words)
    }

    /// A slam layer's set in the base: the base states of its hands
    #[must_use]
    pub fn project(&self, set: &StateSet, from: Layer) -> StateSet {
        let layer = self.layer(from);
        if set.is_sparse() {
            let mut few: Vec<u32> = set.indices().map(|index| layer.base_of[index]).collect();
            few.dedup();
            return StateSet::from_sorted(self.words(), few).expanded();
        }
        let Repr::Dense(dense) = set.repr() else { unreachable!("not sparse") };
        let mut words = vec![0u64; self.len().div_ceil(64)];
        // A base state is in once any of its refinements is: skip the rest.
        let mut from = 0;
        while let Some(index) = next_member(dense, from) {
            let base = layer.base_of[index] as usize;
            words[base / 64] |= 1 << (base % 64);
            from = layer.base_start[base + 1] as usize;
        }
        StateSet::from_words(words)
    }

    /// A set moved from one layer to another, both reached from this base
    #[must_use]
    pub fn convert(&self, set: &StateSet, from: Layer, to: Layer) -> StateSet {
        if from == to {
            return set.clone();
        }
        match (from, to) {
            (Layer::Base, _) => self.lift(set, to),
            (_, Layer::Base) => self.project(set, from),
            _ => self.lift(&self.project(set, from), to),
        }
    }

    /// The states in each class of an abstraction, cached by its name and
    /// class names: abstractions are rebuilt for each predicate, but a name
    /// always means the same partition
    #[must_use]
    pub fn class_sets(&self, abstraction: &crate::abstractions::abstraction::Abstraction) -> std::sync::Arc<Vec<StateSet>> {
        let key = class_key(abstraction);
        if let Some(sets) = self.class_sets.0.read().expect("the cache lock is never poisoned").get(&key) {
            return sets.clone();
        }
        let mut words = vec![vec![0u64; self.len().div_ceil(64)]; abstraction.classes.len()];
        for (index, state) in self.states.iter().enumerate() {
            if let Some(class) = abstraction.classify(state) {
                words[class][index / 64] |= 1 << (index % 64);
            }
        }
        let sets: std::sync::Arc<Vec<StateSet>> = std::sync::Arc::new(words.into_iter().map(StateSet::from_words).collect());
        self.class_sets.0.write().expect("the cache lock is never poisoned").insert(key, sets.clone());
        sets
    }

    /// The states in any of some classes of an abstraction, cached like
    /// [`class_sets`](Self::class_sets)
    #[must_use]
    pub fn class_union(&self, abstraction: &crate::abstractions::abstraction::Abstraction, classes: &[usize]) -> std::sync::Arc<StateSet> {
        let key = (class_key(abstraction), classes.to_vec());
        if let Some(set) = self.class_sets.1.read().expect("the cache lock is never poisoned").get(&key) {
            return set.clone();
        }
        let sets = self.class_sets(abstraction);
        let union = match classes {
            [] => self.none(),
            [only] => sets[*only].clone(),
            _ => {
                let mut words = vec![0u64; self.len().div_ceil(64)];
                for &class in classes {
                    for index in sets[class].indices() {
                        words[index / 64] |= 1 << (index % 64);
                    }
                }
                StateSet::from_words(words)
            }
        };
        let union = std::sync::Arc::new(union);
        self.class_sets.1.write().expect("the cache lock is never poisoned").insert(key, union.clone());
        union
    }

    /// Number of states
    #[must_use]
    pub const fn len(&self) -> usize {
        self.states.len()
    }

    /// Whether there are no states, which never holds for a real universe
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    /// Position of a state, or `None` if no hand can have it
    ///
    /// The base finds a real hand's state with its key cards forgotten.
    #[must_use]
    pub fn index(&self, state: &HandState) -> Option<usize> {
        self.states.binary_search(&state.in_layer(self.layer)).ok()
    }

    /// The state at a position
    #[must_use]
    pub fn state(&self, index: usize) -> &HandState {
        &self.states[index]
    }

    /// The set of all states
    #[must_use]
    pub fn all(&self) -> StateSet {
        let mut words = vec![u64::MAX; self.len().div_ceil(64)];
        if let (Some(last), tail @ 1..) = (words.last_mut(), self.len() % 64) {
            *last = (1 << tail) - 1;
        }
        StateSet::from_words(words)
    }

    /// The empty set
    #[must_use]
    pub fn none(&self) -> StateSet {
        StateSet::empty(self.words())
    }

    /// Words a bitset over this universe takes
    fn words(&self) -> u32 {
        u32::try_from(self.len().div_ceil(64)).expect("fewer than 2^32 states")
    }

    /// The set of states satisfying a test
    #[must_use]
    pub fn set_where(&self, test: impl Fn(&HandState) -> bool) -> StateSet {
        let mut words = vec![0u64; self.len().div_ceil(64)];
        for (index, state) in self.states.iter().enumerate() {
            if test(state) {
                words[index / 64] |= 1 << (index % 64);
            }
        }
        StateSet::from_words(words)
    }

    /// The states in a set
    pub fn iter<'a>(&'a self, set: &'a StateSet) -> impl Iterator<Item = &'a HandState> {
        set.indices().map(|index| self.state(index))
    }

    /// The first state in a set, for use as an example
    #[must_use]
    pub fn example(&self, set: &StateSet) -> Option<HandState> {
        self.iter(set).next().copied()
    }

    /// Take off each seat's hands that the other three seats' make impossible:
    /// the four hands hold 40 HCP and 13 cards of each suit between them
    ///
    /// A seat holds at most 40 less the others' fewest HCP, and at least 40
    /// less their most; likewise 13 cards a suit.  Pruning one seat can
    /// tighten another, so this repeats until nothing changes.  So after 1NT
    /// (15-17), every other seat has at most 25 HCP.
    pub fn within_deal(&self, knowledge: &mut [StateSet; 4]) {
        // Each seat's bounds, worked out again only once its hands change
        let mut bounds: [Option<Bounds>; 4] = core::array::from_fn(|seat| self.bounds(&knowledge[seat]));
        loop {
            // Which seats changed this round: bounds are read as they were
            // when the round began
            let mut dirty = [false; 4];
            for seat in 0..4 {
                let others: Vec<&Bounds> =
                    (0..4).filter(|other| *other != seat).filter_map(|other| bounds[other].as_ref()).collect();
                if others.len() < 3 {
                    continue;
                }
                let room = |total: u8, range: &dyn Fn(&Bounds) -> (u8, u8)| {
                    let low: u8 = others.iter().map(|other| range(other).0).sum();
                    let high: u8 = others.iter().map(|other| range(other).1).sum();
                    (total.saturating_sub(high), total.saturating_sub(low))
                };
                let hcp = room(40, &|other| other.hcp);
                let lengths: [(u8, u8); 4] = core::array::from_fn(|suit| room(13, &|other| other.lengths[suit]));
                let inside = |(low, high): (u8, u8), (min, max): (u8, u8)| min <= low && high <= max;
                if let Some(own) = &bounds[seat]
                    && inside(own.hcp, hcp)
                    && (0..4).all(|suit| inside(own.lengths[suit], lengths[suit]))
                {
                    continue;
                }
                let mut kept = knowledge[seat].and(&within(&self.hcp_at_most, hcp));
                for (at_most, &range) in self.length_at_most.iter().zip(&lengths) {
                    kept = kept.and(&within(at_most, range));
                }
                if kept != knowledge[seat] {
                    knowledge[seat] = kept;
                    dirty[seat] = true;
                }
            }
            if let Some(counts) = self.ace_counts.as_ref() {
                within_ace_counts(knowledge, counts, &mut dirty, |hands| self.ace_span(hands, counts));
            }
            if let Some(cards) = self.honour_sets.as_ref() {
                within_cards(knowledge, cards, &mut dirty, |hands| self.honours(hands, cards));
            }
            if !dirty.contains(&true) {
                return;
            }
            for seat in (0..4).filter(|seat| dirty[*seat]) {
                bounds[seat] = self.bounds(&knowledge[seat]);
            }
        }
    }

    /// The HCP and length ranges of a set, in one pass, kept with the set
    fn bounds(&self, hands: &StateSet) -> Option<Bounds> {
        *hands.data.memo.bounds.get_or_init(|| {
            if let Repr::Sparse(few) = hands.repr() {
                return self.values_of(few).map(|values| Bounds { hcp: values.hcp, lengths: values.lengths });
            }
            if hands.is_empty() {
                return None;
            }
            Some(Bounds {
                hcp: self.hcp_span(hands),
                lengths: core::array::from_fn(|suit| span(hands, &self.length_at_most[suit])),
            })
        })
    }

    /// The total points range and the length range in each suit
    /// ([`Suit::ASC`] order) of a set, or `None` if it's empty: quicker than
    /// a [`summary`](Self::summary), with no shapes
    #[must_use]
    pub fn ranges(&self, hands: &StateSet) -> Option<Ranges> {
        let bounds = self.bounds(hands)?;
        let points = *hands.data.memo.points.get_or_init(|| match hands.repr() {
            Repr::Sparse(few) => self.values_of(few).map_or((0, 0), |values| values.points),
            Repr::Dense(_) => span(hands, &self.points_at_most),
        });
        Some((points, bounds.lengths))
    }

    /// The fewest cards in a suit among a set's states, or `None` if it's
    /// empty: the low end of [`ranges`](Self::ranges), alone
    #[must_use]
    pub fn shortest(&self, hands: &StateSet, suit: Suit) -> Option<u8> {
        self.bounds(hands).map(|bounds| bounds.lengths[suit as usize].0)
    }

    /// The fewest and most aces in a set's states, or `None` if it's empty
    #[allow(clippy::cast_possible_truncation, reason = "at most four aces")]
    fn ace_span(&self, hands: &StateSet, counts: &[StateSet; 5]) -> Option<(u8, u8)> {
        *hands.data.memo.aces.get_or_init(|| {
            if let Repr::Sparse(few) = hands.repr() {
                return self.values_of(few).map(|values| values.aces);
            }
            let low = (0..5).find(|n| hands.intersects(&counts[*n]))?;
            let high = (0..5).rev().find(|n| hands.intersects(&counts[*n]))?;
            Some((low as u8, high as u8))
        })
    }

    /// The honours (bits in [`honour_sets`](Self::honour_sets) order) every
    /// state of a set holds and some state holds, or `None` if it's empty
    fn honours(&self, hands: &StateSet, cards: &[StateSet]) -> Option<(u32, u32)> {
        *hands.data.memo.honours.get_or_init(|| {
            if let Repr::Sparse(few) = hands.repr() {
                return self.values_of(few).map(|values| (u32::from(values.every), u32::from(values.some)));
            }
            if hands.is_empty() {
                return None;
            }
            let every = (0..cards.len()).filter(|bit| hands.is_subset(&cards[*bit])).fold(0, |bits, bit| bits | 1 << bit);
            let some = (0..cards.len()).filter(|bit| hands.intersects(&cards[*bit])).fold(0, |bits, bit| bits | 1 << bit);
            Some((every, some))
        })
    }

    /// Everything a set of states pins down, or `None` if it's empty
    #[must_use]
    pub fn summary(&self, set: &StateSet) -> Option<Summary> {
        let hcp = bounds(self.iter(set).map(|state| state.hcp))?;
        let points = bounds(self.iter(set).map(HandState::points))?;
        let lengths =
            Suit::ASC.map(|suit| bounds(self.iter(set).map(|state| state.len(suit))).unwrap_or((0, 0)));
        let shapes = ShapeClass::ALL
            .into_iter()
            .filter(|&shape| self.iter(set).any(|state| state.shape() == shape))
            .collect();
        Some(Summary { points, hcp, lengths, shapes })
    }
}

/// The slam layer's ace count in [`Universe::within_deal`]: four aces
/// between the hands, whichever they are (three here leave partner one)
fn within_ace_counts(
    knowledge: &mut [StateSet; 4],
    counts: &[StateSet; 5],
    dirty: &mut [bool; 4],
    aces: impl Fn(&StateSet) -> Option<(u8, u8)>,
) {
    let range: Vec<Option<(u8, u8)>> = knowledge.iter().map(aces).collect();
    for (seat, hands) in knowledge.iter_mut().enumerate() {
        let others: Vec<(u8, u8)> = (0..4).filter(|other| *other != seat).filter_map(|other| range[other]).collect();
        if others.len() < 3 {
            continue;
        }
        let fewest: u8 = others.iter().map(|other| other.0).sum();
        let most: u8 = others.iter().map(|other| other.1).sum();
        let (low, high) = (4u8.saturating_sub(most), 4u8.saturating_sub(fewest));
        let Some((own_low, own_high)) = range[seat] else { continue };
        if low <= own_low && own_high <= high {
            continue;
        }
        let allowed = (low..=high).fold(counts[0].minus(&counts[0]), |set, n| set.or(&counts[usize::from(n)]));
        *hands = hands.and(&allowed);
        dirty[seat] = true;
    }
}

/// The slam layer's part of [`Universe::within_deal`]: each ace, king and
/// recorded queen in exactly one hand
fn within_cards(
    knowledge: &mut [StateSet; 4],
    cards: &[StateSet],
    dirty: &mut [bool; 4],
    held: impl Fn(&StateSet) -> Option<(u32, u32)>,
) {
    // Per seat: the cards every hand holds, and the cards some hand holds
    let summary: Vec<Option<(u32, u32)>> = knowledge.iter().map(held).collect();
    for (seat, hands) in knowledge.iter_mut().enumerate() {
        let others: Vec<(u32, u32)> = (0..4).filter(|other| *other != seat).filter_map(|other| summary[other]).collect();
        if others.len() < 3 {
            continue;
        }
        let held_elsewhere = others.iter().fold(0, |bits, other| bits | other.0);
        let possible_elsewhere = others.iter().fold(0, |bits, other| bits | other.1);
        let mut kept = hands.clone();
        for (bit, holding) in cards.iter().enumerate() {
            if held_elsewhere >> bit & 1 == 1 {
                kept = kept.minus(holding);
            } else if possible_elsewhere >> bit & 1 == 0 {
                kept = kept.and(holding);
            }
        }
        if kept != *hands {
            *hands = kept;
            dirty[seat] = true;
        }
    }
}

fn bounds(values: impl Iterator<Item = u8>) -> Option<(u8, u8)> {
    values.fold(None, |range, value| match range {
        None => Some((value, value)),
        Some((low, high)) => Some((value.min(low), value.max(high))),
    })
}


/// The smallest and largest value in a non-empty set, given the sets of
/// states at most each value
#[allow(clippy::cast_possible_truncation, reason = "values are at most 40")]
fn span(hands: &StateSet, at_most: &[StateSet]) -> (u8, u8) {
    let low = at_most.partition_point(|below| !hands.intersects(below));
    let high = at_most.partition_point(|below| !hands.is_subset(below));
    (low as u8, high as u8)
}

/// The states in `at_most` between two values, inclusive
fn within(at_most: &[StateSet], (low, high): (u8, u8)) -> StateSet {
    let upto = &at_most[usize::from(high).min(at_most.len() - 1)];
    match low.checked_sub(1) {
        Some(below) => upto.minus(&at_most[usize::from(below).min(at_most.len() - 1)]),
        None => upto.clone(),
    }
}

/// HCP and length ranges of a set of states, in [`Suit::ASC`] order
#[derive(Debug, Clone, Copy)]
struct Bounds {
    hcp: (u8, u8),
    lengths: [(u8, u8); 4],
}

/// A set of states of one [`Universe`]
///
/// Stored whichever way is cheaper: a bitset over the universe, or, for a
/// set of few states (a deep position in the slam layer holds only the
/// hands consistent with its auction), their sorted positions.  Equality
/// and hashing follow the states, not the storage.
///
/// The storage is shared, so a clone costs a pointer: a slam-layer bitset is
/// 150 KB, and a compiled system holds the same few sets at tens of
/// thousands of positions.
#[derive(Clone)]
pub struct StateSet {
    /// Words a bitset over the universe takes
    words: u32,
    data: std::sync::Arc<Data>,
}

/// What a [`StateSet`] shares with its clones
///
/// A set read from the cache, or kept in an analysis, starts out packed as
/// its bytes on disk and is unpacked when first looked into: a compiled
/// system holds 200,000 distinct sets, 4 GB unpacked, and a command looks
/// into a few hundred of them.
#[derive(Clone)]
struct Data {
    /// The states, once anything has looked
    repr: std::sync::OnceLock<Repr>,
    /// The set's bytes, if it has been packed: at least one of the two is set
    packed: std::sync::OnceLock<pool::Packed>,
    /// What the universe has read off this set, kept for the next reader
    memo: Memo,
}

/// A set's ranges, worked out once: a set never changes but by
/// [`StateSet::remove`], which forgets them
#[derive(Debug, Clone, Default)]
struct Memo {
    bounds: std::sync::OnceLock<Option<Bounds>>,
    points: std::sync::OnceLock<(u8, u8)>,
    aces: std::sync::OnceLock<Option<(u8, u8)>>,
    honours: std::sync::OnceLock<Option<(u32, u32)>>,
}

#[derive(Clone)]
enum Repr {
    Dense(Vec<u64>),
    Sparse(Vec<u32>),
}

/// A set of at most one state per this many words is stored sparsely
const SPARSE_PER_WORD: usize = 4;

impl fmt::Debug for StateSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.indices()).finish()
    }
}

impl PartialEq for StateSet {
    fn eq(&self, other: &Self) -> bool {
        if self.words != other.words {
            return false;
        }
        if std::sync::Arc::ptr_eq(&self.data, &other.data) {
            return true;
        }
        if let (Some(a), Some(b)) = (self.data.packed.get(), other.data.packed.get()) {
            return a.bytes() == b.bytes();
        }
        match (self.repr(), other.repr()) {
            (Repr::Dense(a), Repr::Dense(b)) => a == b,
            (Repr::Sparse(a), Repr::Sparse(b)) => a == b,
            (Repr::Sparse(few), Repr::Dense(_)) => few.len() == other.count() && self.is_subset(other),
            (Repr::Dense(_), Repr::Sparse(few)) => few.len() == self.count() && other.is_subset(self),
        }
    }
}

impl Eq for StateSet {}

impl core::hash::Hash for StateSet {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        // The nonzero words with their positions, however stored
        self.words.hash(state);
        match self.repr() {
            Repr::Dense(dense) => {
                for (at, &word) in dense.iter().enumerate().filter(|(_, word)| **word != 0) {
                    state.write_usize(at);
                    state.write_u64(word);
                }
            }
            Repr::Sparse(few) => {
                let mut current: Option<(usize, u64)> = None;
                for &index in few {
                    let (at, bit) = (index as usize / 64, 1u64 << (index % 64));
                    match &mut current {
                        Some((word_at, word)) if *word_at == at => *word |= bit,
                        _ => {
                            if let Some((word_at, word)) = current {
                                state.write_usize(word_at);
                                state.write_u64(word);
                            }
                            current = Some((at, bit));
                        }
                    }
                }
                if let Some((word_at, word)) = current {
                    state.write_usize(word_at);
                    state.write_u64(word);
                }
            }
        }
    }
}

/// How a set is stored on disk, pooled by [`crate::cache`]: each set once,
/// whichever way is smallest
pub(crate) mod pool {
    use super::{Repr, StateSet};
    use bincode::Options as _;
    use std::sync::Arc;

    /// A set's bytes, a slice of a buffer that may hold many sets'
    #[derive(Clone)]
    pub(crate) struct Packed {
        buffer: Arc<Vec<u8>>,
        start: usize,
        len: usize,
    }

    impl Packed {
        pub(crate) const fn slice(buffer: Arc<Vec<u8>>, start: usize, len: usize) -> Self {
            Self { buffer, start, len }
        }

        pub(super) fn of(set: &StateSet) -> Self {
            let bytes = bincode::DefaultOptions::new().serialize(&Stored::of(set)).expect("a set always serializes");
            Self { start: 0, len: bytes.len(), buffer: Arc::new(bytes) }
        }

        pub(crate) fn bytes(&self) -> &[u8] {
            &self.buffer[self.start..self.start + self.len]
        }

        pub(super) fn unpack(&self) -> Repr {
            let stored: Stored = bincode::DefaultOptions::new().deserialize(self.bytes()).expect("a set's bytes are as they were packed");
            stored.set().repr().clone()
        }
    }

    /// One pooled set, whichever way is smaller
    #[derive(serde::Serialize, serde::Deserialize)]
    pub(crate) enum Stored {
        /// Runs of equal words: (how many, the word)
        Runs(Vec<(u32, u64)>),
        /// Few states: the words' count, then the gap before each state
        Sparse(u32, Vec<u32>),
        /// Few states missing: the same, for the states not in the set
        Dense(u32, Vec<u32>),
    }

    impl Stored {
        pub(crate) fn of(set: &StateSet) -> Self {
            let dense = set.dense_words();
            let mut runs: Vec<(u32, u64)> = Vec::new();
            for &word in dense.iter() {
                match runs.last_mut() {
                    Some((count, last)) if *last == word => *count += 1,
                    _ => runs.push((1, word)),
                }
            }
            let words = set.words;
            let ones: usize = set.count();
            let bits = dense.len() * 64;
            // Roughly: a run costs about ten bytes, a gap one or two.
            if runs.len() * 10 <= ones.min(bits - ones) * 2 {
                return Self::Runs(runs);
            }
            let gaps = |invert: bool| {
                let mut gaps = Vec::new();
                let mut last = 0;
                for (at, &word) in dense.iter().enumerate() {
                    let mut rest = if invert { !word } else { word };
                    while rest != 0 {
                        let index = u32::try_from(at * 64).expect("fewer than 2^32 states") + rest.trailing_zeros();
                        gaps.push(index - last);
                        last = index;
                        rest &= rest - 1;
                    }
                }
                gaps
            };
            if ones * 2 <= bits { Self::Sparse(words, gaps(false)) } else { Self::Dense(words, gaps(true)) }
        }

        pub(crate) fn set(self) -> StateSet {
            let from_gaps = |words: u32, gaps: Vec<u32>, invert: bool| {
                let mut set = vec![if invert { u64::MAX } else { 0 }; words as usize];
                let mut index = 0;
                for gap in gaps {
                    index += gap as usize;
                    set[index / 64] ^= 1 << (index % 64);
                }
                StateSet::from_words(set)
            };
            match self {
                Self::Runs(runs) => {
                    let mut words = Vec::with_capacity(runs.iter().map(|(count, _)| *count as usize).sum());
                    for (count, word) in runs {
                        words.extend(core::iter::repeat_n(word, count as usize));
                    }
                    StateSet::from_words(words)
                }
                Self::Sparse(words, gaps) => from_gaps(words, gaps, false),
                Self::Dense(words, gaps) => from_gaps(words, gaps, true),
            }
        }
    }

    impl serde::Serialize for StateSet {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            crate::cache::pool::set_index(self).map_err(serde::ser::Error::custom)?.serialize(serializer)
        }
    }

    impl<'de> serde::Deserialize<'de> for StateSet {
        fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            crate::cache::pool::set_at(u32::deserialize(deserializer)?).map_err(serde::de::Error::custom)
        }
    }
}

/// What names an abstraction's partition: its name and class names
fn class_key(abstraction: &crate::abstractions::abstraction::Abstraction) -> String {
    format!("{}\0{}", abstraction.name, abstraction.classes.join("\0"))
}

/// The first member of a bitset at or after a position
fn next_member(dense: &[u64], from: usize) -> Option<usize> {
    let mut at = from / 64;
    let mut word = *dense.get(at)? & (u64::MAX << (from % 64));
    loop {
        if word != 0 {
            return Some(at * 64 + word.trailing_zeros() as usize);
        }
        at += 1;
        word = *dense.get(at)?;
    }
}

/// Whether a sorted list holds a position
fn holds(few: &[u32], index: u32) -> bool {
    few.binary_search(&index).is_ok()
}

impl StateSet {
    fn stored(words: u32, repr: Repr) -> Self {
        Self { words, data: std::sync::Arc::new(Data { repr: repr.into(), packed: std::sync::OnceLock::new(), memo: Memo::default() }) }
    }

    /// The set with these bytes, unpacked when first looked into
    pub(crate) fn from_packed(words: u32, packed: pool::Packed) -> Self {
        Self { words, data: std::sync::Arc::new(Data { repr: std::sync::OnceLock::new(), packed: packed.into(), memo: Memo::default() }) }
    }

    /// The set's bytes: the same for equal sets
    pub(crate) fn pack(&self) -> &pool::Packed {
        self.data.packed.get_or_init(|| pool::Packed::of(self))
    }

    /// The same set holding only its bytes, to keep for long
    #[must_use]
    pub(crate) fn packed(&self) -> Self {
        let packed = self.pack().clone();
        Self { words: self.words, data: std::sync::Arc::new(Data { repr: std::sync::OnceLock::new(), packed: packed.into(), memo: self.data.memo.clone() }) }
    }

    /// Words a bitset over this set's universe takes
    pub(crate) const fn words(&self) -> u32 {
        self.words
    }

    fn repr(&self) -> &Repr {
        self.data.repr.get_or_init(|| self.data.packed.get().expect("a set is packed or unpacked").unpack())
    }

    /// A bitset, stored sparsely if it has few states
    fn from_words(words: Vec<u64>) -> Self {
        let count = u32::try_from(words.len()).expect("fewer than 2^32 words");
        Self::stored(count, Repr::Dense(words)).compacted()
    }

    /// Sorted positions in a universe of this many words
    fn from_sorted(words: u32, few: Vec<u32>) -> Self {
        Self::stored(words, Repr::Sparse(few))
    }

    /// The empty set over this many words
    pub(crate) fn empty(words: u32) -> Self {
        Self::from_sorted(words, Vec::new())
    }

    /// The same set, stored sparsely if it has few states
    fn compacted(self) -> Self {
        match self.repr() {
            Repr::Dense(dense) if self.count() * SPARSE_PER_WORD <= dense.len() => {
                let few = self.indices().map(|index| index as u32).collect();
                Self::from_sorted(self.words, few)
            }
            _ => self,
        }
    }

    /// The same set, stored densely if it has many states
    fn expanded(self) -> Self {
        match self.repr() {
            Repr::Sparse(few) if few.len() * SPARSE_PER_WORD > self.words as usize => {
                Self::stored(self.words, Repr::Dense(self.dense_words().into_owned()))
            }
            _ => self,
        }
    }

    /// The set as a bitset
    fn dense_words(&self) -> std::borrow::Cow<'_, [u64]> {
        match self.repr() {
            Repr::Dense(dense) => std::borrow::Cow::Borrowed(dense),
            Repr::Sparse(few) => {
                let mut dense = vec![0; self.words as usize];
                for &index in few {
                    dense[index as usize / 64] |= 1 << (index % 64);
                }
                std::borrow::Cow::Owned(dense)
            }
        }
    }

    /// The states in both sets
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        match (self.repr(), other.repr()) {
            (Repr::Dense(a), Repr::Dense(b)) => Self::from_words(a.iter().zip(b).map(|(a, b)| a & b).collect()),
            (Repr::Sparse(few), _) => Self::from_sorted(self.words, few.iter().copied().filter(|&i| other.has(i)).collect()),
            (_, Repr::Sparse(few)) => Self::from_sorted(self.words, few.iter().copied().filter(|&i| self.has(i)).collect()),
        }
    }

    /// Whether the sets share a state
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        match (self.repr(), other.repr()) {
            (Repr::Dense(a), Repr::Dense(b)) => a.iter().zip(b).any(|(a, b)| a & b != 0),
            (Repr::Sparse(few), _) => few.iter().any(|&i| other.has(i)),
            (_, Repr::Sparse(few)) => few.iter().any(|&i| self.has(i)),
        }
    }

    /// Whether every state here is also in the other set
    #[must_use]
    pub fn is_subset(&self, other: &Self) -> bool {
        match (self.repr(), other.repr()) {
            (Repr::Dense(a), Repr::Dense(b)) => a.iter().zip(b).all(|(a, b)| a & !b == 0),
            (Repr::Sparse(few), _) => few.iter().all(|&i| other.has(i)),
            // Few states can't hold many.
            (Repr::Dense(_), Repr::Sparse(few)) => self.count() <= few.len() && self.indices().all(|i| holds(few, i as u32)),
        }
    }

    /// The states in either set
    #[must_use]
    pub fn or(&self, other: &Self) -> Self {
        match (self.repr(), other.repr()) {
            (Repr::Dense(a), Repr::Dense(b)) => Self::from_words(a.iter().zip(b).map(|(a, b)| a | b).collect()),
            (Repr::Sparse(a), Repr::Sparse(b)) => {
                let mut merged = Vec::with_capacity(a.len() + b.len());
                let (mut i, mut j) = (0, 0);
                while i < a.len() && j < b.len() {
                    match a[i].cmp(&b[j]) {
                        core::cmp::Ordering::Less => {
                            merged.push(a[i]);
                            i += 1;
                        }
                        core::cmp::Ordering::Greater => {
                            merged.push(b[j]);
                            j += 1;
                        }
                        core::cmp::Ordering::Equal => {
                            merged.push(a[i]);
                            i += 1;
                            j += 1;
                        }
                    }
                }
                merged.extend_from_slice(&a[i..]);
                merged.extend_from_slice(&b[j..]);
                Self::from_sorted(self.words, merged).expanded()
            }
            (Repr::Dense(dense), Repr::Sparse(few)) | (Repr::Sparse(few), Repr::Dense(dense)) => {
                let mut dense = dense.clone();
                for &index in few {
                    dense[index as usize / 64] |= 1 << (index % 64);
                }
                Self::stored(self.words, Repr::Dense(dense))
            }
        }
    }

    /// The states in this set but not the other
    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        match (self.repr(), other.repr()) {
            (Repr::Dense(a), Repr::Dense(b)) => Self::from_words(a.iter().zip(b).map(|(a, b)| a & !b).collect()),
            (Repr::Sparse(few), _) => Self::from_sorted(self.words, few.iter().copied().filter(|&i| !other.has(i)).collect()),
            (Repr::Dense(dense), Repr::Sparse(few)) => {
                let mut dense = dense.clone();
                for &index in few {
                    dense[index as usize / 64] &= !(1 << (index % 64));
                }
                Self::from_words(dense)
            }
        }
    }

    /// Remove the state at this position
    pub fn remove(&mut self, index: usize) {
        self.repr();
        let data = std::sync::Arc::make_mut(&mut self.data);
        data.packed = std::sync::OnceLock::new();
        data.memo = Memo::default();
        match data.repr.get_mut().expect("unpacked above") {
            Repr::Dense(dense) => dense[index / 64] &= !(1 << (index % 64)),
            Repr::Sparse(few) => {
                if let Ok(at) = few.binary_search(&(index as u32)) {
                    few.remove(at);
                }
            }
        }
    }

    /// Whether the set has no states
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self.repr() {
            Repr::Dense(dense) => dense.iter().all(|&word| word == 0),
            Repr::Sparse(few) => few.is_empty(),
        }
    }

    /// Number of states
    #[must_use]
    pub fn count(&self) -> usize {
        match self.repr() {
            Repr::Dense(dense) => dense.iter().map(|word| word.count_ones() as usize).sum(),
            Repr::Sparse(few) => few.len(),
        }
    }

    fn has(&self, index: u32) -> bool {
        match self.repr() {
            Repr::Dense(dense) => dense[index as usize / 64] >> (index % 64) & 1 == 1,
            Repr::Sparse(few) => holds(few, index),
        }
    }

    /// Whether the set holds the state at this position
    #[must_use]
    pub fn contains(&self, index: usize) -> bool {
        self.has(index as u32)
    }

    /// The states here passing a test of their positions
    #[must_use]
    pub fn filtered(&self, keep: impl Fn(usize) -> bool) -> Self {
        match self.repr() {
            Repr::Sparse(few) => Self::from_sorted(self.words, few.iter().copied().filter(|&index| keep(index as usize)).collect()),
            Repr::Dense(_) => {
                let mut words = vec![0u64; self.words as usize];
                for index in self.indices().filter(|&index| keep(index)) {
                    words[index / 64] |= 1 << (index % 64);
                }
                Self::from_words(words)
            }
        }
    }

    /// Whether few states are listed rather than a bitset kept
    pub fn is_sparse(&self) -> bool {
        matches!(self.repr(), Repr::Sparse(_))
    }

    /// Positions of the states in the set
    pub fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        let (dense, few): (&[u64], &[u32]) = match self.repr() {
            Repr::Dense(dense) => (dense, &[]),
            Repr::Sparse(few) => (&[], few),
        };
        let bits = dense.iter().enumerate().flat_map(|(word_index, &word)| {
            let mut rest = word;
            core::iter::from_fn(move || {
                (rest != 0).then(|| {
                    let bit = rest.trailing_zeros() as usize;
                    rest &= rest - 1;
                    word_index * 64 + bit
                })
            })
        });
        bits.chain(few.iter().map(|&index| index as usize))
    }
}

/// The exact bounds a set of states implies
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Lowest and highest total points: what bids read
    pub points: (u8, u8),
    /// Lowest and highest HCP
    pub hcp: (u8, u8),
    /// Shortest and longest length of each suit, in [`Suit::ASC`] order
    pub lengths: [(u8, u8); 4],
    /// The shape classes present
    pub shapes: Vec<ShapeClass>,
}

impl Summary {
    /// Shortest and longest length of a suit
    #[must_use]
    pub const fn length(&self, suit: Suit) -> (u8, u8) {
        self.lengths[suit as usize]
    }
}

fn range(f: &mut fmt::Formatter<'_>, (low, high): (u8, u8)) -> fmt::Result {
    if low == high {
        write!(f, "{low}")
    } else {
        write!(f, "{low}-{high}")
    }
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        range(f, self.points)?;
        f.write_str(" TP")?;
        for suit in Suit::DESC {
            write!(f, "  {suit} ")?;
            range(f, self.length(suit))?;
        }
        let shapes: Vec<String> = self.shapes.iter().map(ToString::to_string).collect();
        write!(f, "  ({})", shapes.join(ORIGIN_SEPARATOR))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slam_layer_refines_the_base_exactly() {
        let universe = Universe::new();
        let layer = universe.layer(Layer::Slam);
        assert_eq!(layer.layer_of(), Layer::Slam);
        assert_eq!(layer.len(), 1_273_598);
        // Lifting then projecting gives back the set.
        let strong = universe.set_where(|state| state.hcp >= 20);
        assert_eq!(universe.convert(&universe.convert(&strong, Layer::Base, Layer::Slam), Layer::Slam, Layer::Base), strong);
        // A real hand is in both, with its honours in the layer.
        let state = HandState::of("AK32.KQ2.A32.432".parse().unwrap()).unwrap();
        assert!(universe.index(&state).is_some());
        let refined = layer.state(layer.index(&state).unwrap());
        assert_eq!(refined.key_cards(Suit::Spades), Some(3)); // two aces and the king
        assert_eq!(refined.key_cards(Suit::Hearts), Some(3)); // two aces and the king
        assert_eq!(refined.holds_queen(Suit::Hearts), Some(true));
        assert_eq!(refined.holds_queen(Suit::Spades), Some(false));
        assert_eq!(refined.holds_queen(Suit::Diamonds), None); // minors' queens aren't recorded
        assert_eq!(refined.control_count(), Some(6));
        assert_eq!(universe.state(universe.index(&state).unwrap()).controls(), None);
    }

    #[test]
    fn the_deal_holds_four_aces() {
        let universe = Universe::new();
        let layer = universe.layer(Layer::Slam);
        let aces = |n: u8| layer.set_where(|state| state.aces() == Some(n));
        // Three aces here leaves partner one at most.
        let mut knowledge = [aces(3), layer.all(), layer.all(), layer.all()];
        layer.within_deal(&mut knowledge);
        assert!(layer.iter(&knowledge[2]).all(|state| state.aces().unwrap() <= 1));
    }

    #[test]
    fn universe_has_exactly_the_reachable_states() {
        let universe = Universe::new();
        // 15,152 by HCP and lengths, split by short-suit stoppers (all four
        // suits, 2026-12-30), then by the upgrade to total points.
        assert_eq!(universe.len(), 81_488);
        let summary = universe.summary(&universe.all()).unwrap();
        assert_eq!(summary.hcp, (0, MAX_HCP));
        assert_eq!(summary.points, (0, MAX_POINTS));
    }

    #[test]
    fn every_dealt_hand_is_in_every_layer() {
        use rand::SeedableRng;
        let universe = Universe::new();
        let layers = [universe.layer(Layer::Slam)];
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let mut upgrades = [0; 4];
        for _ in 0..5_000 {
            let deal = contract_bridge::deck::full_deal(&mut rng);
            for seat in contract_bridge::Seat::ALL {
                let state = HandState::of(deal[seat]).unwrap();
                upgrades[usize::from(state.upgrade())] += 1;
                assert!(universe.index(&state).is_some(), "{state} isn't in the base");
                for layer in layers {
                    let refined = layer.state(layer.index(&state).unwrap_or_else(|| panic!("{state} isn't in a layer")));
                    assert_eq!((refined.points(), refined.hcp), (state.points(), state.hcp));
                }
            }
        }
        assert!(upgrades.iter().all(|count| *count > 0), "every upgrade happens: {upgrades:?}");
    }

    #[test]
    fn the_upgrade_counts_shape_and_long_suit_honours() {
        let upgrade = |hand: &str| HandState::of(hand.parse().unwrap()).unwrap().upgrade();
        // Flat: nothing, whatever the honours.
        assert_eq!(upgrade("AKQ2.K32.Q32.J32"), 0);
        // AKQ in a five-card longest suit: 1.5, rounded down.
        assert_eq!(upgrade("AKQ32.K32.Q32.32"), 1);
        // A void (1.5) and a singleton (0.5).
        assert_eq!(upgrade("J5432.J5432.2.32"), 0); // a singleton: 0.5
        assert_eq!(upgrade("J5432.J5432.T98."), 1); // a void: 1.5
        assert_eq!(upgrade("J765432.J5432.2."), 2); // void 1.5, singleton 0.5
        // A singleton ace or king takes its half back.
        assert_eq!(upgrade("J5432.J5432.A.32"), 0);
        // 5-5: spades longest (A, K: 1), hearts second (A: 0.5), singleton 0.5.
        assert_eq!(upgrade("AK432.A5432.2.32"), 2);
        // Capped at 3.
        assert_eq!(upgrade("AKQJ5432.AKQ2.2."), 3);
    }

    #[test]
    fn bounds_and_deal_limits_match_the_states() {
        let universe = Universe::new();
        let hands = universe.set_where(|state| (12..=14).contains(&state.hcp) && state.len(Suit::Hearts) >= 5);
        let bounds = universe.bounds(&hands).unwrap();
        assert_eq!(bounds.hcp, (12, 14));
        assert_eq!(bounds.lengths[Suit::Hearts as usize].0, 5);
        let summary = universe.summary(&hands).unwrap();
        assert_eq!(bounds.hcp, summary.hcp);
        assert_eq!(bounds.lengths, summary.lengths);
        assert!(universe.bounds(&universe.none()).is_none());
        assert_eq!(within(&universe.hcp_at_most, (12, 14)), universe.set_where(|state| (12..=14).contains(&state.hcp)));
        assert_eq!(within(&universe.hcp_at_most, (0, 40)), universe.all());
    }

    #[test]
    fn indices_list_exactly_the_members() {
        let universe = Universe::new();
        let hands = universe.set_where(|state| state.hcp == 37 || state.len(Suit::Clubs) == 13);
        let listed: Vec<usize> = hands.indices().collect();
        let expected: Vec<usize> = (0..universe.len()).filter(|&index| hands.contains(index)).collect();
        assert_eq!(listed, expected);
        assert_eq!(listed.len(), hands.count());
    }

    #[test]
    fn impossible_states_are_excluded() {
        let universe = Universe::new();
        let state = |hcp, lengths| universe.index(&HandState { hcp, lengths, stoppers: 0, upgrade: 0, controls: Controls::UNKNOWN });

        // 13 spades are all four honors (and three voids, the most upgrade),
        // and 37 HCP needs a 4-3-3-3.
        let solid = |upgrade| universe.index(&HandState { hcp: 10, lengths: [0, 0, 0, 13], stoppers: 0, upgrade, controls: Controls::UNKNOWN });
        assert!(solid(3).is_some());
        assert!(solid(2).is_none());
        assert!(state(11, [0, 0, 0, 13]).is_none());
        assert!(state(9, [0, 0, 0, 13]).is_none());
        // Three cards holding AKQ stop the suit, in every suit.
        assert!(state(37, [3, 3, 3, 4]).is_none());
        assert!(universe.index(&HandState { hcp: 37, lengths: [3, 3, 3, 4], stoppers: 1 << Suit::Hearts as u8, upgrade: 0, controls: Controls::UNKNOWN }).is_none());
        let all_three = (1 << Suit::Clubs as u8) | (1 << Suit::Diamonds as u8) | (1 << Suit::Hearts as u8);
        assert!(universe.index(&HandState { hcp: 37, lengths: [3, 3, 3, 4], stoppers: all_three, upgrade: 0, controls: Controls::UNKNOWN }).is_some());
        assert!(state(37, [2, 3, 4, 4]).is_none());

        // A singleton spade stopper is the ace: 4 HCP at least.
        let stopped = |hcp, lengths| universe.index(&HandState { hcp, lengths, stoppers: 1 << Suit::Spades as u8, upgrade: 0, controls: Controls::UNKNOWN });
        assert!(stopped(4, [4, 4, 4, 1]).is_some());
        assert!(stopped(3, [4, 4, 4, 1]).is_none());
        assert!(state(4, [4, 4, 4, 1]).is_some());
    }

    #[test]
    fn stoppers_are_an_ace_a_guarded_king_or_queen_or_length() {
        let stops = |hand: &str| HandState::of(hand.parse().unwrap()).unwrap().stops(Suit::Spades);
        assert!(stops("A.KQJ2.5432.5432"));
        assert!(stops("K2.KQJ.5432.5432"));
        assert!(stops("Q32.KQJ.5432.543"));
        assert!(stops("5432.KQJ.5432.54"));
        assert!(!stops("K.KQJ2.5432.5432"));
        assert!(!stops("QJ.KQJ.5432.5432"));
        assert!(!stops("J32.KQJ.5432.543"));
        assert!(!stops(".KQJ32.5432.5432"));
    }

    #[test]
    fn the_deal_bounds_each_seat_by_the_others() {
        let universe = Universe::new();
        let notrump = universe.set_where(|state| (15..=17).contains(&state.hcp));
        let mut knowledge = [notrump, universe.all(), universe.all(), universe.all()];
        universe.within_deal(&mut knowledge);
        for hands in &knowledge[1..] {
            assert_eq!(universe.summary(hands).unwrap().hcp, (0, 25));
        }
        assert_eq!(universe.summary(&knowledge[0]).unwrap().hcp, (15, 17));
    }

    #[test]
    fn set_operations_follow_their_states() {
        let universe = Universe::new();
        let high = universe.set_where(|state| state.hcp >= 12);
        let low = universe.set_where(|state| state.hcp <= 11);

        assert!(high.and(&low).is_empty());
        assert_eq!(high.or(&low), universe.all());
        assert_eq!(universe.all().minus(&high), low);
        assert_eq!(high.count() + low.count(), universe.len());
    }
}
