//! The abstractions rules may read, and predicates over them.

use super::abstraction::Abstraction;
use super::fit::length_thresholds;
use super::private::{ShapeClass, is_second_suited};
use super::state::{MAX_POINTS, STOPPER_SUITS, SuitControl};
use crate::constraint::{Pred, any, named};
use contract_bridge::Suit;
use core::fmt;
use core::ops::{Bound, RangeBounds};
use std::sync::Arc;

/// Personal total points (HCP and the hand's upgrade, see
/// [`HandState::points`](super::state::HandState::points)): one class per
/// value.  Every strength condition reads these.
#[must_use]
pub fn points_abstraction() -> Arc<Abstraction> {
    let classes = (0..=MAX_POINTS).map(|points| format!("{points} TP")).collect();
    Arc::new(Abstraction::new("total points", classes, |state| usize::from(state.points())))
}

/// Shape kind: balanced, unbalanced, long or wow
#[must_use]
pub fn shape_abstraction() -> Arc<Abstraction> {
    let classes = ShapeClass::ALL.map(|shape| shape.to_string()).to_vec();
    Arc::new(Abstraction::new("shape kind", classes, |state| state.shape() as usize))
}

/// Every 13-card pattern, longest suit first, in descending order
#[must_use]
pub fn patterns() -> Vec<[u8; 4]> {
    let mut patterns = Vec::new();

    for a in (4..=13u8).rev() {
        for b in (0..=a.min(13 - a)).rev() {
            for c in (0..=b.min(13 - a - b)).rev() {
                let d = 13 - a - b - c;
                if d <= c {
                    patterns.push([a, b, c, d]);
                }
            }
        }
    }
    patterns
}

/// Shape: the exact pattern, like 4-4-3-2
#[must_use]
pub fn pattern_abstraction() -> Arc<Abstraction> {
    let all = patterns();
    let classes = all.iter().map(|[a, b, c, d]| format!("{a}-{b}-{c}-{d}")).collect();
    Arc::new(Abstraction::new("shape", classes, move |state| {
        let pattern = state.pattern();
        all.iter().position(|candidate| *candidate == pattern).unwrap_or_default()
    }))
}

fn yes_no() -> Vec<String> {
    vec!["yes".to_owned(), "no".to_owned()]
}

/// 2nd-suited (a 6+ suit and another of 4+), defined only within hands with
/// a six-card suit: long and wow
#[must_use]
pub fn second_suited_abstraction() -> Arc<Abstraction> {
    let six = |shape: ShapeClass| matches!(shape, ShapeClass::Long | ShapeClass::Wow);
    let scope = crate::constraint::any(vec![shape(ShapeClass::Long), shape(ShapeClass::Wow)]);
    Arc::new(Abstraction::scoped("2nd-suited", yes_no(), scope, move |state| {
        six(state.shape()).then(|| usize::from(!is_second_suited(state.pattern())))
    }))
}

/// Length of one suit, in the bands that decide which fits it can join
#[must_use]
pub fn length_abstraction(suit: Suit) -> Arc<Abstraction> {
    let thresholds = length_thresholds();
    let mut classes = vec![format!("{suit} 0-{}", thresholds[0] - 1)];
    classes.extend(thresholds.iter().map(|length| format!("{suit} {length}")));
    if let Some(last) = classes.last_mut() {
        last.push('+');
    }

    Arc::new(Abstraction::new(format!("{suit} length"), classes, move |state| {
        thresholds.iter().filter(|&&length| state.len(suit) >= length).count()
    }))
}

/// Whether a hand covers a suit for notrump: an A, Kx or Qxx, or 4+ cards
#[must_use]
pub fn stopper_abstraction(suit: Suit) -> Arc<Abstraction> {
    let classes = vec![format!("no {suit} stopper"), format!("{suit} stopper")];
    Arc::new(Abstraction::new(format!("{suit} stopper"), classes, move |state| usize::from(state.stops(suit))))
}

/// Which of two suits is longer, with the higher-ranking suit named first
#[must_use]
pub fn suit_order_abstraction(a: Suit, b: Suit) -> Arc<Abstraction> {
    let (high, low) = if a > b { (a, b) } else { (b, a) };
    let classes = vec![format!("{high} longer"), format!("{high}={low}"), format!("{low} longer")];

    Arc::new(Abstraction::new(format!("{high} vs {low}"), classes, move |state| {
        match state.len(high).cmp(&state.len(low)) {
            core::cmp::Ordering::Greater => 0,
            core::cmp::Ordering::Equal => 1,
            core::cmp::Ordering::Less => 2,
        }
    }))
}

