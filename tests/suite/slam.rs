//! The toy key-card ask (1430), in the key-card layer.

use crate::common::*;
use bridge_bidding::abstractions::state::Layer;
use bridge_bidding::system::calls;



const JACOBY: &str = "1S P 2N P 3S P"; // opener 15+ or six spades (12+), responder 13+: game forced

#[test]
fn with_28_proven_and_a_key_card_responder_asks() {
    assert_eq!(choose(JACOBY, "KQ32.A32.KQ2.Q32"), "4NT"); // 16 opposite 12+, two key cards
    // The ask is compiled in the key-card layer; the opening isn't.
    let layer = |auction: &str| compiled().system.positions.iter().find(|p| p.auction == calls(auction)).unwrap().layer;
    assert_eq!(layer(JACOBY), Layer::KeyCards(contract_bridge::Suit::Spades));
    assert_eq!(layer(""), Layer::Base);
}

#[test]
fn the_answers_are_1430() {
    let asked = format!("{JACOBY} 4N P");
    assert_eq!(choose(&asked, "AJ654.KQ.Q54.K32"), "5♣"); // one
    assert_eq!(choose(&asked, "KJ654.AQ.A54.K32"), "5♦"); // three: two aces and the king
    assert_eq!(choose(&asked, "AJ654.KQ.A54.K32"), "5♥"); // two, no queen
    assert_eq!(choose(&asked, "AQ654.KQ.A54.K32"), "5♠"); // two and the queen
}

#[test]
fn the_asker_reads_the_answer_and_decides() {
    let asker = "KQ32.A32.KQ2.Q32"; // two key cards: the ♥A and ♠K
    // 5♣ is one (holding two, partner can't hold four): three between us.
    assert_eq!(choose(&format!("{JACOBY} 4N P 5C P"), asker), "5♠");
    // 5♦ is three (opener's 12+ can hold them): five between us.
    assert_eq!(choose(&format!("{JACOBY} 4N P 5D P"), asker), "6♠");
}

#[test]
fn no_ask_outside_a_game_forcing_auction_or_game() {
    // 1♦-1♥-2♥: hearts agreed, but nothing forces game.
    let has_ask = |auction: &str| {
        compiled().system.positions.iter().find(|p| p.auction == calls(auction)).is_some_and(|p| p.rules.iter().any(|r| r.call.to_string() == "4NT"))
    };
    assert!(!has_ask("1D P 1H P 2H P"));
}

#[test]
fn the_sign_off_passes_an_answer_in_5_of_the_major() {
    // Hearts agreed: 1♥ P 2NT (Jacoby, game forcing) P 3♥ P.
    const HEARTS: &str = "1H P 2N P 3H P";
    let asker = "K32.KQ32.KQ2.Q32"; // one key card, the ♥K
    // 5♥: two without the queen.  Three between us: pass, not 6♥.
    assert_eq!(choose(&format!("{HEARTS} 4N P 5H P"), asker), "P");
    // 5♠ with hearts: two and the queen, three between us: 6♥ is forced.
    assert_eq!(choose(&format!("{HEARTS} 4N P 5S P"), asker), "6♥");
}
