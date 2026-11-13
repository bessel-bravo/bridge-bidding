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

/// Most honors a hand can hold: AKQ in each suit plus a jack
pub const MAX_HCP: u8 = 37;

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

/// A hand reduced to its HCP, exact suit lengths, and short-suit stoppers
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HandState {
    /// High card points
    pub hcp: u8,
    /// Suit lengths in [`Suit::ASC`] order
    lengths: [u8; 4],
    /// Bit per suit ([`Suit::ASC`] order): an honour stopper in a short
    /// holding of one of the [`STOPPER_SUITS`]
    stoppers: u8,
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
        Ok(Self { hcp, lengths, stoppers })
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
        write!(f, "{} HCP {s}={h}={d}={c}", self.hcp)?;
        for suit in Suit::DESC {
            if self.stoppers >> suit as u8 & 1 == 1 {
                write!(f, " {suit}stop")?;
            }
        }
        Ok(())
    }
}

/// HCP totals a suit of each length can hold, without and with an honour
/// stopper (the stopper half is empty unless `stoppers` and 1-3 cards)
///
/// A suit has 4 honors (A, K, Q, J as bits 0-3) and 9 other cards, which
/// bounds how few honors a long suit can hold.
fn suit_hcp_by_length(stoppers: bool) -> [[Vec<u8>; 2]; 14] {
    core::array::from_fn(|length| {
        let mut split: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
        for honors in 0u8..16 {
            let count = honors.count_ones() as usize;
            if count > length || length - count > 9 {
                continue;
            }
            let points = [4, 3, 2, 1]
                .iter()
                .enumerate()
                .filter(|(bit, _)| honors >> bit & 1 == 1)
                .map(|(_, points)| points)
                .sum();
            let stopped = honors & 1 == 1 || (honors & 2 == 2 && length >= 2) || (honors & 4 == 4 && length >= 3);
            let half = usize::from(stoppers && (1..=3).contains(&length) && stopped);
            split[half].push(points);
        }
        for totals in &mut split {
            totals.sort_unstable();
            totals.dedup();
        }
        split
    })
}

/// An HCP range, and a length range per suit in [`Suit::ASC`] order
pub type Ranges = ((u8, u8), [(u8, u8); 4]);

