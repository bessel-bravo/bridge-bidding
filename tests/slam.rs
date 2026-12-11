//! The toy key-card ask (1430), in the key-card layer.

use bridge_bidding::abstractions::state::{HandState, Layer, Universe};
use bridge_bidding::system::calls;
use bridge_bidding::system::compile::{Compiled, compile};
use bridge_bidding::systems::leo_standard as mine;
use std::sync::LazyLock;

static UNIVERSE: LazyLock<Universe> = LazyLock::new(Universe::new);
static COMPILED: LazyLock<Compiled> = LazyLock::new(|| compile(&mine::authored(), &UNIVERSE));

fn choose(auction: &str, hand: &str) -> String {
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    COMPILED.system.choose(&calls(auction), &state).unwrap().call.to_string()
}

const JACOBY: &str = "1S P 2N P 3S P"; // opener 15+, responder 13+, spades agreed: game forced

#[test]
fn with_28_proven_and_a_key_card_responder_asks() {
    assert_eq!(choose(JACOBY, "KQ32.A32.KQ2.J32"), "4NT"); // 15 opposite 15+, two key cards
    // The ask is compiled in the key-card layer; the opening isn't.
    let layer = |auction: &str| COMPILED.system.positions.iter().find(|p| p.auction == calls(auction)).unwrap().layer;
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
    let asker = "KQ32.A32.KQ2.J32"; // two key cards: the ♥A and ♠K
    // 5♣ is one (holding two, partner can't hold four): three between us.
    assert_eq!(choose(&format!("{JACOBY} 4N P 5C P"), asker), "5♠");
    // 5♦ is three (opener's 15+ can hold them): five between us.
    assert_eq!(choose(&format!("{JACOBY} 4N P 5D P"), asker), "6♠");
}

#[test]
fn no_ask_outside_a_game_forcing_auction_or_game() {
    // 1♦-1♥-2♥: hearts agreed, but nothing forces game.
    let has_ask = |auction: &str| {
        COMPILED.system.positions.iter().find(|p| p.auction == calls(auction)).is_some_and(|p| p.rules.iter().any(|r| r.call.to_string() == "4NT"))
    };
    assert!(!has_ask("1D P 1H P 2H P"));
}
