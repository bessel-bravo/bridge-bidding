//! Private abstractions: facts a player knows from their own hand.

use contract_bridge::eval::{self, HandEvaluator, SimpleEvaluator};
use contract_bridge::{Hand, Suit};
use core::fmt;
use thiserror::Error;

/// Broad shape category.  Every pattern falls in exactly one (agreed
/// 2026-12-07): a description of the hand, for showing facts about it.
///
/// What bidding aims to show (a six-card suit, a second suit) are named
/// predicates instead ([`six_card_suit`](super::vocabulary::six_card_suit),
/// [`two_four_card_suits`](super::vocabulary::two_four_card_suits)), since
/// they cut across these classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShapeClass {
    /// 4-3-3-3, 4-4-3-2, 5-3-3-2
    Balanced,
    /// 4-4-4-1, 5-4-2-2, 5-4-3-1, 5-4-4-0, 5-5-2-1, 5-5-3-0
    Unbalanced,
    /// 6-3-2-2, 6-3-3-1, 6-4-2-1, 7-2-2-2, 7-3-2-1
    Long,
    /// 6-4-3-0, 6-5-1-1, 6-5-2-0, 6-6-1-0, 7-4-1-1, a seven-card suit with a
    /// void, and every 8+ ([`is_wow`])
    Wow,
}

impl ShapeClass {
    /// Every class, in declaration order
    pub const ALL: [Self; 4] = [Self::Balanced, Self::Unbalanced, Self::Long, Self::Wow];

    /// Classify a pattern sorted longest first
    #[must_use]
    pub const fn of(pattern: [u8; 4]) -> Self {
        if is_wow(pattern) {
            return Self::Wow;
        }
        match pattern {
            [4, 3, 3, 3] | [4, 4, 3, 2] | [5, 3, 3, 2] => Self::Balanced,
            [6..=13, _, _, _] => Self::Long,
            _ => Self::Unbalanced,
        }
    }
}

impl fmt::Display for ShapeClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Balanced => "balanced",
            Self::Unbalanced => "unbalanced",
            Self::Long => "long",
            Self::Wow => "wow",
        })
    }
}

/// Sort suit lengths longest first
#[must_use]
pub fn sorted_pattern(mut lengths: [u8; 4]) -> [u8; 4] {
    lengths.sort_unstable_by(|a, b| b.cmp(a));
    lengths
}

/// A six-card or longer suit with at least one other suit of 4+
#[must_use]
pub const fn is_second_suited(pattern: [u8; 4]) -> bool {
    pattern[0] >= 6 && pattern[1] >= 4
}

/// A wow shape: 8+; 7 with a four-card suit or a void; 6-5 or longer; or
/// 6-4 with a void
#[must_use]
pub const fn is_wow(pattern: [u8; 4]) -> bool {
    let void = pattern[3] == 0;
    pattern[0] >= 8
        || (pattern[0] == 7 && (pattern[1] >= 4 || void))
        || (pattern[0] == 6 && (pattern[1] >= 5 || (pattern[1] == 4 && void)))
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
        let pattern = sorted_pattern(lengths);

        Ok(Self {
            hcp: SimpleEvaluator(eval::hcp::<u8>).eval(hand),
            ltc: SimpleEvaluator(eval::ltc::<u8>).eval(hand),
            nltc: eval::NLTC.eval(hand),
            lengths,
            pattern,
            shape_class: ShapeClass::of(pattern),
        })
    }

    /// Length of a suit
    #[must_use]
    pub const fn len(&self, suit: Suit) -> u8 {
        self.lengths[suit as usize]
    }
}

impl fmt::Display for HandFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [s, h, d, c] = Suit::DESC.map(|suit| self.len(suit));
        let [a, b, x, y] = self.pattern;
        write!(
            f,
            "{:>2} HCP  LTC {}  NLTC {:.1}  {s}={h}={d}={c} ({a}{b}{x}{y}, {}",
            self.hcp, self.ltc, self.nltc, self.shape_class
        )?;
        if is_second_suited(self.pattern) {
            f.write_str(", 2nd-suited")?;
        }
        f.write_str(")")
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
    fn classifies_all_39_patterns_as_agreed() {
        use ShapeClass::{Balanced, Long, Unbalanced, Wow};
        let listed: [(&[[u8; 4]], ShapeClass); 4] = [
            (&[[4, 4, 3, 2], [5, 3, 3, 2], [4, 3, 3, 3]], Balanced),
            (&[[4, 4, 4, 1], [5, 4, 2, 2], [5, 4, 3, 1], [5, 4, 4, 0], [5, 5, 2, 1], [5, 5, 3, 0]], Unbalanced),
            (&[[6, 3, 2, 2], [6, 3, 3, 1], [6, 4, 2, 1], [7, 2, 2, 2], [7, 3, 2, 1]], Long),
            (&[[6, 4, 3, 0], [6, 5, 1, 1], [6, 5, 2, 0], [6, 6, 1, 0], [7, 4, 1, 1], [7, 6, 0, 0], [7, 5, 1, 0], [7, 4, 2, 0], [7, 3, 3, 0]], Wow),
        ];
        let patterns = crate::abstractions::vocabulary::patterns();
        assert_eq!(patterns.len(), 39);
        for pattern in patterns {
            // Every pattern is listed, but 8+, which is all wow.
            let expected = match listed.iter().find(|(listed, _)| listed.contains(&pattern)) {
                Some((_, class)) => *class,
                None => {
                    assert!(pattern[0] >= 8, "{pattern:?} isn't classified");
                    Wow
                }
            };
            assert_eq!(ShapeClass::of(pattern), expected, "{pattern:?}");
        }
    }

    #[test]
    fn second_suited_and_wow_overlap_as_defined() {
        for (pattern, second, wow) in [
            ([6, 3, 2, 2], false, false),
            ([6, 4, 2, 1], true, false),
            ([6, 5, 1, 1], true, true),
            ([7, 3, 2, 1], false, false),
            ([7, 4, 1, 1], true, true),
            ([8, 3, 1, 1], false, true),
            ([8, 4, 1, 0], true, true),
            ([6, 4, 3, 0], true, true),
            ([7, 3, 3, 0], false, true),
        ] {
            assert_eq!(is_second_suited(pattern), second, "{pattern:?}");
            assert_eq!(is_wow(pattern), wow, "{pattern:?}");
        }
    }

    #[test]
    fn rejects_a_partial_hand() {
        let hand = "AKQ.KJ3.Q72.J54".parse().unwrap();
        assert_eq!(HandFacts::new(hand), Err(WrongCardCount(12)));
    }
}
