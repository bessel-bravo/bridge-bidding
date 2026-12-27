//! First answers once both sides have acted: after a takeout double, the
//! advancer over an overcall, and the responder over interference.

use crate::common::*;
use bridge_bidding::blocks::competitive::part_scores::COMPETITIVE_GAME;

#[test]
fn compete_to_game_in_our_fit_over_their_three_level() {
    // P P 1♠ (2♥) 2♠ (3♥) ?: six spades opposite partner's 3+ (6-9) is a
    // nine-card fit. 15 TP opposite the 7 or so we expect is 22: game by
    // expectation. With 13 (20 expected) the table reaches 4♠, but the
    // competitive game also needs 22+ expected: 3♠.
    assert_eq!(choose("P P 1S 2H 2S 3H", "AKJ654.32.K32.32"), "3♠");
    assert_eq!(choose("P P 1S 2H 2S 3H", "AKJ654.A2.K32.32"), "4♠");
    let node = chosen_node("P P 1S 2H 2S 3H", "AKJ654.A2.K32.32");
    assert!(bridge_bidding::system::origin_includes(&node, COMPETITIVE_GAME), "{node}");
}

#[test]
fn notrump_in_the_messy_auction() {
    // 1♦ (1♥) 1♠ (2♥) ?: 19 TP opposite partner's free 1♠ (8+) is 27+
    // proven, and the ♥A stops theirs: 3NT.
    assert_eq!(choose("1D 1H 1S 2H", ".AT65.A9643.AKQ2"), "3NT");
    // Without a heart stopper, no notrump.
    assert!(!choose("1D 1H 1S 2H", ".T65.A96432.AKQ2").contains("NT"));
    // 1♣ (P) 1♦ (1♥) ?: 13 TP and a heart stopper expect 22+ opposite an
    // unlimited response, game not proven: 2NT.
    // 2026-12-18: partner's pass is read as shown (0-11 now strong hands
    // have bids), so d* is lower and 13 expects 19-21: 1NT.
    // 2026-12-22: LHO's pass of 1♣ declined to overcall, read as 0-11, so
    // d* is higher again and 13 expects 22+: 2NT.
    assert_eq!(choose("1C P 1D 1H", "K32.K32.Q2.AJ432"), "2NT");
}

#[test]
fn compete_in_our_fit_needs_a_proven_fit() {
    // 1♦ (1♥) 1♠ (2♥) ?: a spade void and 19 TP is no fit, however strong.
    assert_ne!(choose("1D 1H 1S 2H", ".AT65.A9643.AKQ2"), "2♠");
}




#[test]
fn after_a_takeout_double() {
    assert_eq!(choose("1H X P", "432.432.5432.432"), "2♦"); // 0: longest, cheapest
    assert_eq!(choose("1H X P", "Q432.432.K32.J32"), "1♠"); // 6, four spades: the major
    assert_eq!(choose("1H X P", "K432.32.AQJ32.32"), "3♦"); // 10 (11 HCP and AK would be 12 TP), five diamonds: a jump
    // Notrump from partner's 12+ minimum.
    assert_eq!(choose("1H X P", "K32.Q32.KJ32.J32"), "1NT"); // 10, hearts stopped, no major
    assert_eq!(choose("1H X P", "K32.KQ2.QJ32.J32"), "2NT"); // 12
    assert_eq!(choose("1H X P", "K32.KQ2.KJ32.Q32"), "3NT"); // 14
    assert_eq!(choose("1H X P", "AK32.32.KJ32.Q32"), "2♥"); // 13, four spades: cue bid
    assert_eq!(choose("1H X P", "2.KJT987.K32.Q32"), "P"); // 9, six hearts: 21 between us, penalty pass
}

#[test]
fn over_a_weak_two_the_takeout_answers_move_up_a_band() {
    // Partner must answer at the 3 level: +3 to each band, so 0-11 cheapest.
    assert_eq!(choose("2S X P", "432.5432.5432.32"), "3♥"); // 0
    assert_eq!(choose("2S X P", "432.KJ32.Q432.K2"), "3♥"); // 9: no longer a jump to game
    assert_eq!(choose("2S P P X P", "JT4.QJT2.J842.A8"), "3♥"); // 9, the practice deal that bid 4♥
    assert_eq!(choose("2S X P", "32.K32.A2.KQJ432"), "4♣"); // 13, no spade stopper: a jump
}