/// The abstraction of this name, from every abstraction a rule can read:
/// the vocabulary, and the key-card and controls layers'
#[must_use]
pub fn find(name: &str) -> Option<Arc<Abstraction>> {
    static EVERY: std::sync::LazyLock<Vec<Arc<Abstraction>>> = std::sync::LazyLock::new(|| {
        let mut every = all();
        for suit in Suit::ASC {
            every.extend([key_cards_abstraction(suit), trump_queen_abstraction(suit), suit_control_abstraction(suit)]);
        }
        every.push(controls_abstraction());
        every
    });
    EVERY.iter().find(|abstraction| abstraction.name == name).cloned()
}

/// Every abstraction in the vocabulary
#[must_use]
pub fn all() -> Vec<Arc<Abstraction>> {
    let mut all = vec![
        points_abstraction(),
        shape_abstraction(),
        pattern_abstraction(),
        second_suited_abstraction(),
    ];
    all.extend(Suit::DESC.map(length_abstraction));
    all.extend(STOPPER_SUITS.map(stopper_abstraction));
    for (index, &high) in Suit::DESC.iter().enumerate() {
        for &low in &Suit::DESC[index + 1..] {
            all.push(suit_order_abstraction(high, low));
        }
    }
    all
}

/// Total points in a range
#[must_use]
pub fn points(range: impl RangeBounds<u8>) -> Pred {
    let low = match range.start_bound() {
        Bound::Included(&low) => low,
        Bound::Excluded(&low) => low + 1,
        Bound::Unbounded => 0,
    };
    let high = match range.end_bound() {
        Bound::Included(&high) => high,
        Bound::Excluded(&high) => high - 1,
        Bound::Unbounded => MAX_POINTS,
    };
    let label = match (low, high) {
        (0, high) => format!("{high}- TP"),
        (low, MAX_POINTS) => format!("{low}+ TP"),
        (low, high) => format!("{low}-{high} TP"),
    };
    Pred::classes(points_abstraction(), (low..=high).map(usize::from).collect(), label)
}

/// A total points range, as a block's parameter: from a minimum, up to a maximum
/// or open-ended
///
/// It's `Copy`, so nodes' `when` closures can keep it, and it's a range
/// ([`RangeBounds`]), so it goes wherever a range does: [`points`], or a
/// node's strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Points {
    /// The fewest total points
    pub min: u8,
    /// The most total points, if there's a limit
    pub max: Option<u8>,
}

impl Points {
    /// From `min` to `max`, both included
    #[must_use]
    pub const fn range(min: u8, max: u8) -> Self {
        Self { min, max: Some(max) }
    }

    /// From `min` up, with no limit
    #[must_use]
    pub const fn from(min: u8) -> Self {
        Self { min, max: None }
    }

    /// Up to `max`, from nothing
    #[must_use]
    pub const fn up_to(max: u8) -> Self {
        Self { min: 0, max: Some(max) }
    }

    /// The hands holding this many total points
    #[must_use]
    pub fn hands(self) -> Pred {
        points(self)
    }
}

impl RangeBounds<u8> for Points {
    fn start_bound(&self) -> Bound<&u8> {
        Bound::Included(&self.min)
    }

    fn end_bound(&self) -> Bound<&u8> {
        self.max.as_ref().map_or(Bound::Unbounded, Bound::Included)
    }
}

impl fmt::Display for Points {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.max {
            None => write!(f, "{}+", self.min),
            Some(max) if max == self.min => write!(f, "{max}"),
            Some(max) => write!(f, "{}-{max}", self.min),
        }
    }
}

/// Key cards for a major as trumps (the four aces and its king), in the
/// key-card layer only: base states aren't classified
#[must_use]
pub fn key_cards_abstraction(trumps: Suit) -> Arc<Abstraction> {
    let classes = (0..=5).map(|count| format!("{count} {trumps} key cards")).collect();
    Arc::new(Abstraction::scoped(format!("{trumps} key cards"), classes, crate::constraint::always(), move |state| {
        state.key_cards(trumps).map(usize::from)
    }))
}

/// Holding a major's queen, in the key-card layer only
#[must_use]
pub fn trump_queen_abstraction(trumps: Suit) -> Arc<Abstraction> {
    let classes = vec![format!("no {trumps}Q"), format!("{trumps}Q")];
    Arc::new(Abstraction::scoped(format!("{trumps} queen"), classes, crate::constraint::always(), move |state| {
        state.holds_queen(trumps).map(usize::from)
    }))
}

