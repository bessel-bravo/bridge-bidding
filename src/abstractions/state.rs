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
/// Each one roughly doubles the short holdings, so only the majors for now;
/// minors join when they get stopper bids.
pub const STOPPER_SUITS: [Suit; 2] = [Suit::Spades, Suit::Hearts];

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
/// by key cards
///
/// The base serves the whole tree.  A key-card layer, one per major as
/// trumps, adds the aces and that major's king and queen, for the few
/// positions where slam bidding reads them: positions are compiled and
/// checked in the layer they need, and sets move between layers exactly
/// ([`Universe::convert`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, serde::Serialize, serde::Deserialize)]
pub enum Layer {
    /// HCP, lengths and short-major stoppers
    #[default]
    Base,
    /// The base, and the aces and this major's king and queen
    KeyCards(Suit),
    /// The base, and each suit's ace and king: controls (A=2, K=1) and
    /// first- and second-round control, for the strong 2♣ responses
    Controls,
}

/// Each suit's ace and king, a bit per suit in [`Suit::ASC`] order, or
/// unknown outside the controls layer
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct Controls {
    aces: u8,
    kings: u8,
}

impl Controls {
    /// Not recorded: every layer's states but the controls layer's
    pub const UNKNOWN: Self = Self { aces: u8::MAX, kings: u8::MAX };

    fn of(hand: Hand) -> Self {
        let bits = |rank| Suit::ASC.iter().filter(|&&suit| hand[suit].contains(rank)).fold(0, |bits, &suit| bits | 1 << suit as u8);
        Self { aces: bits(Rank::A), kings: bits(Rank::K) }
    }

    /// Whether these are recorded: a controls layer state, or a real hand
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

/// The key cards a hand holds: how many aces, and the majors' kings and
/// queens (bits [`Keys::KING_HEARTS`] and so on), or unknown in the base
///
/// A key-card layer records one major's king and queen (`tracked`); a real
/// hand records both majors'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct Keys {
    aces: u8,
    honours: u8,
    tracked: u8,
}

impl Keys {
    /// Not recorded: the base layer's states
    pub const UNKNOWN: Self = Self { aces: u8::MAX, honours: u8::MAX, tracked: 0 };
    /// The king of hearts
    pub const KING_HEARTS: u8 = 1;
    /// The queen of hearts
    pub const QUEEN_HEARTS: u8 = 2;
    /// The king of spades
    pub const KING_SPADES: u8 = 4;
    /// The queen of spades
    pub const QUEEN_SPADES: u8 = 8;

    /// The honour bits a major's king and queen use
    #[must_use]
    pub const fn bits(suit: Suit) -> Option<(u8, u8)> {
        match suit {
            Suit::Hearts => Some((Self::KING_HEARTS, Self::QUEEN_HEARTS)),
            Suit::Spades => Some((Self::KING_SPADES, Self::QUEEN_SPADES)),
            _ => None,
        }
    }

    fn of(hand: Hand) -> Self {
        let aces = Suit::ASC.iter().filter(|&&suit| hand[suit].contains(Rank::A)).count();
        let mut honours = 0;
        for suit in [Suit::Hearts, Suit::Spades] {
            let (king, queen) = Self::bits(suit).expect("a major");
            if hand[suit].contains(Rank::K) {
                honours |= king;
            }
            if hand[suit].contains(Rank::Q) {
                honours |= queen;
            }
        }
        let tracked = Self::KING_HEARTS | Self::QUEEN_HEARTS | Self::KING_SPADES | Self::QUEEN_SPADES;
        #[allow(clippy::cast_possible_truncation, reason = "at most four aces")]
        Self { aces: aces as u8, honours, tracked }
    }

    /// The bits a major's layer tracks: its king and queen
    const fn tracked_for(trumps: Suit) -> u8 {
        match Self::bits(trumps) {
            Some((king, queen)) => king | queen,
            None => 0,
        }
    }

    /// Whether these are recorded: a key-card layer state, or a real hand
    #[must_use]
    pub const fn known(self) -> bool {
        self.aces != u8::MAX
    }
}

