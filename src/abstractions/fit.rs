//! Partnership fit: a fact about two hands, which neither holds alone.

use super::state::{StateSet, Universe};
use contract_bridge::Suit;
use core::fmt;

/// A combination of lengths that makes a fit, longer side first
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FitKind {
    /// Length needed on the long side
    pub long: u8,
    /// Length needed on the short side
    pub short: u8,
}

/// (4+,4+)
pub const FOUR_FOUR: FitKind = FitKind { long: 4, short: 4 };
/// (5+,3+)
pub const FIVE_THREE: FitKind = FitKind { long: 5, short: 3 };
/// (6+,2+)
pub const SIX_TWO: FitKind = FitKind { long: 6, short: 2 };

/// The fits we look for.  Length bands and claims derive from this list.
pub const FIT_KINDS: [FitKind; 3] = [FOUR_FOUR, FIVE_THREE, SIX_TWO];

impl fmt::Display for FitKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.long, self.short)
    }
}

impl FitKind {
    /// Whether these lengths make this fit with `this` on the long side
    #[must_use]
    pub const fn sided(self, this: u8, other: u8) -> bool {
        this >= self.long && other >= self.short
    }

    /// Whether the two sides are the same, as in 4-4
    #[must_use]
    pub const fn is_symmetric(self) -> bool {
        self.long == self.short
    }
}

/// Whether two lengths make any fit, either way round
#[must_use]
pub fn is_fit(a: u8, b: u8) -> bool {
    FIT_KINDS.iter().any(|kind| kind.sided(a, b) || kind.sided(b, a))
}

/// The lengths at which a suit changes what fits it can join, ascending
#[must_use]
pub fn length_thresholds() -> Vec<u8> {
    let mut thresholds: Vec<u8> = FIT_KINDS.iter().flat_map(|kind| [kind.long, kind.short]).collect();
    thresholds.sort_unstable();
    thresholds.dedup();
    thresholds
}

/// What two sets of hands say about a sided fit
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitStatus {
    /// Every pair of hands has it
    Proven,
    /// No pair of hands has it
    Denied,
    /// Some pairs have it and some don't
    Open,
}

/// Status of a fit in a suit, with `this` on the long side
///
/// Fits only grow with length, so the shortest and longest holdings decide it.
/// The two hands are bounded independently, so `Open` may be reported where
/// sharing 13 cards in the suit would strictly rule the fit out.
#[must_use]
pub fn sided_status(
    universe: &Universe,
    this: &StateSet,
    other: &StateSet,
    suit: Suit,
    kind: FitKind,
) -> FitStatus {
    let lengths = |set| universe.iter(set).map(|state| state.len(suit));
    let bounds = |set| (lengths(set).min().unwrap_or(0), lengths(set).max().unwrap_or(0));
    let (this_min, this_max) = bounds(this);
    let (other_min, other_max) = bounds(other);

    if kind.sided(this_min, other_min) {
        FitStatus::Proven
    } else if kind.sided(this_max, other_max) {
        FitStatus::Open
    } else {
        FitStatus::Denied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_are_the_three_listed_kinds_either_way_round() {
        for (a, b) in [(4, 4), (5, 3), (3, 5), (6, 2), (2, 6), (7, 2)] {
            assert!(is_fit(a, b), "{a}-{b}");
        }
        for (a, b) in [(4, 3), (5, 2), (6, 1), (7, 0), (7, 1), (8, 0)] {
            assert!(!is_fit(a, b), "{a}-{b}");
        }
    }

    #[test]
    fn thresholds_follow_the_fit_kinds() {
        assert_eq!(length_thresholds(), [2, 3, 4, 5, 6]);
    }
}