/// This many key cards (any of `counts`) for a major as trumps
#[must_use]
pub fn key_cards(trumps: Suit, counts: &[u8]) -> Pred {
    let label = format!("{} {trumps} key cards", counts.iter().map(ToString::to_string).collect::<Vec<_>>().join(" or "));
    Pred::classes(key_cards_abstraction(trumps), counts.iter().map(|count| usize::from(*count)).collect(), label)
}

/// Holding a major's queen
#[must_use]
pub fn trump_queen(trumps: Suit) -> Pred {
    Pred::classes(trump_queen_abstraction(trumps), vec![1], format!("{trumps}Q"))
}

/// Controls (A=2, K=1), 0-12, in the controls layer only: base states
/// aren't classified
#[must_use]
pub fn controls_abstraction() -> Arc<Abstraction> {
    let classes = (0..=12).map(|count| format!("{count} controls")).collect();
    Arc::new(Abstraction::scoped("controls", classes, crate::constraint::always(), |state| {
        state.control_count().map(usize::from)
    }))
}

/// This many controls (A=2, K=1), any of `counts`
#[must_use]
pub fn controls(counts: impl IntoIterator<Item = u8>) -> Pred {
    let counts: Vec<u8> = counts.into_iter().collect();
    let label = format!("{} controls", counts.iter().map(ToString::to_string).collect::<Vec<_>>().join(" or "));
    Pred::classes(controls_abstraction(), counts.iter().map(|count| usize::from(*count)).collect(), label)
}

/// How well a suit is controlled (none, second round, first round), in the
/// controls layer only
#[must_use]
pub fn suit_control_abstraction(suit: Suit) -> Arc<Abstraction> {
    let classes = vec![format!("no {suit} control"), format!("{suit} second-round control"), format!("{suit} first-round control")];
    Arc::new(Abstraction::scoped(format!("{suit} control"), classes, crate::constraint::always(), move |state| {
        state.suit_control(suit).map(|control| control as usize)
    }))
}

/// At least this control of a suit: first round (the ace or a void), or
/// second (also the king or a singleton)
#[must_use]
pub fn suit_control(suit: Suit, at_least: SuitControl) -> Pred {
    let classes = [SuitControl::Second, SuitControl::First].into_iter().filter(|c| *c >= at_least).map(|c| c as usize).collect();
    let label = match at_least {
        SuitControl::First => format!("{suit} first-round control"),
        _ => format!("{suit} second-round control"),
    };
    Pred::classes(suit_control_abstraction(suit), classes, label)
}

/// A shape kind
#[must_use]
pub fn shape(class: ShapeClass) -> Pred {
    Pred::classes(shape_abstraction(), vec![class as usize], class.to_string())
}

/// A wow shape: its own shape class
#[must_use]
pub fn wow() -> Pred {
    shape(ShapeClass::Wow)
}

// What bidding aims to show, across the shape classes (agreed 2026-12-07):
// like confirming a fit or inviting, these are aims, not descriptions.

/// A six-card or longer suit: long and wow hands
#[must_use]
pub fn six_card_suit() -> Pred {
    named("a six-card suit", any(Suit::DESC.map(|suit| at_least(suit, 6)).to_vec()))
}

/// Two suits of four or more cards
#[must_use]
pub fn two_four_card_suits() -> Pred {
    let pairs = Suit::DESC
        .iter()
        .enumerate()
        .flat_map(|(index, &high)| Suit::DESC[index + 1..].iter().map(move |&low| crate::constraint::all(vec![at_least(high, 4), at_least(low, 4)])))
        .collect();
    named("two four-card suits", any(pairs))
}

/// A stopper in a suit: an A, Kx or Qxx, or 4+ cards
///
/// Hands record honour stoppers only in the [`STOPPER_SUITS`]; in the
/// others, only length counts, as [`HandState::stops`](super::state::HandState::stops) does.
#[must_use]
pub fn stopper(suit: Suit) -> Pred {
    if STOPPER_SUITS.contains(&suit) {
        Pred::classes(stopper_abstraction(suit), vec![1], format!("{suit} stopper"))
    } else {
        crate::constraint::named(format!("{suit} stopper (length)"), at_least(suit, 4))
    }
}

/// At least this many cards in a suit
///
/// # Panics
///
/// When `length` isn't one of the band edges, since only those are
/// abstractions.  Use [`length_thresholds`] to see which are.
#[must_use]
pub fn at_least(suit: Suit, length: u8) -> Pred {
    let thresholds = length_thresholds();
    let band = thresholds
        .iter()
        .position(|&edge| edge == length)
        .unwrap_or_else(|| panic!("{length} is not a length band edge; edges are {thresholds:?}"));
    Pred::classes(
        length_abstraction(suit),
        (band + 1..=thresholds.len()).collect(),
        format!("{suit} {length}+"),
    )
}

