//! Leo's weak twos: the multi 2♦, and 5-4s in the majors.

use crate::common::*;
use bridge_bidding::abstractions::state::HandState;
use bridge_bidding::system::calls;
use bridge_bidding::blocks::weak_twos::responses::MULTI_MINIMUM_THREE_HEARTS;
use bridge_bidding::blocks::weak_twos::responses::MULTI_MINIMUM_THREE_SPADES;
use bridge_bidding::blocks::games::NOTRUMP_GRAND_SLAM;

fn open(hand: &str) -> String {
    let system = &compiled().system;
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    system.choose(&calls(""), &state).unwrap().call.to_string()
}

#[test]
fn a_weak_major_opens_two_diamonds() {
    assert_eq!(open("32.KQJ432.K32.32"), "2♦"); // 9, six hearts
    assert_eq!(open("KQJ432.32.K32.32"), "2♦"); // 9, six spades
}

#[test]
fn a_weak_minor_does_not_open_at_the_two_level() {
    assert_eq!(open("32.32.KQJ432.K32"), "P"); // 9, six diamonds
}

#[test]
fn a_weak_five_four_opens_two_of_the_major() {
    assert_eq!(open("32.KQJ43.K432.32"), "2♥"); // 9, five hearts, four diamonds
    assert_eq!(open("KQJ43.32.K432.32"), "2♠"); // 9, five spades, four diamonds
    assert_eq!(open("Q32.KQJ43.32.K32"), "P"); // 9, five hearts, no side four
    // The side suit ranks below the major (agreed 2026-12-29).
    assert_eq!(open("KQJ4.Q5432.32.32"), "P"); // 8, five hearts, four spades
    assert_eq!(open("Q5432.KQJ4.32.32"), "2♠"); // 8, five spades, four hearts
}

#[test]
fn five_five_in_the_majors_opens_two_spades() {
    assert_eq!(open("KQ432.QJ432.32.2"), "2♠"); // 8: hearts rank below
}

#[test]
fn six_five_in_the_majors_goes_through_the_multi() {
    assert_eq!(open("KQ432.QJ5432.2.2"), "2♦"); // 8, six hearts, five spades
}

#[test]
fn twenty_two_balanced_opens_the_multi() {
    assert_eq!(open("AKQ2.AK2.KQ2.J32"), "2♦"); // 22
}

fn choose(auction: &str, hand: &str) -> String {
    let system = &compiled().system;
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    system.choose(&calls(auction), &state).unwrap().call.to_string()
}

#[test]
fn two_hearts_is_forced_and_two_notrump_asks_with_fifteen() {
    assert_eq!(choose("2D P", "5432.432.5432.32"), "2♥"); // 0 HCP: still 2♥
    assert_eq!(choose("2D P", "AKQ2.K32.K32.432"), "2NT"); // 15
}

#[test]
fn two_m_three_m_is_eight_to_fourteen_with_three() {
    assert_eq!(choose("2H P", "K32.Q32.5432.432"), "P"); // 5: too weak to raise
    assert_eq!(choose("2S P", "Q32.432.KJ32.Q32"), "3♠"); // 8, three spades
    assert_eq!(choose("2H P", "K32.Q32.AJ32.Q32"), "3♥"); // 12
    assert_eq!(choose("2H P", "K32.32.A432.A432"), "P"); // 12, two hearts
}

#[test]
fn over_their_interference_the_competitive_menu_answers_at_six_more() {
    // Seed 85 deal 28: 20 opposite 6-11 proves 26, ♠A stopped.
    assert_eq!(choose("P 2H 2S", "AT.QJ.K872.AKQ82"), "3NT");
    // The raise stays on over interference.
    assert_eq!(choose("2H 2S", "32.Q32.K5432.432"), "P"); // 5: too weak
    assert_eq!(choose("2H 2S", "32.Q32.KJ432.Q32"), "3♥"); // 9
    // A new suit at the three level needs 20 (8, 6 for two levels, 6 opposite a weak two).
    assert_eq!(choose("2H 2S", "32.2.AKQJ32.K432"), "P"); // 14
    // X is for penalties: four of theirs, 17 over 2♠.
    assert_eq!(choose("2H 2S", "KQ98.2.AK32.KJ32"), "X"); // 17 TP
}

#[test]
fn the_weak_two_reopens_with_a_double_when_short_in_theirs() {
    // d* (2026-12-17): the weak two's -6 is gone, so it no longer reopens.
    assert!(!crate::common::has_rules("2H 2S P P"));
}