#[test]
fn the_advancer_over_an_overcall() {
    // The advancer's own d* index (2026-12-18): the bands as written.
    assert_eq!(choose("1H 1S P", "K32.432.Q432.J32"), "2♠"); // 6-9 with three spades
    assert_eq!(choose("1H 1S P", "Q432.432.K432.32"), "3♠"); // 5-7 with four: a jump
    assert_eq!(choose("1H 1S P", "K32.32.AQ432.K32"), "2♥"); // 10-15 with a fit: cue raise
    assert_eq!(choose("1H 1S P", "32.432.AKJ32.K32"), "2♦"); // 11+ with five diamonds
    assert_eq!(choose("1H 1S P", "32.KJ3.AQ32.Q432"), "1NT"); // 12, hearts stopped
}

#[test]
fn the_responder_over_an_overcall() {
    assert_eq!(choose("1H 1S", "32.K32.Q432.J432"), "2♥"); // 6, three hearts
    assert_eq!(choose("1H 1S", "32.K32.AQ32.Q432"), "2♠"); // 11, a fit: cue raise
    assert_eq!(choose("1H 1S", "432.32.KJ32.KQ32"), "X"); // 9, no spade stopper
    // The negative double has no maximum: 11 with both majors over 1♣ (1♦).
    assert_eq!(choose("1C 1D", "J954.KT92.K7.A42"), "X");
    assert_eq!(choose("1H 1S", "Q32.32.KJ32.Q432"), "1NT"); // 8, spades stopped
}

#[test]
fn over_a_cue_raise_decline_at_three_accept_at_four() {
    assert_eq!(choose("1D 1H P 2D P", "32.KJ432.Q32.K32"), "3♥"); // 9
    assert_eq!(choose("1D 1H P 2D P", "A2.AKJ32.32.K432"), "4♥"); // 15
}

#[test]
fn a_cue_raised_minor_with_game_values_and_no_stopper_bids_five() {
    // Seed 85 deal 6, a queen stronger: since 2026-12-18 the passed
    // advancer's cue raise starts at 10, so game values need 15.  No spade
    // stopper, 28 not proven: 5♦.
    assert_eq!(choose("P P 1S 2D P 2S P", "62.T8.AQJ954.AKQ"), "5♦");
    // With the stopper, 3NT.
    assert_eq!(choose("P P 1S 2D P 2S P", "K2.T8.AQJ954.AKQ"), "3NT");
}

#[test]
fn in_the_soup_compete_in_a_shown_fit_or_pass() {
    // Three players have acted.  Partner overcalled 1♠ and they raised:
    // with three spades our fit is shown (five and three), and the HCP we
    // expect decide the level.
    assert_eq!(choose("1H 1S 2H", "K32.432.QJ32.432"), "2♠"); // 6
    assert_eq!(choose("1H 1S 2H", "K32.432.AQ32.K32"), "3♠"); // 12: 19-21 between us
    assert_eq!(choose("1H 1S 2H", "32.5432.QJ32.432"), "P"); // no fit shown
    // After a takeout double and their raise, nothing of ours is shown.
    assert!(!has_rules("1H X 2H") || choose("1H X 2H", "K32.432.QJ32.432") == "P");
    // Opener after 1♥ X P 2♣, partner silent: our fit is only my hearts,
    // so it competes only with eight of them (a proven fit, 2026-12-12).
    assert_eq!(choose("1H X P 2C", "K32.AQ432.K32.32"), "P"); // 12
    assert_eq!(choose("1H X P 2C", "Q32.AQJ432.Q32.2"), "P"); // 12 TP, six hearts: 13 TP needed (15 HCP before total points)
    assert_eq!(choose("1H X P 2C", "K32.AQJ432.KQ2.2"), "P"); // 15, six hearts: no fit
    assert_eq!(choose("1H X P 2C", "Q2.AQJ5432.Q32.2"), "P"); // seven hearts: no fit yet
    assert_eq!(choose("1H X P 2C", "K.AQJ65432.K32.2"), "3♥"); // 13, eight hearts: d* (2026-12-17) expects 6 opposite (a pass under a takeout double), 20 between us: three, not game (22)
}

