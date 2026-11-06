//! A tiny demonstration slice: first-seat openings and one raise.
//!
//! This exercises the model; it isn't a real system.  The major-suit rules
//! follow the design discussion, while the minor-suit split is a placeholder.

use super::{Claim, Node, Rule, System};
use crate::abstractions::fit::FIVE_THREE;
use crate::abstractions::vocabulary::{Side, at_least_as_long, fit_side, hcp, longer};
use crate::constraint::{Pred, all, any, not};
use contract_bridge::Suit;
use contract_bridge::auction::Call;

/// Parse a space-separated list of calls
///
/// # Panics
///
/// When a call is malformed, which is a bug in the system being authored.
#[must_use]
pub fn calls(text: &str) -> Vec<Call> {
    text.split_whitespace()
        .map(|call| call.parse().expect("system calls are well formed"))
        .collect()
}

fn call(text: &str) -> Call {
    calls(text)[0]
}

fn five_card(suit: Suit) -> Pred {
    fit_side(suit, FIVE_THREE, Side::Long)
}

/// The demonstration system
#[must_use]
pub fn system() -> System {
    let opening = || hcp(12..);
    let five_card_major = || any(vec![five_card(Suit::Spades), five_card(Suit::Hearts)]);

    let openings = Node {
        auction: Vec::new(),
        rules: vec![
            Rule::new(
                call("1S"),
                all(vec![
                    opening(),
                    five_card(Suit::Spades),
                    at_least_as_long(Suit::Spades, Suit::Hearts),
                ]),
            ),
            Rule::new(
                call("1H"),
                all(vec![
                    opening(),
                    five_card(Suit::Hearts),
                    longer(Suit::Hearts, Suit::Spades),
                ]),
            ),
            Rule::new(
                call("1D"),
                all(vec![
                    opening(),
                    not(five_card_major()),
                    longer(Suit::Diamonds, Suit::Clubs),
                ]),
            ),
            Rule::new(
                call("1C"),
                all(vec![
                    opening(),
                    not(five_card_major()),
                    at_least_as_long(Suit::Clubs, Suit::Diamonds),
                ]),
            ),
            Rule::otherwise(call("P")).claims(vec![Claim::Own(hcp(..=11))]),
        ],
    };

    let raises = Node {
        auction: calls("1H P"),
        rules: vec![
            Rule::new(
                call("4H"),
                all(vec![hcp(13..), fit_side(Suit::Hearts, FIVE_THREE, Side::Short)]),
            )
            .claims(vec![Claim::PartnershipHcp(25), Claim::Fit(Suit::Hearts)]),
            Rule::otherwise(call("P")),
        ],
    };

    System {
        nodes: vec![openings, raises],
    }
}
