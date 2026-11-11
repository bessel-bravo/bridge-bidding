//! The abstractions rules may read, and predicates over them.

use super::abstraction::Abstraction;
use super::fit::length_thresholds;
use super::private::{ShapeClass, is_second_suited, is_wow};
use super::state::{MAX_HCP, STOPPER_SUITS};
use crate::constraint::Pred;
use contract_bridge::Suit;
use core::ops::{Bound, RangeBounds};
use std::sync::Arc;

/// Personal HCP: one class per value
#[must_use]
pub fn hcp_abstraction() -> Arc<Abstraction> {
    let classes = (0..=MAX_HCP).map(|hcp| format!("{hcp} HCP")).collect();
    Arc::new(Abstraction::new("hcp", classes, |state| state.hcp as usize))
}

/// Shape kind: balanced, long, or unbalanced-unlong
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

fn long_subtype(name: &str, test: fn([u8; 4]) -> bool) -> Arc<Abstraction> {
    Arc::new(Abstraction::scoped(name, yes_no(), shape(ShapeClass::Long), move |state| {
        (state.shape() == ShapeClass::Long).then(|| usize::from(!test(state.pattern())))
    }))
}

/// 2nd-suited, defined only within long hands
#[must_use]
pub fn second_suited_abstraction() -> Arc<Abstraction> {
    long_subtype("2nd-suited", is_second_suited)
}

/// Wow shape, defined only within long hands
#[must_use]
pub fn wow_abstraction() -> Arc<Abstraction> {
    long_subtype("wow", is_wow)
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

/// Every abstraction in the vocabulary
#[must_use]
pub fn all() -> Vec<Arc<Abstraction>> {
    let mut all = vec![
        hcp_abstraction(),
        shape_abstraction(),
        pattern_abstraction(),
        second_suited_abstraction(),
        wow_abstraction(),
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

/// HCP in a range
#[must_use]
pub fn hcp(range: impl RangeBounds<u8>) -> Pred {
    let low = match range.start_bound() {
        Bound::Included(&low) => low,
        Bound::Excluded(&low) => low + 1,
        Bound::Unbounded => 0,
    };
    let high = match range.end_bound() {
        Bound::Included(&high) => high,
        Bound::Excluded(&high) => high - 1,
        Bound::Unbounded => MAX_HCP,
    };
    let label = match (low, high) {
        (0, high) => format!("{high}- HCP"),
        (low, MAX_HCP) => format!("{low}+ HCP"),
        (low, high) => format!("{low}-{high} HCP"),
    };
    Pred::classes(hcp_abstraction(), (low..=high).map(usize::from).collect(), label)
}

/// A shape kind
#[must_use]
pub fn shape(class: ShapeClass) -> Pred {
    Pred::classes(shape_abstraction(), vec![class as usize], class.to_string())
}

/// A long hand with a second suit
#[must_use]
pub fn second_suited() -> Pred {
    Pred::classes(second_suited_abstraction(), vec![0], "2nd-suited".to_owned())
}

/// A wow shape
#[must_use]
pub fn wow() -> Pred {
    Pred::classes(wow_abstraction(), vec![0], "wow shape".to_owned())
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