#[test]
fn responders_free_two_notrump_is_eleven_to_twelve() {
    // Seed 85 deal 37: 11 with clubs stopped over their two-level overcall.
    assert_eq!(choose("P 1D 2C", "65.KQ6.KT76.K942"), "2NT");
    // Over a one-level overcall: 1NT 8-10, 2NT 11-12, 3NT 13+.
    assert_eq!(choose("1H 1S", "KJ2.32.QJ32.K432"), "1NT"); // 10
    assert_eq!(choose("1H 1S", "KJ2.32.KJ32.K432"), "2NT"); // 11
    assert_eq!(choose("1H 1S", "KJ2.32.AQ32.K432"), "3NT"); // 13
}

#[test]
fn a_weak_two_opener_competes_only_in_a_shown_fit() {
    // 2♥ 2♠ P P: partner has shown no hearts, so nothing competes in hearts.
    // Since d* (2026-12-17) the reopening menu is priced like any opener's
    // (the weak two's -6 is gone): a 6-11 weak two never reaches the 12 a
    // double of 2♠ needs, so nothing is on offer here.
    assert!(!has_rules("2H 2S P P"));
}

#[test]
fn preempts_need_the_opponents_to_hold_game_values() {
    // Three passes leave both opponents with 11 at most: no weak two.
    assert_eq!(choose("P P P", "KJ932.32.Q432.32"), "P");
    assert_eq!(choose("", "KJ932.32.Q432.32"), "2♠");
}

#[test]
fn a_competitive_raise_pays_for_its_level() {
    // 2♠ 3♥ P: the cheapest raise is 4♥, which needs 12 (6, +3 a level above
    // two) and stops at 9, so a 7-count with three hearts passes.
    assert_eq!(choose("2S 3H P", "KQ74.762.Q53.653"), "P");
    assert_eq!(choose("1H 1S", "32.K32.Q432.J432"), "2♥"); // 6 at the 2 level
}

#[test]
fn the_strong_doubler_bids_again() {
    // The strong double is always 18+: 16 in the balancing seat over a weak
    // two overcalls (11+ at the 3 level), and 19 doubles then shows its minor.
    assert_eq!(choose("2H P P", "KT.AJ6.AQJ852.J4"), "3♦");
    assert_eq!(choose("2H P P", "KT.AJ6.AKQJ52.A4"), "X");
    assert_eq!(choose("2H P P X P 3C P", "KT.AJ6.AKQJ52.A4"), "3♦");
    // 19 with four spades, then with nothing to show: notrump.
    assert_eq!(choose("1H X P 2C P", "AK32.32.AK32.KQ2"), "2♠");
    assert_eq!(choose("1H X P 2C P", "AK2.KQ2.AK32.Q32"), "2NT");
}

#[test]
fn in_competition_a_proven_game_comes_first() {
    // 25 opposite 0+: game values.  Five spades bids game, without a
    // five-card major 3NT, not the strong double's rebid.
    assert_eq!(choose("2H P P X P 2S P", "AKJ42.AKQJ4.A.K8"), "4♠");
    assert_eq!(choose("2H P P X P 2S P", "AKJ4.AKQ.AQ32.K8"), "3NT");
    // 19 has no game values yet, so it describes.
    assert_eq!(choose("2H P P X P 2S P", "AKJ4.AK2.AQ32.82"), "3♠");
}

#[test]
fn opener_reopens_after_an_overcall_and_two_passes() {
    // Short in theirs: double, 9+ over a one-level overcall, 3 more a level:
    // over 2♥, 12.
    assert_eq!(choose("1C 1H P P", "K32.2.Q32.AKJ432"), "X");
    assert_eq!(choose("1S 2H P P", "AKJ32.2.Q432.K32"), "X"); // 12
    // 2+ of theirs: six of mine (15+ at two), a new five-card suit, notrump.
    assert_eq!(choose("1C 1H P P", "K2.32.A32.AKJ432"), "2♣"); // 15
    assert_eq!(choose("1C 1H P P", "K2.32.Q32.AQJ432"), "P"); // 12: 2♣ needs 15
    assert_eq!(choose("1C 1H P P", "KQ32.32.Q2.AKJ32"), "P"); // four spades: not a second suit in competition
    assert_eq!(choose("1C 1H P P", "K32.K32.Q32.AJ32"), "1NT"); // 13, hearts stopped
    // Long in theirs, nothing to show: pass.
    assert_eq!(choose("1S 2H P P", "KQJ32.KJ32.Q32.2"), "P"); // 14 TP
    // A reopening new suit is a lower five-card suit, so 1♣ 1♥ P P 1♠ is gone.
    assert!(!has_rules("1C 1H P P 1S P"));
}

