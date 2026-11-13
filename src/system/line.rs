//! Auction lines: patterns matching the calls from the opening bid on.
//!
//! A line is written as calls separated by spaces, like `1M P 2M P P`.  Each
//! call is `P`, `X`, `XX`, or a level and a strain.  A strain is a fixed one
//! (`C`, `D`, `H`, `S`, `♣`, `♦`, `♥`, `♠`, or `N`/`NT` for notrump) or a
//! suit variable:
//!
//! - `m`: a minor, and `M`: a major;
//! - any other lowercase letter (`x`, `y`, ...): any suit.
//!
//! The same letter is the same suit wherever it appears, and different
//! letters are different suits.  So `1x P 1y` is any one-over-one response,
//! `1M P 2M` a single raise of a major, and `1m P 1M P 1N P P` a balancing
//! seat after a minor, a major response and a 1NT rebid.
//!
//! A line matches the whole auction from the opening bid to now: the calls
//! before the opening (passes) don't count, so a line serves every seat.

use contract_bridge::auction::Call;
use contract_bridge::{Strain, Suit};
use core::fmt;

/// A pattern of calls from the opening bid on
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    text: String,
    calls: Vec<Pattern>,
}

/// One call in a line
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pattern {
    Pass,
    Double,
    Redouble,
    Bid(u8, StrainPattern),
}

/// The strain of a bid in a line
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrainPattern {
    Fixed(Strain),
    /// A suit variable, by its letter
    Variable(char),
}

impl Line {
    /// Parse a line, such as `1M P 2M P P`
    ///
    /// # Panics
    ///
    /// If the line is malformed: lines are written in the system, so a bad
    /// one is a bug.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let calls = text.split_whitespace().map(|call| parse(call).unwrap_or_else(|| panic!("bad call {call:?} in line {text:?}"))).collect();
        Self { text: text.to_owned(), calls }
    }

    /// Whether these calls, from the opening bid on, follow the line
    #[must_use]
    pub fn matches(&self, calls: &[Call]) -> bool {
        self.calls.len() == calls.len() && bind(&self.calls, calls, &mut Vec::new())
    }
}

/// Match the patterns against the calls, binding variables as we go
fn bind(patterns: &[Pattern], calls: &[Call], bound: &mut Vec<(char, Suit)>) -> bool {
    let (Some(pattern), Some(call)) = (patterns.first(), calls.first()) else {
        return patterns.is_empty() && calls.is_empty();
    };
    let rest = |bound: &mut Vec<(char, Suit)>| bind(&patterns[1..], &calls[1..], bound);
    match (pattern, call) {
        (Pattern::Pass, Call::Pass) | (Pattern::Double, Call::Double) | (Pattern::Redouble, Call::Redouble) => {
            rest(bound)
        }
        (Pattern::Bid(level, strain), Call::Bid(bid)) if bid.level.get() == *level => match strain {
            StrainPattern::Fixed(strain) => bid.strain == *strain && rest(bound),
            StrainPattern::Variable(letter) => {
                let Some(suit) = bid.strain.suit() else { return false };
                match bound.iter().find(|(name, _)| name == letter) {
                    Some((_, already)) => *already == suit && rest(bound),
                    None if bound.iter().any(|(_, taken)| *taken == suit) || !fits(*letter, suit) => false,
                    None => {
                        bound.push((*letter, suit));
                        let matched = rest(bound);
                        bound.pop();
                        matched
                    }
                }
            }
        },
        _ => false,
    }
}

/// Whether a suit can be this variable's
const fn fits(letter: char, suit: Suit) -> bool {
    let major = matches!(suit, Suit::Hearts | Suit::Spades);
    match letter {
        'M' => major,
        'm' => !major,
        _ => true,
    }
}

fn parse(call: &str) -> Option<Pattern> {
    match call {
        "P" => return Some(Pattern::Pass),
        "X" => return Some(Pattern::Double),
        "XX" => return Some(Pattern::Redouble),
        _ => {}
    }
    let mut chars = call.chars();
    let level = chars.next()?.to_digit(10).and_then(|level| u8::try_from(level).ok()).filter(|level| (1..=7).contains(level))?;
    let strain = match chars.as_str() {
        "C" | "♣" => StrainPattern::Fixed(Strain::Clubs),
        "D" | "♦" => StrainPattern::Fixed(Strain::Diamonds),
        "H" | "♥" => StrainPattern::Fixed(Strain::Hearts),
        "S" | "♠" => StrainPattern::Fixed(Strain::Spades),
        "N" | "NT" => StrainPattern::Fixed(Strain::Notrump),
        letter if letter.chars().count() == 1 => {
            let letter = letter.chars().next()?;
            (letter == 'M' || letter.is_ascii_lowercase()).then_some(StrainPattern::Variable(letter))?
        }
        _ => return None,
    };
    Some(Pattern::Bid(level, strain))
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::calls;

    fn matches(line: &str, auction: &str) -> bool {
        Line::new(line).matches(&calls(auction))
    }

    #[test]
    fn variables_bind_suits() {
        assert!(matches("1x P 1y", "1C P 1H"));
        assert!(matches("1x P 1y", "1D P 1S"));
        assert!(!matches("1x P 1y", "1C P 1NT"));
        assert!(!matches("1x P 1x", "1C P 1H"));
        assert!(!matches("1x P 1y", "1C P 1H P"));
    }

    #[test]
    fn majors_minors_and_repeats() {
        assert!(matches("1M P 2M", "1H P 2H"));
        assert!(!matches("1M P 2M", "1H P 2S"));
        assert!(!matches("1M P 2M", "1D P 2D"));
        assert!(matches("1m P 1M P 1N P P", "1C P 1S P 1NT P P"));
        assert!(!matches("1m P 1M P 1N P P", "1C P 1D P 1NT P P"));
        assert!(matches("1M P 1N", "1S P 1NT"));
        assert!(matches("2H X P", "2H X P"));
    }
}
