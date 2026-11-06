//! The abstractions rules may read, and predicates over them.

use super::abstraction::Abstraction;
use super::fit::{FitKind, length_thresholds};
use super::private::{ShapeClass, is_second_suited, is_wow};
use super::state::MAX_HCP;
use crate::constraint::Pred;
use contract_bridge::Suit;
use core::ops::{Bound, RangeBounds};
use std::sync::Arc;

/// Which side of a fit a hand is on
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The longer holding
    Long,
    /// The shorter holding
    Short,
}

/// Personal HCP: one class per value
#[must_use]
pub fn hcp_abstraction() -> Arc<Abstraction> {
    let classes = (0..=MAX_HCP).map(|hcp| format!("{hcp} HCP")).collect();
    Arc::new(Abstraction::new("hcp", classes, |state| state.hcp as usize))
}

/// Personal shape: balanced, long, or unbalanced-unlong
#[must_use]
pub fn shape_abstraction() -> Arc<Abstraction> {
    let classes = ShapeClass::ALL.map(|shape| shape.to_string()).to_vec();
    Arc::new(Abstraction::new("shape", classes, |state| state.shape() as usize))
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

/// Which fits a holding can join in a suit: a band of lengths per suit
#[must_use]
pub fn fit_band_abstraction(suit: Suit) -> Arc<Abstraction> {
    let thresholds = length_thresholds();
    let mut classes = vec![format!("{suit} under {}", thresholds[0])];
    classes.extend(thresholds.iter().map(|length| format!("{suit} {length}")));
    if let Some(last) = classes.last_mut() {
        last.push('+');
    }

    Arc::new(Abstraction::new(format!("{suit} fit band"), classes, move |state| {
        thresholds.iter().filter(|&&length| state.len(suit) >= length).count()
    }))
}

/// Which of two suits is longer: a distinguisher for suit-specific rules
#[must_use]
pub fn suit_order_abstraction(a: Suit, b: Suit) -> Arc<Abstraction> {
    let classes = vec![format!("{a} longer"), format!("{a}={b}"), format!("{b} longer")];

    Arc::new(Abstraction::new(format!("{a} vs {b}"), classes, move |state| {
        match state.len(a).cmp(&state.len(b)) {
            core::cmp::Ordering::Greater => 0,
            core::cmp::Ordering::Equal => 1,
            core::cmp::Ordering::Less => 2,
        }
    }))
}

/// Every abstraction in the vocabulary, for checking
#[must_use]
pub fn all() -> Vec<Arc<Abstraction>> {
    let mut all = vec![
        hcp_abstraction(),
        shape_abstraction(),
        second_suited_abstraction(),
        wow_abstraction(),
        suit_order_abstraction(Suit::Spades, Suit::Hearts),
        suit_order_abstraction(Suit::Diamonds, Suit::Clubs),
    ];
    all.extend(Suit::DESC.map(fit_band_abstraction));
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

/// A shape class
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

/// A hand able to take this side of a fit in a suit
#[must_use]
pub fn fit_side(suit: Suit, kind: FitKind, side: Side) -> Pred {
    let needed = match side {
        Side::Long => kind.long,
        Side::Short => kind.short,
    };
    let thresholds = length_thresholds();
    let first = 1 + thresholds.iter().position(|&length| length == needed).unwrap_or(0);
    let side = match side {
        Side::Long => "long",
        Side::Short => "short",
    };
    Pred::classes(
        fit_band_abstraction(suit),
        (first..=thresholds.len()).collect(),
        format!("{suit} {needed}+ ({side} side of {kind})"),
    )
}

/// The first suit is longer than the second
#[must_use]
pub fn longer(a: Suit, b: Suit) -> Pred {
    Pred::classes(suit_order_abstraction(a, b), vec![0], format!("{a} longer than {b}"))
}

/// The first suit is at least as long as the second
#[must_use]
pub fn at_least_as_long(a: Suit, b: Suit) -> Pred {
    Pred::classes(suit_order_abstraction(a, b), vec![0, 1], format!("{a} at least as long as {b}"))
}
