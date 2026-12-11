//! The strong 2♣ opening, uncontested: responses, opener's rebids, and the
//! generic continuations that take over.

use bridge_bidding::abstractions::state::{HandState, Universe};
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

#[test]
fn responder_waits_without_a_positive() {
    assert_eq!(choose("2C P", "8765.432.J32.432"), "2♦"); // 1 HCP
    assert_eq!(choose("2C P", "K8765.432.Q32.32"), "2♦"); // 5 HCP: under 2 controls
    assert_eq!(choose("2C P", "AK2.Q32.J432.432"), "2♦"); // balanced positive
    assert_eq!(choose("2C P", "AK32.K432.Q432.2"), "2♦"); // 4-4-4-1: no five-card suit
}

#[test]
fn responder_shows_a_positive_suit() {
    assert_eq!(choose("2C P", "2.AK432.Q432.432"), "2♥");
    assert_eq!(choose("2C P", "KQ432.A2.5432.32"), "2♠");
    assert_eq!(choose("2C P", "2.432.A32.KQ5432"), "3♣");
    assert_eq!(choose("2C P", "2.432.KQ5432.A32"), "3♦");
    assert_eq!(choose("2C P", "2.32.KQ432.A5432"), "2NT"); // 5-5 minors
    assert_eq!(choose("2C P", "2.AK432.Q5432.32"), "2♥"); // 5-5: the higher
    assert_eq!(choose("2C P", "2.AK432.Q76543.3"), "3♦"); // 6-5: the longer
}

#[test]
fn opener_rebids_over_the_waiting_two_diamonds() {
    let waited = "2C P 2D P";
    assert_eq!(choose(waited, "AKQ2.AK3.AQ2.KJ2"), "2NT"); // 27 balanced
    assert_eq!(choose(waited, "AKQ32.AK3.AQ2.K2"), "2NT"); // balanced, even with five spades
    assert_eq!(choose(waited, "AKQ32.AKJ3.AQ2.2"), "2♠");
    assert_eq!(choose(waited, "A.AKQ32.AKJ3.K32"), "2♥");
    assert_eq!(choose(waited, "A2.AK2.KQ2.AKQ32"), "2NT"); // 5-3-3-2 is balanced
    assert_eq!(choose(waited, "A2.AK.KQ2.AKQ432"), "3♣");
    assert_eq!(choose(waited, "AKQ2.AKJ2.AKJ2.2"), "3NT"); // 4-4-4-1
}

#[test]
fn over_two_notrump_the_notrump_system_is_on() {
    let notrump = "2C P 2D P 2NT P";
    assert_eq!(choose(notrump, "J432.Q432.32.432"), "3♣"); // Stayman
    assert_eq!(choose(notrump, "J5432.432.32.432"), "3♥"); // transfer to spades
    assert_eq!(choose(notrump, "432.432.432.5432"), "3NT"); // nothing: still game
}

#[test]
fn a_major_fit_is_confirmed_then_game_or_the_ask() {
    // Three hearts opposite five: confirmed below game.
    assert_eq!(choose("2C P 2D P 2H P", "432.Q32.5432.432"), "3♥");
    // No fit: 3NT.
    assert_eq!(choose("2C P 2D P 2H P", "432.32.Q5432.432"), "3NT");
    // Opener with the fit and nothing extra bids game.
    assert_eq!(choose("2C P 2D P 2H P 3H P", "A2.AKQ32.AKJ3.Q2"), "4♥");
}

#[test]
fn opener_raises_a_positive_and_responder_asks() {
    assert_eq!(choose("2C P 2H P", "A2.KQ3.AKJ32.AK2"), "3♥"); // fit
    assert_eq!(choose("2C P 2H P", "AKQ32.2.AKJ3.AK2"), "2♠");
    assert_eq!(choose("2C P 2H P", "AK.2.AKQJ32.AQ32"), "3♦");
    // 7+ opposite 22+ is 29: responder with a key card asks.
    assert_eq!(choose("2C P 2H P 3H P", "2.AK432.Q432.432"), "4NT");
}