/// A hand reduced to its HCP, its upgrade to total points, exact suit
/// lengths, and short-suit stoppers, and in the key-card layer its key cards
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
    /// Key cards, unknown in the base layer (last, so the base sorts as before)
    keys: Keys,
    /// Each suit's ace and king, unknown outside the controls layer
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
        Ok(Self { hcp, lengths, stoppers, upgrade: upgrade_of(halves), keys: Keys::of(hand), controls: Controls::of(hand) })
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

    /// The same hand in the base layer: key cards and controls forgotten
    #[must_use]
    pub const fn base(&self) -> Self {
        Self { keys: Keys::UNKNOWN, controls: Controls::UNKNOWN, ..*self }
    }

    /// The same hand as a layer records it: in a major's key-card layer,
    /// the aces and that major's king and queen
    #[must_use]
    pub const fn in_layer(&self, layer: Layer) -> Self {
        match layer {
            Layer::Base => self.base(),
            Layer::KeyCards(trumps) => {
                if !self.keys.known() {
                    return Self { controls: Controls::UNKNOWN, ..*self };
                }
                let tracked = Keys::tracked_for(trumps);
                Self {
                    keys: Keys { aces: self.keys.aces, honours: self.keys.honours & tracked, tracked },
                    controls: Controls::UNKNOWN,
                    ..*self
                }
            }
            Layer::Controls => Self { keys: Keys::UNKNOWN, ..*self },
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

    /// The key cards, if recorded
    #[must_use]
    pub const fn keys(&self) -> Option<Keys> {
        if self.keys.known() { Some(self.keys) } else { None }
    }

    /// Key cards for a major as trumps: the four aces and its king, if recorded
    #[must_use]
    pub fn key_cards(&self, trumps: Suit) -> Option<u8> {
        let keys = self.keys()?;
        let (king, _) = Keys::bits(trumps)?;
        (keys.tracked & king != 0).then(|| keys.aces + u8::from(keys.honours & king != 0))
    }

    /// Whether this hand holds a major's queen, if recorded
    #[must_use]
    pub fn holds_queen(&self, trumps: Suit) -> Option<bool> {
        let keys = self.keys()?;
        let (_, queen) = Keys::bits(trumps)?;
        (keys.tracked & queen != 0).then_some(keys.honours & queen != 0)
    }

    /// How many aces, if recorded
    #[must_use]
    pub fn aces(&self) -> Option<u8> {
        self.keys().map(|keys| keys.aces)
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
        if let Some(keys) = self.keys() {
            write!(f, " {}A", keys.aces)?;
            for (bit, name) in [(Keys::KING_SPADES, "K♠"), (Keys::QUEEN_SPADES, "Q♠"), (Keys::KING_HEARTS, "K♥"), (Keys::QUEEN_HEARTS, "Q♥")] {
                if keys.honours & bit != 0 {
                    write!(f, " {name}")?;
                }
            }
        }
        if let Some(controls) = self.controls() {
            write!(f, " {}c", controls.count())?;
            for suit in Suit::DESC {
                for (held, rank) in [(controls.ace(suit), "A"), (controls.king(suit), "K")] {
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
    /// For the key-card layer: each state's base state, by index
    base_of: std::sync::Arc<Vec<u32>>,
    /// For the base: its key-card layers, built the first time they're needed
    key_cards: KeyCardLayer,
    /// For the base: its controls layer, built the first time it's needed
    controls: ControlsLayer,
    class_sets: ClassSets,
    /// `hcp_at_most[h]`: the states with at most h HCP
    hcp_at_most: std::sync::Arc<Vec<StateSet>>,
    /// `points_at_most[p]`: the states with at most p total points
    points_at_most: std::sync::Arc<Vec<StateSet>>,
    /// `length_at_most[suit][n]`: the states with at most n cards in the suit
    length_at_most: std::sync::Arc<[Vec<StateSet>; 4]>,
    /// In the key-card layer: the states with exactly n aces, and those
    /// holding each honour bit (by bit position)
    key_sets: std::sync::Arc<Option<([StateSet; 5], [StateSet; 4])>>,
    /// In the controls layer: the states holding each ace, then each king
    /// (by suit, [`Suit::ASC`] order)
    control_sets: std::sync::Arc<Option<[StateSet; 8]>>,
}

/// The states in each class of each abstraction, worked out once per
/// abstraction name and shared by clones of the universe
#[derive(Default, Clone)]
struct ClassSets(std::sync::Arc<std::sync::RwLock<std::collections::HashMap<String, std::sync::Arc<Vec<StateSet>>>>>);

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

/// The key-card layers, hearts then spades, each built on first use and
/// shared by clones
#[derive(Default, Clone)]
struct KeyCardLayer([std::sync::Arc<std::sync::OnceLock<Universe>>; 2]);

impl core::fmt::Debug for KeyCardLayer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("KeyCardLayer")
    }
}

/// A cache: every base builds the same layer
impl PartialEq for KeyCardLayer {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for KeyCardLayer {}

/// The controls layer, built on first use and shared by clones
#[derive(Default, Clone)]
struct ControlsLayer(std::sync::Arc<std::sync::OnceLock<Universe>>);

impl core::fmt::Debug for ControlsLayer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("ControlsLayer")
    }
}

/// A cache: every base builds the same layer
impl PartialEq for ControlsLayer {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for ControlsLayer {}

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
                .map(|(hcp, stoppers, halves)| HandState { hcp, lengths, stoppers, upgrade: upgrade_of(halves), keys: Keys::UNKNOWN, controls: Controls::UNKNOWN })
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
            base_of: std::sync::Arc::new(base_of),
            key_cards: KeyCardLayer::default(),
            controls: ControlsLayer::default(),
            class_sets: ClassSets::default(),
            hcp_at_most: std::sync::Arc::default(),
            points_at_most: std::sync::Arc::default(),
            length_at_most: std::sync::Arc::default(),
            key_sets: std::sync::Arc::new(None),
            control_sets: std::sync::Arc::new(None),
        };
        universe.hcp_at_most = std::sync::Arc::new((0..=40).map(|hcp| universe.set_where(|state| state.hcp <= hcp)).collect());
        universe.points_at_most =
            std::sync::Arc::new((0..=MAX_POINTS).map(|points| universe.set_where(|state| state.points() <= points)).collect());
        universe.length_at_most = std::sync::Arc::new(Suit::ASC.map(|suit| {
            (0..=13).map(|length| universe.set_where(|state| state.len(suit) <= length)).collect()
        }));
        if matches!(layer, Layer::KeyCards(_)) {
            #[allow(clippy::cast_possible_truncation, reason = "at most four aces")]
            let aces = core::array::from_fn(|n| universe.set_where(|state| state.aces() == Some(n as u8)));
            let honours = core::array::from_fn(|bit| {
                universe.set_where(|state| state.keys().is_some_and(|keys| keys.honours >> bit & 1 == 1))
            });
            universe.key_sets = std::sync::Arc::new(Some((aces, honours)));
        }
        if layer == Layer::Controls {
            let sets = core::array::from_fn(|bit| {
                let suit = Suit::ASC[bit % 4];
                universe.set_where(|state| state.controls().is_some_and(|c| if bit < 4 { c.ace(suit) } else { c.king(suit) }))
            });
            universe.control_sets = std::sync::Arc::new(Some(sets));
        }
        universe
    }

    /// Which layer this universe's states are
    #[must_use]
    pub const fn layer_of(&self) -> Layer {
        self.layer
    }

    /// The universe of a layer: this one for the base, or its key-card layer,
    /// built the first time
    ///
    /// # Panics
    ///
    /// Asked of a key-card layer for anything but itself.
    #[must_use]
    pub fn layer(&self, layer: Layer) -> &Self {
        if layer == self.layer {
            return self;
        }
        assert_eq!(self.layer, Layer::Base, "layers are reached from the base");
        match layer {
            Layer::Base => self,
            Layer::KeyCards(trumps) => {
                let slot = usize::from(trumps == Suit::Spades);
                self.key_cards.0[slot].get_or_init(|| self.build_key_cards(trumps))
            }
            Layer::Controls => self.controls.0.get_or_init(|| self.build_controls()),
        }
    }

    /// Every controls state: each base state with every holding of the
    /// four aces and kings
    fn build_controls(&self) -> Self {
        let mut states = Vec::new();
        for lengths in all_lengths() {
            let roles = roles(lengths);
            // (hcp, stoppers, upgrade half points capped, aces, kings) so far
            let mut partial: Vec<(u8, u8, u8, u8, u8)> = vec![(0, 0, 0, 0, 0)];
            for suit in Suit::ASC {
                let holdings = suit_holdings(lengths[suit as usize], STOPPER_SUITS.contains(&suit), roles[suit as usize]);
                let bit = 1 << suit as u8;
                let mut next: Vec<(u8, u8, u8, u8, u8)> = partial
                    .iter()
                    .flat_map(|&(hcp, stoppers, halves, aces, kings)| {
                        holdings.iter().map(move |&(points, stop, more, ace, king, _)| {
                            (
                                hcp + points,
                                stoppers | u8::from(stop) << suit as u8,
                                (halves + more).min(MAX_HALVES),
                                if ace { aces | bit } else { aces },
                                if king { kings | bit } else { kings },
                            )
                        })
                    })
                    .collect();
                next.sort_unstable();
                next.dedup();
                partial = next;
            }
            states.extend(partial.into_iter().map(|(hcp, stoppers, halves, aces, kings)| HandState {
                hcp,
                lengths,
                stoppers,
                upgrade: upgrade_of(halves),
                keys: Keys::UNKNOWN,
                controls: Controls { aces, kings },
            }));
        }
        states.sort_unstable();
        states.dedup();
        #[allow(clippy::cast_possible_truncation, reason = "the base has fewer than 2^32 states")]
        let base_of =
            states.iter().map(|state| self.index(&state.base()).expect("every controls state refines a base one") as u32).collect();
        Self::of_states(states, Layer::Controls, base_of)
    }

    /// Every key-card state for a major as trumps: each base state with
    /// every holding of aces and that major's king and queen
    fn build_key_cards(&self, trumps: Suit) -> Self {
        let tracked = Keys::tracked_for(trumps);
        let mut states = Vec::new();
        for lengths in all_lengths() {
            let roles = roles(lengths);
            // (hcp, stoppers, upgrade half points capped, aces, honours) so far
            let mut partial: Vec<(u8, u8, u8, u8, u8)> = vec![(0, 0, 0, 0, 0)];
            for suit in Suit::ASC {
                let holdings = suit_holdings(lengths[suit as usize], STOPPER_SUITS.contains(&suit), roles[suit as usize]);
                let bits = if suit == trumps { Keys::bits(suit) } else { None };
                let mut next: Vec<(u8, u8, u8, u8, u8)> = partial
                    .iter()
                    .flat_map(|&(hcp, stoppers, halves, aces, honours)| {
                        holdings.iter().map(move |&(points, stop, more, ace, king, queen)| {
                            let mut honours = honours;
                            if let Some((king_bit, queen_bit)) = bits {
                                if king {
                                    honours |= king_bit;
                                }
                                if queen {
                                    honours |= queen_bit;
                                }
                            }
                            (
                                hcp + points,
                                stoppers | u8::from(stop) << suit as u8,
                                (halves + more).min(MAX_HALVES),
                                aces + u8::from(ace),
                                honours,
                            )
                        })
                    })
                    .collect();
                next.sort_unstable();
                next.dedup();
                partial = next;
            }
            states.extend(partial.into_iter().map(|(hcp, stoppers, halves, aces, honours)| HandState {
                hcp,
                lengths,
                stoppers,
                upgrade: upgrade_of(halves),
                keys: Keys { aces, honours, tracked },
                controls: Controls::UNKNOWN,
            }));
        }
        states.sort_unstable();
        states.dedup();
        #[allow(clippy::cast_possible_truncation, reason = "the base has fewer than 2^32 states")]
        let base_of =
            states.iter().map(|state| self.index(&state.base()).expect("every key-card state refines a base one") as u32).collect();
        Self::of_states(states, Layer::KeyCards(trumps), base_of)
    }

    /// A base set in a key-card layer: every state of its hands there
    #[must_use]
    pub fn lift(&self, set: &StateSet, to: Layer) -> StateSet {
        let layer = self.layer(to);
        let mut lifted = layer.none();
        for (index, base) in layer.base_of.iter().enumerate() {
            if set.contains(*base as usize) {
                lifted.0[index / 64] |= 1 << (index % 64);
            }
        }
        lifted
    }

    /// A key-card layer's set in the base: the base states of its hands
    #[must_use]
    pub fn project(&self, set: &StateSet, from: Layer) -> StateSet {
        let layer = self.layer(from);
        let mut projected = self.none();
        for index in set.indices() {
            let base = layer.base_of[index] as usize;
            projected.0[base / 64] |= 1 << (base % 64);
        }
        projected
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
        let key = format!("{}\0{}", abstraction.name, abstraction.classes.join("\0"));
        if let Some(sets) = self.class_sets.0.read().expect("the cache lock is never poisoned").get(&key) {
            return sets.clone();
        }
        let mut sets = vec![self.none(); abstraction.classes.len()];
        for (index, state) in self.states.iter().enumerate() {
            if let Some(class) = abstraction.classify(state) {
                sets[class].0[index / 64] |= 1 << (index % 64);
            }
        }
        let sets = std::sync::Arc::new(sets);
        self.class_sets.0.write().expect("the cache lock is never poisoned").insert(key, sets.clone());
        sets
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
        StateSet(words)
    }

    /// The empty set
    #[must_use]
    pub fn none(&self) -> StateSet {
        StateSet(vec![0; self.len().div_ceil(64)])
    }

    /// The set of states satisfying a test
    #[must_use]
    pub fn set_where(&self, test: impl Fn(&HandState) -> bool) -> StateSet {
        let mut set = StateSet(vec![0; self.len().div_ceil(64)]);

        for (index, state) in self.states.iter().enumerate() {
            if test(state) {
                set.0[index / 64] |= 1 << (index % 64);
            }
        }
        set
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
            if let Layer::KeyCards(trumps) = self.layer {
                self.within_key_cards(knowledge, Keys::tracked_for(trumps), &mut dirty);
            }
            if let Some(cards) = self.control_sets.as_ref() {
                within_cards(knowledge, cards, &mut dirty);
            }
            if !dirty.contains(&true) {
                return;
            }
            for seat in (0..4).filter(|seat| dirty[*seat]) {
                bounds[seat] = self.bounds(&knowledge[seat]);
            }
        }
    }

    /// The key-card layer's part of [`within_deal`](Self::within_deal): four
    /// aces between the hands, and each king and queen in exactly one
    ///
    /// Only the honours the layer tracks: the others are in no state.
    fn within_key_cards(&self, knowledge: &mut [StateSet; 4], tracked: u8, dirty: &mut [bool; 4]) {
        let Some((aces, honours)) = self.key_sets.as_ref() else { return };
        // Per seat: fewest and most aces, honour bits every hand holds, bits some hand holds
        #[allow(clippy::cast_possible_truncation, reason = "at most four aces, four honour bits")]
        let summary: Vec<Option<(u8, u8, u8, u8)>> = knowledge
            .iter()
            .map(|hands| {
                let held: Vec<u8> = (0..5).filter(|n| hands.intersects(&aces[*n])).map(|n| n as u8).collect();
                let (low, high) = (*held.first()?, *held.last()?);
                let all = (0..4).filter(|bit| hands.is_subset(&honours[*bit])).fold(0, |bits, bit| bits | 1 << bit);
                let any = (0..4).filter(|bit| hands.intersects(&honours[*bit])).fold(0, |bits, bit| bits | 1 << bit);
                Some((low, high, all, any))
            })
            .collect();
        for (seat, hands) in knowledge.iter_mut().enumerate() {
            let others: Vec<(u8, u8, u8, u8)> = (0..4).filter(|other| *other != seat).filter_map(|other| summary[other]).collect();
            if others.len() < 3 {
                continue;
            }
            let fewest: u8 = others.iter().map(|other| other.0).sum();
            let most: u8 = others.iter().map(|other| other.1).sum();
            let (low, high) = (4u8.saturating_sub(most), 4u8.saturating_sub(fewest));
            let held_elsewhere = others.iter().fold(0, |bits, other| bits | other.2);
            let possible_elsewhere = others.iter().fold(0, |bits, other| bits | other.3);
            let mut kept = (low..=high).fold(self.none(), |set, n| set.or(&aces[usize::from(n)])).and(hands);
            for (bit, holding) in honours.iter().enumerate() {
                if tracked >> bit & 1 == 0 {
                    continue;
                }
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

    /// The HCP and length ranges of a set, in one pass
    fn bounds(&self, hands: &StateSet) -> Option<Bounds> {
        if hands.is_empty() {
            return None;
        }
        Some(Bounds {
            hcp: span(hands, &self.hcp_at_most),
            lengths: core::array::from_fn(|suit| span(hands, &self.length_at_most[suit])),
        })
    }

    /// The total points range and the length range in each suit
    /// ([`Suit::ASC`] order) of a set, or `None` if it's empty: quicker than
    /// a [`summary`](Self::summary), with no shapes
    #[must_use]
    pub fn ranges(&self, hands: &StateSet) -> Option<Ranges> {
        self.bounds(hands).map(|bounds| (span(hands, &self.points_at_most), bounds.lengths))
    }

    /// The fewest cards in a suit among a set's states, or `None` if it's
    /// empty: the low end of [`ranges`](Self::ranges), alone
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "at most 13")]
    pub fn shortest(&self, hands: &StateSet, suit: Suit) -> Option<u8> {
        if hands.is_empty() {
            return None;
        }
        Some(self.length_at_most[suit as usize].partition_point(|below| !hands.intersects(below)) as u8)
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

/// The controls layer's part of [`Universe::within_deal`]: each ace and
/// king in exactly one hand
fn within_cards(knowledge: &mut [StateSet; 4], cards: &[StateSet], dirty: &mut [bool; 4]) {
    // Per seat: the cards every hand holds, and the cards some hand holds
    let summary: Vec<Option<(u32, u32)>> = knowledge
        .iter()
        .map(|hands| {
            if hands.is_empty() {
                return None;
            }
            let all = (0..cards.len()).filter(|bit| hands.is_subset(&cards[*bit])).fold(0, |bits, bit| bits | 1 << bit);
            let any = (0..cards.len()).filter(|bit| hands.intersects(&cards[*bit])).fold(0, |bits, bit| bits | 1 << bit);
            Some((all, any))
        })
        .collect();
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
struct Bounds {
    hcp: (u8, u8),
    lengths: [(u8, u8); 4],
}

/// A set of states of one [`Universe`]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StateSet(Vec<u64>);

/// How a set is stored on disk, pooled by [`crate::cache`]: each set once,
/// whichever way is smallest
pub(crate) mod pool {
    use super::StateSet;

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
            let mut runs: Vec<(u32, u64)> = Vec::new();
            for &word in &set.0 {
                match runs.last_mut() {
                    Some((count, last)) if *last == word => *count += 1,
                    _ => runs.push((1, word)),
                }
            }
            let words = u32::try_from(set.0.len()).expect("fewer than 2^32 words");
            let ones: usize = set.0.iter().map(|word| word.count_ones() as usize).sum();
            let bits = set.0.len() * 64;
            // Roughly: a run costs about ten bytes, a gap one or two.
            if runs.len() * 10 <= ones.min(bits - ones) * 2 {
                return Self::Runs(runs);
            }
            let gaps = |invert: bool| {
                let mut gaps = Vec::new();
                let mut last = 0;
                for (at, &word) in set.0.iter().enumerate() {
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
                StateSet(set)
            };
            match self {
                Self::Runs(runs) => {
                    let mut words = Vec::with_capacity(runs.iter().map(|(count, _)| *count as usize).sum());
                    for (count, word) in runs {
                        words.extend(core::iter::repeat_n(word, count as usize));
                    }
                    StateSet(words)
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

impl StateSet {
    /// The states in both sets
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self(self.0.iter().zip(&other.0).map(|(a, b)| a & b).collect())
    }

    /// Whether the sets share a state
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.0.iter().zip(&other.0).any(|(a, b)| a & b != 0)
    }

    /// Whether every state here is also in the other set
    #[must_use]
    pub fn is_subset(&self, other: &Self) -> bool {
        self.0.iter().zip(&other.0).all(|(a, b)| a & !b == 0)
    }

    /// The states in either set
    #[must_use]
    pub fn or(&self, other: &Self) -> Self {
        Self(self.0.iter().zip(&other.0).map(|(a, b)| a | b).collect())
    }

    /// The states in this set but not the other
    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        Self(self.0.iter().zip(&other.0).map(|(a, b)| a & !b).collect())
    }

    /// Remove the state at this position
    pub fn remove(&mut self, index: usize) {
        self.0[index / 64] &= !(1 << (index % 64));
    }

    /// Whether the set has no states
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&word| word == 0)
    }

    /// Number of states
    #[must_use]
    pub fn count(&self) -> usize {
        self.0.iter().map(|word| word.count_ones() as usize).sum()
    }

    /// Whether the set holds the state at this position
    #[must_use]
    pub fn contains(&self, index: usize) -> bool {
        self.0[index / 64] >> (index % 64) & 1 == 1
    }

    /// Positions of the states in the set
    pub fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(word_index, &word)| {
            let mut rest = word;
            core::iter::from_fn(move || {
                (rest != 0).then(|| {
                    let bit = rest.trailing_zeros() as usize;
                    rest &= rest - 1;
                    word_index * 64 + bit
                })
            })
        })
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
    fn the_key_card_layer_refines_the_base_exactly() {
        let universe = Universe::new();
        let spades = Layer::KeyCards(Suit::Spades);
        let layer = universe.layer(spades);
        assert_eq!(layer.layer_of(), spades);
        assert!(layer.len() > universe.len());
        assert_eq!(layer.len(), 242_069);
        // Lifting then projecting gives back the set.
        let strong = universe.set_where(|state| state.hcp >= 20);
        assert_eq!(universe.convert(&universe.convert(&strong, Layer::Base, spades), spades, Layer::Base), strong);
        // A real hand is in both, with its key cards in the layer.
        let state = HandState::of("AK32.KQ2.A32.432".parse().unwrap()).unwrap();
        assert!(universe.index(&state).is_some());
        let refined = layer.state(layer.index(&state).unwrap());
        assert_eq!(refined.key_cards(Suit::Spades), Some(3)); // two aces and the king
        assert_eq!(refined.key_cards(Suit::Hearts), None); // the spades layer doesn't track hearts
        assert_eq!(state.holds_queen(Suit::Hearts), Some(true)); // a real hand tracks both
        assert_eq!(universe.state(universe.index(&state).unwrap()).keys(), None);
    }

    #[test]
    fn the_deal_holds_four_aces() {
        let universe = Universe::new();
        let layer = universe.layer(Layer::KeyCards(Suit::Hearts));
        let aces = |n: u8| layer.set_where(|state| state.aces() == Some(n));
        // Three aces here leaves partner one at most.
        let mut knowledge = [aces(3), layer.all(), layer.all(), layer.all()];
        layer.within_deal(&mut knowledge);
        assert!(layer.iter(&knowledge[2]).all(|state| state.aces().unwrap() <= 1));
    }

    #[test]
    fn universe_has_exactly_the_reachable_states() {
        let universe = Universe::new();
        // 15,152 by HCP and lengths, 26,630 split by short major stoppers,
        // then by the upgrade to total points.
        assert_eq!(universe.len(), 52_072);
        let summary = universe.summary(&universe.all()).unwrap();
        assert_eq!(summary.hcp, (0, MAX_HCP));
        assert_eq!(summary.points, (0, MAX_POINTS));
    }

    #[test]
    fn every_dealt_hand_is_in_every_layer() {
        use rand::SeedableRng;
        let universe = Universe::new();
        let layers = [Layer::KeyCards(Suit::Hearts), Layer::KeyCards(Suit::Spades)].map(|layer| universe.layer(layer));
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
        let state = |hcp, lengths| universe.index(&HandState { hcp, lengths, stoppers: 0, upgrade: 0, keys: Keys::UNKNOWN, controls: Controls::UNKNOWN });

        // 13 spades are all four honors (and three voids, the most upgrade),
        // and 37 HCP needs a 4-3-3-3.
        let solid = |upgrade| universe.index(&HandState { hcp: 10, lengths: [0, 0, 0, 13], stoppers: 0, upgrade, keys: Keys::UNKNOWN, controls: Controls::UNKNOWN });
        assert!(solid(3).is_some());
        assert!(solid(2).is_none());
        assert!(state(11, [0, 0, 0, 13]).is_none());
        assert!(state(9, [0, 0, 0, 13]).is_none());
        // Three hearts holding AKQ stop them.
        assert!(state(37, [3, 3, 3, 4]).is_none());
        assert!(universe.index(&HandState { hcp: 37, lengths: [3, 3, 3, 4], stoppers: 1 << Suit::Hearts as u8, upgrade: 0, keys: Keys::UNKNOWN, controls: Controls::UNKNOWN }).is_some());
        assert!(state(37, [2, 3, 4, 4]).is_none());

        // A singleton spade stopper is the ace: 4 HCP at least.
        let stopped = |hcp, lengths| universe.index(&HandState { hcp, lengths, stoppers: 1 << Suit::Spades as u8, upgrade: 0, keys: Keys::UNKNOWN, controls: Controls::UNKNOWN });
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
