//! The overcaller: one default node each, shifted by the situation and the
//! price, and the uncontested system switched off once the opponents act.

use crate::common::*;
use bridge_bidding::system::calls;
use bridge_bidding::systems::leo_standard as mine;
use bridge_bidding::blocks::competitive::part_scores::{ARTIFICIAL_OVERCALLS_TODO, NOTRUMP_OVERCALLS_TODO};



/// The only call here is a pass, made on purpose by this node
fn only_passes(auction: &str, node: &str) -> bool {
    compiled().system.positions.iter().find(|position| position.auction == calls(auction)).is_some_and(|position| {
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
    // 2026-12-22: partner declined to overcall, read as 0-11 (d -2.67, was
    // +1.33), so d* is 2 lower and 12 with takeout shape doubles.
    assert_eq!(choose("1S P P", "K32.QJ3.K432.K32"), "X");
    // 2♥ is a two-level overcall: 2026-12-22, partner's declined overcall
    // read as 0-11, it needs 9 (was 8) and the takeout double 10.
    assert_eq!(choose("1S P P", "32.KJ932.A32.432"), "P"); // 8
    assert_eq!(choose("1S P P", "32.KJ932.A32.J32"), "2♥"); // 9
    assert_eq!(choose("1S P P", "32.KJ932.Q32.432"), "P"); // 6
    assert_eq!(choose("1S P P", "2.K432.A432.K432"), "X"); // 10, takeout shape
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
fn the_overcall_menus_pass_deliberately_where_nothing_is_written() {
    // The notrump menu (2026-12-26): their bids show no suit, so DONT
    // (2026-12-29), and a pass without the hand for it.
    for auction in ["1N", "1N P P", "2N", "2C", "2C P 2D", "2D P 2N", "2D P 2H P 2N"] {
        assert!(!only_passes(auction, NOTRUMP_OVERCALLS_TODO), "{auction}");
    }
    // Over 2♣-2♦-2NT the price and d* leave no hand for it.
    assert!(only_passes("2C P 2D P 2N", NOTRUMP_OVERCALLS_TODO));
    // The artificial menu: their opening or latest bid artificial.
    for auction in ["2D", "1N P 2C", "1N P 2D", "2H P 2N"] {
        assert!(only_passes(auction, ARTIFICIAL_OVERCALLS_TODO), "{auction}");
    }
}

#[test]
fn an_interrupted_double_puts_partner_back_in_the_overcall_menu() {
    // 1♦ X (2♦) ?: read as 1♦ P 2♦ ?, with the doubler's 12-22 in d*.
    assert_eq!(choose("1D X 2D", "KJ932.32.Q32.K32"), "2♠");
    assert_eq!(chosen_node("1D X 2D", "KJ932.32.Q32.K32"), "overcall");
    // Opener after the negative double and their raise: reopening.
    assert!(chosen_node("1C 1S X 2S", "32.AK3.K2.AQ5432").contains("reopening: own suit"));
}

#[test]
fn a_passed_hand_too_weak_for_every_overcall_still_has_a_position() {
    // Over 1♦-1♠ every overcall needs 12+: the menu's too-weak pass takes all.
    for auction in ["P 1D P 1S", "P P P 1D P 1S"] {
        assert!(has_rules(auction), "{auction}");
        assert!(chosen_node(auction, "32.KJ932.A32.432").contains("too weak"), "{auction}");
    }
}

#[test]
fn directly_over_the_multi_wait() {
    assert!(only_passes("2D", ARTIFICIAL_OVERCALLS_TODO));
}

#[test]
fn once_the_multi_shows_its_major_it_is_a_weak_two() {
    // Fourth seat over pass or correct: as if 2♥-P-P.  Takeout of hearts:
    // 12, +3 for a two-level bid, -3 over a two-level opening.
    assert_eq!(choose("2D P 2H", "AT63.2.Q985.AQ64"), "X"); // 2026-12-18: partner's pass read as shown lowers the takeout to 12
    assert_eq!(choose("2D P 2H", "QT63..98652.AQ64"), "P"); // 9 TP (the practice deal's East, AT63 for QT63, is now 12 TP)
    assert_eq!(choose("2D P 2H", "KJ932.32.Q32.K32"), "2♠"); // 9, five spades
    // And the doubler's partner answers as to any takeout double: with five
    // of their hearts and 23+ between us, pass for penalties.
    assert_eq!(choose("2D P 2H X P", "Q9874.K8765.AJ7."), "P"); // 2026-12-18: five hearts, penalty pass again
    assert_eq!(choose("2D P 2H X P", "Q9874.K87.AJ76.5"), "2♠"); // 2026-12-18: five spades, the cheapest suit
    // Sixth seat, after the pass: West balances.
    assert_eq!(choose("2D P 2H P P", "K9874.K8765.AJ7."), "2♠");
    // After the correction, spades are theirs.
    assert_eq!(choose("2D P 2H P 2S", "2.AQ32.KJ32.Q432"), "X"); // 2026-12-18: 14 with a singleton spade, takeout
    // After the 2NT ask, which shows no suit: DONT.
    assert_eq!(choose("2D P 2N", "32.AKQJ32.AK2.32"), "X"); // one suit: 16+ here, the price and d*
}

#[test]
fn after_an_overcall_the_opening_side_stops() {
    // Responder's uncontested system is off once the opponents act:
    // Only competitive nodes answer an overcall or a double.
    for auction in ["1H 1S", "1H X"] {
        let position = compiled().system.positions.iter().find(|position| position.auction == calls(auction)).unwrap();
        for rule in &position.rules {
            let origin = rule.origin.clone().unwrap_or_default();
            // A stage copy answers to its menu's name: one of them contested.
            let nodes: Vec<_> = mine::authored().nodes.into_iter().filter(|node| node.menu() == origin).collect();
            assert!(nodes.is_empty() || nodes.iter().any(|node| node.is_contested()), "{origin} after {auction}");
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
    assert_eq!(choose("1C P 1H", "AQ32.32.KQ32.Q32"), "X"); // d* 2026-12-17: +1 over a one-over-one (was +2), so 13 doubles
    assert_eq!(choose("1C P 1H", "AQJ32.32.Q32.432"), "1♠"); // d*: 9 overcalls
    assert_eq!(choose("1C P 1H", "AQJ32.32.K32.432"), "1♠"); // 10
    // 1x P 1y P 1NT P P: -1, so an overcall at two from 10.
    assert_eq!(choose("1D P 1S P 1N P P", "32.KQ932.32.KJ32"), "P"); // 2026-12-22: partner declined to overcall (read as 0-11): 10 TP no longer reaches it
    assert_eq!(choose("1D P 1S P 1N P P", "32.KQ932.32.AJ32"), "2♥"); // 11 TP: 2026-12-22, 11 needed
    // Any 1NT rebid: five diamonds passed 1♣ P 1♥ (2♦ needed 13); since
    // 2026-12-22 (partner's declined overcall read as 0-11) it takes 11.
    assert_eq!(choose("1C P 1H P 1N P P", "32.32.KQ932.AJ32"), "2♦"); // 11 TP
    // Their 2NT ask over a weak two: the artificial menu.
    assert!(only_passes("2H P 2N", ARTIFICIAL_OVERCALLS_TODO));
    // Any other line of theirs costs +2: 1♠ P 2♣ (2/1), an overcall at two 13.
    assert_eq!(choose("1S P 2C", "32.AQ932.K32.432"), "P"); // 9
    // 2026-12-22: partner's declined overcall read as 0-11 (Δd* -4.5): 16.
    assert_eq!(choose("1S P 2C", "32.AQ932.KQ2.K32"), "P"); // 14
    assert_eq!(choose("1S P 2C", "32.AQ932.KQ2.KQ2"), "2♥"); // 16
}

#[test]
fn balancing_over_their_fit_presumes_ours() {
    // 1♥ P 2♥ P P (2026-12-18): partner's pass read as shown (0-17) puts d*
    // near 0, -2 against the index, and the LOTT takes 3 more (their eight
    // hearts): 2♠ from 6, as the old presumed-fit discount had it.
    assert!(has_rules("1H P 2H P P"));
    assert_eq!(choose("1H P 2H P P", "KJ932.32.Q32.432"), "2♠");
}

#[test]
fn over_a_three_level_pre_empt_the_same_discount() {
    // 3♦ (7+, 8-11): -3 for a pre-emptive opening, +6 for a three-level
    // overcall, so 11; takeout is priced by rank (2♥ to 3♦: +3) less 3, so 12.
    assert_eq!(choose("3D", "KJ932.Q32.32.KJ2"), "P"); // 10
    assert_eq!(choose("3D", "KJ932.A32.32.KJ2"), "3♠"); // 12
    assert_eq!(choose("3D", "AQ32.KQ32.2.5432"), "P"); // 11: takeout needs 12
    assert_eq!(choose("3D", "AQ32.KQ32.2.J432"), "X"); // 12
}
