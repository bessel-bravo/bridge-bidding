//! Private abstractions: facts a player knows from their own hand.

use contract_bridge::eval::{self, HandEvaluator, SimpleEvaluator};
use contract_bridge::{Hand, Suit};
use core::fmt;
use thiserror::Error;

/// Broad shape category, derived from the sorted pattern
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeClass {
    /// 4333, 4432, 5332
    Balanced,
    /// 5422, 6322
    SemiBalanced,
    /// Everything else
    Unbalanced,
}

impl fmt::Display for ShapeClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Balanced => "balanced",
            Self::SemiBalanced => "semi-balanced",
            Self::Unbalanced => "unbalanced",
        })
    }
}

/// Error returned when facts are requested for an incomplete hand
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[error("expected a 13-card hand, got {0} cards")]
pub struct WrongCardCount(pub usize);

/// Facts about a single 13-card hand
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandFacts {
    /// High card points
    pub hcp: u8,
    /// Losing trick count
    pub ltc: u8,
    /// New losing trick count
    pub nltc: f64,
    /// Suit lengths, indexed in [`Suit::ASC`] order; see [`HandFacts::len`]
    lengths: [u8; 4],
    /// Suit lengths sorted longest first, e.g. `[5, 3, 3, 2]`
    pub pattern: [u8; 4],
    /// Broad shape category
    pub shape_class: ShapeClass,
}

impl HandFacts {
    /// Compute the facts for a hand
    ///
    /// # Errors
    ///
    /// When the hand does not hold exactly 13 cards, since shape and
    /// evaluation are meaningless for a partial hand.
    pub fn new(hand: Hand) -> Result<Self, WrongCardCount> {
        if hand.len() != 13 {
            return Err(WrongCardCount(hand.len()));
        }

        // A suit of a 13-card hand holds at most 13 cards, so the cast is safe.
        #[allow(clippy::cast_possible_truncation)]
        let lengths = Suit::ASC.map(|suit| hand[suit].len() as u8);
        let mut pattern = lengths;
        pattern.sort_unstable_by(|a, b| b.cmp(a));

        Ok(Self {
            hcp: SimpleEvaluator(eval::hcp::<u8>).eval(hand),
            ltc: SimpleEvaluator(eval::ltc::<u8>).eval(hand),
            nltc: eval::NLTC.eval(hand),
            lengths,
            pattern,
            shape_class: classify(pattern),
        })
    }

    /// Length of a suit
    #[must_use]
    pub const fn len(&self, suit: Suit) -> u8 {
        self.lengths[suit as usize]
    }
}

fn classify(pattern: [u8; 4]) -> ShapeClass {
    match pattern {
        [4, 3, 3, 3] | [4, 4, 3, 2] | [5, 3, 3, 2] => ShapeClass::Balanced,
        [5, 4, 2, 2] | [6, 3, 2, 2] => ShapeClass::SemiBalanced,
        _ => ShapeClass::Unbalanced,
    }
}

impl fmt::Display for HandFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [s, h, d, c] = Suit::DESC.map(|suit| self.len(suit));
        let [a, b, x, y] = self.pattern;
        write!(
            f,
            "{:>2} HCP  LTC {}  NLTC {:.1}  {s}={h}={d}={c} ({a}{b}{x}{y}, {})",
            self.hcp, self.ltc, self.nltc, self.shape_class
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(hand: &str) -> HandFacts {
        HandFacts::new(hand.parse().unwrap()).unwrap()
    }

    #[test]
    fn evaluates_a_hand_counted_by_hand() {
        let facts = facts("AKQ2.KJ3.Q72.J54");
        assert_eq!(facts.hcp, 16);
        assert_eq!(facts.ltc, 7);
        assert!((facts.nltc - 7.5).abs() < f64::EPSILON);
        assert_eq!(facts.len(Suit::Spades), 4);
        assert_eq!(facts.len(Suit::Clubs), 3);
        assert_eq!(facts.pattern, [4, 3, 3, 3]);
    }

    #[test]
    fn lengths_follow_the_suits_not_the_string_position() {
        let facts = facts("A.KQ.JT9.8765432");
        assert_eq!(facts.len(Suit::Spades), 1);
        assert_eq!(facts.len(Suit::Hearts), 2);
        assert_eq!(facts.len(Suit::Diamonds), 3);
        assert_eq!(facts.len(Suit::Clubs), 7);
        assert_eq!(facts.pattern, [7, 3, 2, 1]);
    }

    #[test]
    fn classifies_every_pattern_family() {
        for (pattern, class) in [
            ([4, 3, 3, 3], ShapeClass::Balanced),
            ([4, 4, 3, 2], ShapeClass::Balanced),
            ([5, 3, 3, 2], ShapeClass::Balanced),
            ([5, 4, 2, 2], ShapeClass::SemiBalanced),
            ([6, 3, 2, 2], ShapeClass::SemiBalanced),
            ([4, 4, 4, 1], ShapeClass::Unbalanced),
            ([5, 4, 3, 1], ShapeClass::Unbalanced),
            ([7, 2, 2, 2], ShapeClass::Unbalanced),
            ([13, 0, 0, 0], ShapeClass::Unbalanced),
        ] {
            assert_eq!(classify(pattern), class, "{pattern:?}");
        }
    }

    #[test]
    fn rejects_a_partial_hand() {
        let hand = "AKQ.KJ3.Q72.J54".parse().unwrap();
        assert_eq!(HandFacts::new(hand), Err(WrongCardCount(12)));
    }
}