/// Every [`HandState`] an actual hand can have, in sorted order
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Universe {
    states: Vec<HandState>,
    class_sets: ClassSets,
    /// `hcp_at_most[h]`: the states with at most h HCP
    hcp_at_most: std::sync::Arc<Vec<StateSet>>,
    /// `length_at_most[suit][n]`: the states with at most n cards in the suit
    length_at_most: std::sync::Arc<[Vec<StateSet>; 4]>,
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

impl Default for Universe {
    fn default() -> Self {
        Self::new()
    }
}

impl Universe {
    /// Enumerate every reachable state
    #[must_use]
    pub fn new() -> Self {
        let plain = suit_hcp_by_length(false);
        let tracked = suit_hcp_by_length(true);
        let mut states = Vec::new();

        for clubs in 0..=13u8 {
            for diamonds in 0..=13 - clubs {
                for hearts in 0..=13 - clubs - diamonds {
                    let spades = 13 - clubs - diamonds - hearts;
                    let lengths = [clubs, diamonds, hearts, spades];
                    // HCP totals so far, for each set of stopper bits
                    let mut totals: Vec<(u8, Vec<u8>)> = vec![(0, vec![0])];
                    for suit in Suit::ASC {
                        let by_length = if STOPPER_SUITS.contains(&suit) { &tracked } else { &plain };
                        let halves = &by_length[lengths[suit as usize] as usize];
                        totals = totals
                            .iter()
                            .flat_map(|(bits, sums)| {
                                halves.iter().enumerate().filter(|(_, half)| !half.is_empty()).map(
                                    move |(stopped, half)| {
                                        let mut next: Vec<u8> =
                                            sums.iter().flat_map(|a| half.iter().map(move |b| a + b)).collect();
                                        next.sort_unstable();
                                        next.dedup();
                                        (bits | u8::from(stopped == 1) << suit as u8, next)
                                    },
                                )
                            })
                            .collect();
                    }
                    for (stoppers, sums) in totals {
                        states.extend(sums.into_iter().map(|hcp| HandState { hcp, lengths, stoppers }));
                    }
                }
            }
        }
        states.sort_unstable();
        let mut universe = Self {
            states,
            class_sets: ClassSets::default(),
            hcp_at_most: std::sync::Arc::default(),
            length_at_most: std::sync::Arc::default(),
        };
        universe.hcp_at_most = std::sync::Arc::new((0..=40).map(|hcp| universe.set_where(|state| state.hcp <= hcp)).collect());
        universe.length_at_most = std::sync::Arc::new(Suit::ASC.map(|suit| {
            (0..=13).map(|length| universe.set_where(|state| state.len(suit) <= length)).collect()
        }));
        universe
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
    #[must_use]
    pub fn index(&self, state: &HandState) -> Option<usize> {
        self.states.binary_search(state).ok()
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
        loop {
            let bounds: Vec<Option<Bounds>> = knowledge.iter().map(|hands| self.bounds(hands)).collect();
            let mut changed = false;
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
                    changed = true;
                }
            }
            if !changed {
                return;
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

    /// The HCP range and the length range in each suit ([`Suit::ASC`]
    /// order) of a set, or `None` if it's empty: quicker than a
    /// [`summary`](Self::summary), with no shapes
    #[must_use]
    pub fn ranges(&self, hands: &StateSet) -> Option<Ranges> {
        self.bounds(hands).map(|bounds| (bounds.hcp, bounds.lengths))
    }

    /// Everything a set of states pins down, or `None` if it's empty
    #[must_use]
    pub fn summary(&self, set: &StateSet) -> Option<Summary> {
        let hcp = bounds(self.iter(set).map(|state| state.hcp))?;
        let lengths =
            Suit::ASC.map(|suit| bounds(self.iter(set).map(|state| state.len(suit))).unwrap_or((0, 0)));
        let shapes = ShapeClass::ALL
            .into_iter()
            .filter(|&shape| self.iter(set).any(|state| state.shape() == shape))
            .collect();
        Some(Summary { hcp, lengths, shapes })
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSet(Vec<u64>);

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
        range(f, self.hcp)?;
        f.write_str(" HCP")?;
        for suit in Suit::DESC {
            write!(f, "  {suit} ")?;
            range(f, self.length(suit))?;
        }
        let shapes: Vec<String> = self.shapes.iter().map(ToString::to_string).collect();
        write!(f, "  ({})", shapes.join(" / "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn universe_has_exactly_the_reachable_states() {
        let universe = Universe::new();
        // 15,152 by HCP and lengths, split by short major stoppers.
        assert_eq!(universe.len(), 26_630);
        assert_eq!(universe.summary(&universe.all()).unwrap().hcp, (0, MAX_HCP));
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
        let state = |hcp, lengths| universe.index(&HandState { hcp, lengths, stoppers: 0 });

        // 13 spades are all four honors, and 37 HCP needs a 4-3-3-3.
        assert!(state(10, [0, 0, 0, 13]).is_some());
        assert!(state(11, [0, 0, 0, 13]).is_none());
        assert!(state(9, [0, 0, 0, 13]).is_none());
        // Three hearts holding AKQ stop them.
        assert!(state(37, [3, 3, 3, 4]).is_none());
        assert!(universe.index(&HandState { hcp: 37, lengths: [3, 3, 3, 4], stoppers: 1 << Suit::Hearts as u8 }).is_some());
        assert!(state(37, [2, 3, 4, 4]).is_none());

        // A singleton spade stopper is the ace: 4 HCP at least.
        let stopped = |hcp, lengths| universe.index(&HandState { hcp, lengths, stoppers: 1 << Suit::Spades as u8 });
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
