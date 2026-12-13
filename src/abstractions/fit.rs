//! Partnership fit: a fact about two hands, which neither holds alone.
//!
//! A hand only knows its own lengths.  A sided fit pairs a length on my side
//! with one on partner's, so "me 5-3" is me with 5+ and partner with 3+.

use super::knowledge::Status;
use super::state::{StateSet, Universe};
use contract_bridge::Suit;
use core::fmt;

/// A fit seen from one side: lengths needed here and opposite
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct SidedFit {
    /// Length needed in this hand
    pub me: u8,
    /// Length needed in partner's hand
    pub partner: u8,
}

/// Me 6+, partner 2+
pub const SIX_TWO: SidedFit = SidedFit { me: 6, partner: 2 };
/// Me 5+, partner 3+
pub const FIVE_THREE: SidedFit = SidedFit { me: 5, partner: 3 };
/// Me 4+, partner 4+
pub const FOUR_FOUR: SidedFit = SidedFit { me: 4, partner: 4 };
/// Me 3+, partner 5+
pub const THREE_FIVE: SidedFit = SidedFit { me: 3, partner: 5 };
/// Me 2+, partner 6+
pub const TWO_SIX: SidedFit = SidedFit { me: 2, partner: 6 };

/// Every sided fit.  Length bands and claims derive from this list.
pub const SIDED_FITS: [SidedFit; 5] = [SIX_TWO, FIVE_THREE, FOUR_FOUR, THREE_FIVE, TWO_SIX];

impl SidedFit {
    /// Whether these lengths make this fit
    #[must_use]
    pub const fn holds(self, me: u8, partner: u8) -> bool {
        me >= self.me && partner >= self.partner
    }

    /// The same fit seen from partner's side
    #[must_use]
    pub const fn mirror(self) -> Self {
        Self {
            me: self.partner,
            partner: self.me,
        }
    }
}

impl fmt::Display for SidedFit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.me, self.partner)
    }
}

/// Whether two lengths make any fit
#[must_use]
pub fn is_fit(me: u8, partner: u8) -> bool {
    SIDED_FITS.iter().any(|kind| kind.holds(me, partner))
}

/// Whether two lengths in trumps make an acceptable part score: 6-0, 5-2 or
/// 4-4 or better, either way round (4-3 and 5-1 are not)
#[must_use]
pub const fn is_acceptable(me: u8, partner: u8) -> bool {
    let (long, short) = if me >= partner { (me, partner) } else { (partner, me) };
    long >= 6 || (long >= 5 && short >= 2) || short >= 4
}

/// Cards a partnership needs in a suit for a fit
pub const FIT_LENGTH: u8 = 8;

/// The lengths at which a hand changes which fits it can join, ascending
///
/// A sided fit needs one of its own lengths, and a combined fit needs whatever
/// partner's minimum leaves short of [`FIT_LENGTH`]: so every length from 1.
#[must_use]
pub fn length_thresholds() -> Vec<u8> {
    let mut thresholds: Vec<u8> = SIDED_FITS.iter().map(|kind| kind.me).chain(1..=FIT_LENGTH).collect();
    thresholds.sort_unstable();
    thresholds.dedup();
    thresholds
}

/// Status of a sided fit in a suit between two sets of hands
///
/// Fits only grow with length, so the shortest and longest holdings decide it.
/// The two hands are bounded independently, so `Open` may be reported where
/// sharing 13 cards in the suit would strictly rule the fit out.
#[must_use]
pub fn sided_status(
    universe: &Universe,
    me: &StateSet,
    partner: &StateSet,
    suit: Suit,
    kind: SidedFit,
) -> Status {
    let bounds = |set| {
        let lengths = || universe.iter(set).map(|state| state.len(suit));
        (lengths().min().unwrap_or(0), lengths().max().unwrap_or(0))
    };
    let (me_min, me_max) = bounds(me);
    let (partner_min, partner_max) = bounds(partner);

    if kind.holds(me_min, partner_min) {
        Status::Proven
    } else if kind.holds(me_max, partner_max) {
        Status::Open
    } else {
        Status::Denied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_are_the_listed_kinds_from_either_side() {
        for (me, partner) in [(4, 4), (5, 3), (3, 5), (6, 2), (2, 6), (7, 2)] {
            assert!(is_fit(me, partner), "{me}-{partner}");
        }
        for (me, partner) in [(4, 3), (5, 2), (6, 1), (7, 0), (7, 1), (8, 0)] {
            assert!(!is_fit(me, partner), "{me}-{partner}");
        }
    }

    #[test]
    fn every_kind_has_its_mirror_in_the_list() {
        for kind in SIDED_FITS {
            assert!(SIDED_FITS.contains(&kind.mirror()), "{kind}");
        }
    }

    #[test]
    fn thresholds_follow_the_fit_kinds() {
        assert_eq!(length_thresholds(), [1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
