//! The hidden base: every distinguishable hand, and sets of them.
//!
//! Rules never read this directly.  It's the ground truth the checker
//! enumerates, which turns "is this consistent?" into exact set arithmetic.
//! An abstraction can only see what a [`HandState`] records, so one needing
//! more (controls, say) means widening this type.

use super::private::{ShapeClass, WrongCardCount, sorted_pattern};
use contract_bridge::eval::{self, HandEvaluator, SimpleEvaluator};
use contract_bridge::{Hand, Suit};
use core::fmt;

/// Most honors a hand can hold: AKQ in each suit plus a jack
pub const MAX_HCP: u8 = 37;

/// A hand reduced to its HCP and exact suit lengths
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HandState {
    /// High card points
    pub hcp: u8,
    /// Suit lengths in [`Suit::ASC`] order
    lengths: [u8; 4],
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
        Ok(Self { hcp, lengths })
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
        write!(f, "{} HCP {s}={h}={d}={c}", self.hcp)
    }
}

/// HCP totals a suit of each length can hold
///
/// A suit has 4 honors and 9 other cards, which bounds how few honors a long
/// suit can hold.
fn suit_hcp_by_length() -> [Vec<u8>; 14] {
    core::array::from_fn(|length| {
        let mut totals: Vec<u8> = (0u8..16)
            .filter(|honors| {
                let count = honors.count_ones() as usize;
                count <= length && length - count <= 9
            })
            .map(|honors| {
                [4, 3, 2, 1]
                    .iter()
                    .enumerate()
                    .filter(|(bit, _)| honors >> bit & 1 == 1)
                    .map(|(_, points)| points)
                    .sum()
            })
            .collect();
        totals.sort_unstable();
        totals.dedup();
        totals
    })
}

/// Every [`HandState`] an actual hand can have, in sorted order
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Universe {
    states: Vec<HandState>,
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
        let by_length = suit_hcp_by_length();
        let mut states = Vec::new();

        for clubs in 0..=13u8 {
            for diamonds in 0..=13 - clubs {
                for hearts in 0..=13 - clubs - diamonds {
                    let spades = 13 - clubs - diamonds - hearts;
                    let lengths = [clubs, diamonds, hearts, spades];
                    let mut totals = vec![0u8];

                    for length in lengths {
                        totals = totals
                            .iter()
                            .flat_map(|a| by_length[length as usize].iter().map(move |b| a + b))
                            .collect();
                        totals.sort_unstable();
                        totals.dedup();
                    }
                    states.extend(totals.into_iter().map(|hcp| HandState { hcp, lengths }));
                }
            }
        }
        states.sort_unstable();
        Self { states }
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
        self.set_where(|_| true)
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

/// A set of states of one [`Universe`]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSet(Vec<u64>);

impl StateSet {
    /// The states in both sets
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self(self.0.iter().zip(&other.0).map(|(a, b)| a & b).collect())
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
        (0..self.0.len() * 64).filter(|&index| self.contains(index))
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
        assert_eq!(universe.len(), 15_152);
        assert_eq!(universe.summary(&universe.all()).unwrap().hcp, (0, MAX_HCP));
    }

    #[test]
    fn impossible_states_are_excluded() {
        let universe = Universe::new();
        let state = |hcp, lengths| universe.index(&HandState { hcp, lengths });

        // 13 spades are all four honors, and 37 HCP needs a 4-3-3-3.
        assert!(state(10, [0, 0, 0, 13]).is_some());
        assert!(state(11, [0, 0, 0, 13]).is_none());
        assert!(state(9, [0, 0, 0, 13]).is_none());
        assert!(state(37, [3, 3, 3, 4]).is_some());
        assert!(state(37, [2, 3, 4, 4]).is_none());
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