/// Exactly this many cards in a suit
///
/// # Panics
///
/// When `length` isn't a band of its own: both it and one more must be band
/// edges, as 3 is (3 and 4) but 6 isn't (6+ is one band).
#[must_use]
pub fn exactly(suit: Suit, length: u8) -> Pred {
    let thresholds = length_thresholds();
    let band = thresholds
        .iter()
        .position(|&edge| edge == length)
        .filter(|_| thresholds.contains(&(length + 1)))
        .unwrap_or_else(|| panic!("{length} is not a band of its own; edges are {thresholds:?}"));
    Pred::classes(length_abstraction(suit), vec![band + 1], format!("{suit} exactly {length}"))
}

fn compare(a: Suit, b: Suit, a_classes: Vec<usize>, label: String) -> Pred {
    let classes = if a > b { a_classes } else { a_classes.iter().map(|class| 2 - class).collect() };
    Pred::classes(suit_order_abstraction(a, b), classes, label)
}

/// The first suit is longer than the second
#[must_use]
pub fn longer(a: Suit, b: Suit) -> Pred {
    compare(a, b, vec![0], format!("{a} longer than {b}"))
}

/// The first suit is at least as long as the second
#[must_use]
pub fn at_least_as_long(a: Suit, b: Suit) -> Pred {
    compare(a, b, vec![0, 1], format!("{a} at least as long as {b}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstractions::state::Universe;

    #[test]
    fn bidding_aims_cut_across_the_shape_classes() {
        let universe = Universe::new();
        let holds = |pred: &Pred, pattern: [u8; 4]| {
            universe.iter(&pred.set(&universe)).any(|state| state.pattern() == pattern)
        };
        let six = six_card_suit();
        let two = two_four_card_suits();
        for (pattern, six_card, two_four) in [
            ([6, 3, 2, 2], true, false),  // long
            ([6, 4, 2, 1], true, true),   // long
            ([6, 4, 3, 0], true, true),   // wow
            ([5, 4, 2, 2], false, true),  // unbalanced
            ([4, 4, 3, 2], false, true),  // balanced
            ([5, 3, 3, 2], false, false), // balanced
            ([8, 3, 1, 1], true, false),  // wow
        ] {
            assert_eq!(holds(&six, pattern), six_card, "{pattern:?}");
            assert_eq!(holds(&two, pattern), two_four, "{pattern:?}");
            assert_eq!(holds(&not_pred(&six), pattern), !six_card, "{pattern:?}");
        }
        assert_eq!(wow().to_string(), "wow");
    }

    fn not_pred(pred: &Pred) -> Pred {
        crate::constraint::not(pred.clone())
    }

    #[test]
    fn there_are_39_patterns_and_every_hand_has_one() {
        let universe = Universe::new();
        assert_eq!(patterns().len(), 39);
        for state in universe.iter(&universe.all()) {
            assert!(patterns().contains(&state.pattern()), "{state}");
        }
    }

    #[test]
    fn comparisons_read_the_same_whichever_suit_is_named_first() {
        let universe = Universe::new();
        let set = |pred: Pred| pred.set(&universe);

        assert_eq!(
            set(longer(Suit::Hearts, Suit::Spades)),
            universe.set_where(|s| s.len(Suit::Hearts) > s.len(Suit::Spades))
        );
        assert_eq!(
            set(at_least_as_long(Suit::Clubs, Suit::Diamonds)),
            universe.set_where(|s| s.len(Suit::Clubs) >= s.len(Suit::Diamonds))
        );
    }

    #[test]
    fn at_least_matches_the_lengths() {
        let universe = Universe::new();
        assert_eq!(
            at_least(Suit::Hearts, 5).set(&universe),
            universe.set_where(|s| s.len(Suit::Hearts) >= 5)
        );
    }

    #[test]
    fn exactly_matches_the_lengths() {
        let universe = Universe::new();
        assert_eq!(
            exactly(Suit::Hearts, 3).set(&universe),
            universe.set_where(|s| s.len(Suit::Hearts) == 3)
        );
        assert_eq!(exactly(Suit::Hearts, 3).to_string(), "♥ exactly 3");
    }

    #[test]
    #[should_panic(expected = "not a band of its own")]
    fn exactly_rejects_a_length_with_no_band_of_its_own() {
        let _ = exactly(Suit::Hearts, 8);
    }

    #[test]
    #[should_panic(expected = "not a length band edge")]
    fn at_least_rejects_a_length_with_no_band() {
        let _ = at_least(Suit::Hearts, 9);
    }
}