#[test]
fn every_double_is_answered_alike() {
    // Over opener's reopening double, responder (a passed hand): five of
    // theirs with 20 between us passes; three of opener's suit raises.  The
    // practice deal's West: 3 HCP, so not the pass: three hearts, 2♥.
    assert_eq!(choose("1H 2D P P X P", "T32.J92.J7432.J7"), "2♥");
    assert_eq!(choose("1H 2D P P X P", "T32.J2.KQ743.Q72"), "P"); // 8 + 12: 20
    assert_eq!(choose("1H 2D P P X P", "QT32.2.J743.J732"), "2♠"); // no fit: a suit
    // Over a negative double, opener (12+): 12-14 cheapest, 15-17 a jump,
    // six of mine rebid, notrump with their suit stopped.
    assert_eq!(choose("1C 1H X P", "K432.32.AQ2.KJ32"), "1♠");
    assert_eq!(choose("1C 1D X P", "AK32.32.AQ2.KJ32"), "2♠"); // 2026-12-18: 3 cheaper over 1m again (a price), so 5+ opposite: 17 jumps
    assert_eq!(choose("1C 1H X P", "AK32.32.AQ2.KJ32"), "2♥"); // 17 opposite 8+ over 1♥: game values, cue bid
    assert_eq!(choose("1C 1H X P", "AK32.32.KJ2.KJ32"), "2♠"); // 15: a jump (16+ opposite 8+ cue-bids)
    assert_eq!(choose("1C 1H X P", "K2.32.A32.AKJ432"), "2♣"); // six clubs
    assert_eq!(choose("1C 1H X P", "K32.KJ2.Q32.AJ32"), "1NT"); // 14, hearts stopped
}

/// Opener's reopening new suit needs five; answering the negative double
/// and uncontested, four
#[test]
fn second_suit_in_competition_has_five() {
    // 1♦ (1♠) X (P): a new minor with four, as standard.
    assert_eq!(choose("1D 1S X P", "32.K3.AQ32.KJ432"), "2♣");
    assert_eq!(choose("1D 1S X P", "32.K32.AQ32.K432"), "2♣");
    // 1♦ (1♠) P (P): reopening, five.
    assert_eq!(choose("1D 1S P P", "32.K3.AQ32.KQJ32"), "2♣");
    // With 18+ the reopening double, whatever the shape, before notrump;
    // a suit to show still comes first.
    assert_eq!(choose("1D 1S P P", "32.K3.AQ32.AKJ32"), "2♣");
    assert_eq!(choose("1D 1S P P", "K2.K32.AQ32.AKJ2"), "X");
    // Seed 85 deal 37: 18 TP, two of theirs.
    assert_eq!(choose("P 1D 2C P P", "Q2.AT84.AQJ84.A7"), "X");
    assert_ne!(choose("1D 1S P P", "32.K32.AQ32.AK32"), "2♣");
    // Uncontested, four clubs are enough.
    assert_eq!(choose("1D P 1S P", "2.K32.AQ432.K432"), "2♣");
}

#[test]
fn a_sandwich_takeout_double_is_answered() {
    // P P 1♦ P / 1♠ P 2♠ X / P: partner's double of their two suits is
    // answered as any takeout double.  1 HCP and five clubs: the cheapest
    // in the longest unbid suit, not a pass.
    assert_eq!(choose("P P 1D P 1S P 2S X P", "872.J53.76.T7654"), "3♣");
    // The penalty pass needs five of the suit doubled, not of their other suit.
    assert_eq!(choose("P P 1D P 1S P 2S X P", "2.J53.KQ7654.Q76"), "3♥"); // 3-3: the higher
}