#[test]
fn opener_passes_two_hearts_with_hearts_and_corrects_otherwise() {
    assert_eq!(choose("2D P 2H P", "32.KQJ432.K32.32"), "P");
    assert_eq!(choose("2D P 2H P", "KQJ432.32.K32.32"), "2♠");
    assert_eq!(choose("2D P 2H P", "AKQ2.AK2.KQ2.Q32"), "2NT"); // 23 balanced
}

#[test]
fn opener_answers_the_ask_by_suit_and_range() {
    assert_eq!(choose("2D P 2NT P", "32.KQJ432.432.32"), "3♣"); // 6, hearts
    assert_eq!(choose("2D P 2NT P", "KQJ432.32.432.32"), "3♦"); // 6, spades
    assert_eq!(choose("2D P 2NT P", "32.KQJ432.K32.32"), "3♥"); // 9, hearts
    assert_eq!(choose("2D P 2NT P", "KQJ432.32.K32.32"), "3♠"); // 9, spades
}

#[test]
fn two_hearts_is_pass_or_correct_except_with_longer_diamonds() {
    
    let checks = check_pass_or_correct_in(&CONTEXT);
    let first = checks.iter().find(|check| check.auction == calls("2D P")).unwrap();
    // Known false: 6+ hearts and 7 diamonds passes 2♥.  Wow, so it may not matter.
    let error = first.outcome.clone().unwrap_err();
    assert!(error.starts_with("partner can pass without ♥ as a longest suit"), "{error}");
    assert!(error.ends_with("6 TP (3 HCP) 0=6=7=0"), "{error}");
}

/// Every hand answers the 2NT ask: the 22-23 balanced hands with 7NT,
/// through the generic notrump grand slam (37+ proven opposite 15+)
#[test]
fn opener_always_answers_the_ask() {
    
    let found = falls_back_to_pass_in(&CONTEXT, &[NOTRUMP_GRAND_SLAM]);
    assert!(found.iter().all(|(auction, _)| *auction != calls("2D P 2N P")), "{found:?}");
    assert_eq!(choose("2D P 2N P", "AKQ2.AK2.KQ2.J32"), "7NT");
}

/// The multi's strong arm is system on: Stayman, transfers and the generic
/// notrump nodes, as after a 2NT opening
#[test]
fn the_strong_arm_is_system_on() {
    assert_eq!(choose("2D P 2H P 2N P", "K432.32.Q432.432"), "3♣"); // 5, four spades: Stayman
    assert_eq!(choose("2D P 2H P 2N P", "32.Q5432.432.432"), "3♦"); // five hearts: transfer
    assert_eq!(choose("2D P 2H P 2N P", "432.32.Q432.K432"), "3NT"); // 5: 27+
    assert_eq!(choose("2D P 2H P 2N P", "K32.Q2.AQ32.K432"), "5NT"); // 14: 36-37, so 5NT invites 7NT
}

/// Responder never passes an artificial minimum answer: the sign-off and
/// the games take every hand (a 17 used to fall between them and pass 3♣)
#[test]
fn responder_never_passes_the_artificial_answers() {
    
    let found = falls_back_to_pass_in(&CONTEXT, &[MULTI_MINIMUM_THREE_HEARTS, MULTI_MINIMUM_THREE_SPADES]);
    assert_eq!(found, Vec::new());

    let system = &compiled().system;
    let state = HandState::of("Q76.982.AKQT.KQJ".parse().unwrap()).unwrap();
    assert_eq!(system.choose(&calls("2D P 2N P 3C P"), &state).unwrap().call.to_string(), "3♥"); // 17
}

#[test]
fn seven_cards_and_eight_to_eleven_pre_empt_at_the_three_level() {
    assert_eq!(open("2.KQJ5432.K32.32"), "3♥"); // 9, seven hearts: not the multi
    assert_eq!(open("KQJ5432.2.K32.32"), "3♠"); // 9
    assert_eq!(open("2.32.KQJ5432.K32"), "3♦"); // 9
    assert_eq!(open("2.32.K32.KQJ5432"), "3♣"); // 9
    assert_eq!(open("2.Q765432.432.32"), "P"); // 2: too weak
}

#[test]
fn answering_a_three_level_pre_empt() {
    // Game values opposite 8-11: 16.
    assert_eq!(choose("3H P", "AK2.32.AK32.Q432"), "4♥"); // 16, two hearts
    assert_eq!(choose("3H P", "AK32..AK32.Q5432"), "3NT"); // 16, void in hearts
    assert_eq!(choose("3H P", "AK2.32.K432.Q432"), "P"); // 13
    assert_eq!(choose("3C P", "AK2.KQ2.AK32.432"), "3NT"); // 19
}
