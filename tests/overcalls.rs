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

/// The only call here is a pass, made on purpose by this node
fn only_passes(auction: &str, node: &str) -> bool {
    COMPILED.system.positions.iter().find(|position| position.auction == calls(auction)).is_some_and(|position| {
        position.rules.len() == 1
            && position.rules[0].call.to_string() == "P"
            && position.rules[0].origin.as_deref().is_some_and(|origin| origin.contains(node))
    })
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
fn over_strong_and_notrump_openings_no_defence_yet() {
    assert!(only_passes("2C", "no defence yet")); // strong
    assert!(only_passes("1N", "no defence to notrump yet"));
    assert!(only_passes("1N P 2C", "no defence to notrump yet")); // Stayman
}

#[test]
fn directly_over_the_multi_wait() {
    assert!(only_passes("2D", "multi 2♦: wait"));
}

#[test]
fn once_the_multi_shows_its_major_it_is_a_weak_two() {
    // Fourth seat over pass or correct: as if 2♥-P-P.  Takeout of hearts:
    // 12, +3 for a two-level bid, -3 over a two-level opening.
    assert_eq!(choose("2D P 2H", "AT63.2.Q985.AQ64"), "X"); // 12, 4=1=4=4
    assert_eq!(choose("2D P 2H", "QT63..98652.AQ64"), "P"); // 9 TP (the practice deal's East, AT63 for QT63, is now 12 TP)
    assert_eq!(choose("2D P 2H", "KJ932.32.Q32.K32"), "2♠"); // 9, five spades
    // And the doubler's partner answers as to any takeout double: with five
    // of their hearts and 23+ between us, pass for penalties.
    assert_eq!(choose("2D P 2H X P", "K9874.K8765.AJ7."), "P");
    assert_eq!(choose("2D P 2H X P", "K9874.K87.AJ76.5"), "2♠");
    // Sixth seat, after the pass: West balances.
    assert_eq!(choose("2D P 2H P P", "K9874.K8765.AJ7."), "2♠");
    // After the correction, spades are theirs.
    assert_eq!(choose("2D P 2H P 2S", "2.AQ32.KJ32.Q432"), "X"); // 12, takeout
    // After the 2NT ask nothing is read yet.
    assert!(only_passes("2D P 2N", "no defence yet"));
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

#[test]
fn the_overcaller_comes_in_wherever_only_they_have_bid() {
    // 1♣ P 1♥: +2 for a one-over-one response.  Takeout needs 4-4 in the
    // two unbid suits and 14; an overcall 10.
    assert_eq!(choose("1C P 1H", "AQ32.32.KQ32.K32"), "X"); // 14, 4-4
    assert_eq!(choose("1C P 1H", "AQ32.32.KQ32.Q32"), "P"); // 13
    assert_eq!(choose("1C P 1H", "AQJ32.32.Q32.432"), "P"); // 9: one short
    assert_eq!(choose("1C P 1H", "AQJ32.32.K32.432"), "1♠"); // 10
    // 1x P 1y P 1NT P P: -1, so an overcall at two from 10.
    assert_eq!(choose("1D P 1S P 1N P P", "32.KQ932.32.KJ32"), "P"); // 9
    assert_eq!(choose("1D P 1S P 1N P P", "32.KQ932.32.AJ32"), "2♥"); // 10
    // Any 1NT rebid: five diamonds and 10 passed 1♣ P 1♥ (2♦ needed 13).
    assert_eq!(choose("1C P 1H P 1N P P", "32.32.KQ932.AJ32"), "2♦");
    // Their 2NT ask over a weak two: no defence yet.
    assert!(only_passes("2H P 2N", "no defence yet"));
    // Any other line of theirs costs +2: 1♠ P 2♣ (2/1), an overcall at two 13.
    assert_eq!(choose("1S P 2C", "32.AQ932.K32.432"), "P"); // 9
    assert_eq!(choose("1S P 2C", "32.AQ932.KQ2.K32"), "2♥"); // 14
}

#[test]
fn balancing_over_their_fit_presumes_ours() {
    // 1♥ P 2♥ P P: -3 balancing and -2 for the fit we presume, since they
    // hold eight or more hearts and stopped at two.
    assert_eq!(choose("1H P 2H P P", "QJ932.32.K32.432"), "2♠"); // 6: 8+3-5
    assert_eq!(choose("1H P 2H P P", "Q32.32.KJ932.432"), "P"); // 6: 3♦ needs 9
    assert_eq!(choose("1H P 2H P P", "Q32.32.KJ932.K32"), "3♦"); // 9
    assert_eq!(choose("1H P 2H P P", "K32.32.AJ32.Q432"), "X"); // 10: 12+3-5
    assert_eq!(choose("1H P 2H P P", "K32.32.QJ32.Q432"), "P"); // 8
}

#[test]
fn over_a_three_level_pre_empt_the_same_discount() {
    // 3♦ (7+, 8-11): -3 for a pre-emptive opening, +6 for a three-level
    // overcall, so 11; takeout +6 -3, so 15.
    assert_eq!(choose("3D", "KJ932.Q32.32.KJ2"), "P"); // 10
    assert_eq!(choose("3D", "KJ932.A32.32.KJ2"), "3♠"); // 12
    assert_eq!(choose("3D", "AQ32.KQ32.2.K432"), "P"); // 14: takeout needs 15
    assert_eq!(choose("3D", "AQ32.KQ32.2.A432"), "X"); // 15
}
