//! The overcaller: one default node each, shifted by the situation and the
//! price, and the uncontested system switched off once the opponents act.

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

fn has_rules(auction: &str) -> bool {
    COMPILED.system.positions.iter().any(|position| position.auction == calls(auction))
}

#[test]
fn over_one_heart_in_the_direct_seat() {
    assert_eq!(choose("1H", "AQ2.KJ3.KJ32.Q32"), "1NT"); // 16, balanced, hearts stopped
    assert_eq!(choose("1H", "AQ2.32.KJ32.KQ32"), "X"); // 15, no heart stopper: takeout
    assert_eq!(choose("1H", "AK2.A32.AK32.Q32"), "X"); // 20: strong
    assert_eq!(choose("1H", "KJ9832.32.Q32.32"), "2♠"); // 6, six spades: jump
    assert_eq!(choose("1H", "KJ932.32.Q32.K32"), "1♠"); // 9, five spades
    assert_eq!(choose("1H", "32.32.AQ932.K432"), "P"); // 9: 2♦ needs 11
    assert_eq!(choose("1H", "32.32.AQ932.KQ32"), "2♦"); // 11
    assert_eq!(choose("1H", "32.32.432.AKQ432"), "P"); // 9 and six clubs: no jump below theirs
}

#[test]
fn the_balancing_seat_takes_three_off() {
    assert_eq!(choose("1S P P", "K32.QJ3.K432.K32"), "1NT"); // 12, balanced, spades stopped
    // 2♥ is a two-level overcall: 8, +3 for the level, -3 for the seat.
    assert_eq!(choose("1S P P", "32.KJ932.A32.432"), "2♥"); // 8
    assert_eq!(choose("1S P P", "32.KJ932.Q32.432"), "P"); // 6
    assert_eq!(choose("1S P P", "2.K432.A432.Q432"), "X"); // 9, takeout shape
    assert_eq!(choose("1S P P", "2.AK32.A432.KQ32"), "X"); // 16: takeout (the strong double stays 18+)
}

#[test]
fn over_a_weak_two_the_price_and_the_situation_cancel() {
    // 2♥ (5-4): -3 for a two-level opening, +3 a level for the overcall.
    assert_eq!(choose("2H", "KJ932.32.Q32.K32"), "2♠"); // 9 at the two level
    assert_eq!(choose("2H", "32.32.KQ932.K432"), "P"); // 8: 3♦ needs 11
    assert_eq!(choose("2H", "K432.2.AQ32.K432"), "X"); // 12: -3 and +3 for 3♣
}

#[test]
fn over_strong_and_notrump_openings_nothing_yet() {
    assert!(!has_rules("2C")); // strong
    assert!(!has_rules("1N"));
}

#[test]
fn directly_over_the_multi_nothing_yet() {
    assert!(!has_rules("2D"));
}

#[test]
fn once_the_multi_shows_its_major_it_is_a_weak_two() {
    // Fourth seat over pass or correct: as if 2♥-P-P.  The discounts don't
    // stack, so takeout of hearts still needs 12 (3♣ is a level up).
    assert_eq!(choose("2D P 2H", "AT63.2.Q985.AQ64"), "X"); // 12, 4=1=4=4
    assert_eq!(choose("2D P 2H", "AT63..98652.AQ64"), "P"); // the practice deal's East: 10
    assert_eq!(choose("2D P 2H", "KJ932.32.Q32.K32"), "2♠"); // 9, five spades
    // And the doubler's partner answers as to any takeout double.
    assert_eq!(choose("2D P 2H X P", "K9874.K8765.AJ7."), "2♠");
    // Sixth seat, after the pass: West balances.
    assert_eq!(choose("2D P 2H P P", "K9874.K8765.AJ7."), "2♠");
    // After the correction, spades are theirs.
    assert_eq!(choose("2D P 2H P 2S", "2.AQ32.KJ32.Q432"), "X"); // 12, takeout
    // After the 2NT ask nothing is read yet.
    assert!(!has_rules("2D P 2N"));
}

#[test]
fn after_an_overcall_the_opening_side_stops() {
    // Responder's uncontested system is off once the opponents act:
    // Only competitive nodes answer an overcall or a double.
    for auction in ["1H 1S", "1H X"] {
        let position = COMPILED.system.positions.iter().find(|position| position.auction == calls(auction)).unwrap();
        for rule in &position.rules {
            let origin = rule.origin.clone().unwrap_or_default();
            let node = mine::authored().nodes.into_iter().find(|node| node.name == origin);
            assert!(node.is_none_or(|node| node.is_contested()), "{origin} after {auction}");
        }
    }
}

#[test]
fn over_a_one_notrump_overcall_the_system_is_on() {
    assert_eq!(choose("1H 1N P", "KJ32.32.Q432.K32"), "2♣"); // Stayman
    assert_eq!(choose("1H 1N P", "KJ932.32.Q32.432"), "2♥"); // transfer
    assert_eq!(choose("1H 1N P", "K32.32.K432.KJ32"), "3NT"); // 10: game
    assert_eq!(choose("1H 1N P 2C P", "AK2.Q32.K432.K32"), "2♦"); // no major
}
