//! Responding as a passed hand, uncontested: nothing forces game, and the
//! major raises are Drury.

use crate::common::*;
use bridge_bidding::prove::goals::{GoalCheck, Verdict};
use bridge_bidding::system::goal::Goal;
use bridge_bidding::system::calls;
use contract_bridge::auction::Call;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use bridge_bidding::blocks::constructive::major_responses::JACOBY;
use bridge_bidding::blocks::constructive::major_responses::JUMP_RAISE;
use bridge_bidding::blocks::constructive::passed_hand::PASSED_HAND_TWO_NT;
use bridge_bidding::blocks::constructive::major_responses::SINGLE_RAISE;
use bridge_bidding::blocks::constructive::major_responses::SPLINTER;
use bridge_bidding::blocks::constructive::responses::TWO_DIAMONDS_OVER_CLUBS;
use bridge_bidding::blocks::constructive::minor_responses::TWO_NT_OVER_A_MINOR;
use bridge_bidding::blocks::constructive::responses::TWO_OVER_ONE_RESPONSE;
use bridge_bidding::blocks::constructive::passed_hand::DRURY_THREE_M;
use bridge_bidding::blocks::constructive::passed_hand::DRURY_TWO_CLUBS;
use bridge_bidding::blocks::constructive::passed_hand::DRURY_TWO_DIAMONDS;
use bridge_bidding::blocks::constructive::passed_hand::DRURY_TWO_M;

static CHECKS: LazyLock<Vec<GoalCheck>> = LazyLock::new(|| check_goals_in(&CONTEXT, &[Goal::MajorGame]));

/// The nodes offering calls after an auction
fn nodes(auction: &str) -> BTreeSet<String> {
    let auction = calls(auction);
    compiled()
        .system
        .positions
        .iter()
        .find(|position| position.auction == auction)
        .map(|position| position.rules.iter().filter_map(|rule| rule.origin.clone()).collect())
        .unwrap_or_default()
}


const GAME_FORCING: [&str; 6] = [TWO_OVER_ONE_RESPONSE, TWO_DIAMONDS_OVER_CLUBS, JACOBY, SPLINTER, SINGLE_RAISE, JUMP_RAISE];
const DRURY: [&str; 4] = [DRURY_TWO_M, DRURY_TWO_CLUBS, DRURY_TWO_DIAMONDS, DRURY_THREE_M];

#[test]
fn a_passed_hand_has_drury_and_nothing_game_forcing() {
    for auction in ["P P 1H P", "P P 1S P", "P P P 1H P"] {
        let offered = nodes(auction);
        for node in DRURY.iter().chain(&[PASSED_HAND_TWO_NT]) {
            assert!(offered.contains(*node), "{auction}: {node}");
        }
        for node in GAME_FORCING {
            assert!(!offered.contains(node), "{auction}: {node}");
        }
    }
    for auction in ["P P 1C P", "P P P 1D P"] {
        let offered = nodes(auction);
        assert!(!offered.contains(TWO_OVER_ONE_RESPONSE) && !offered.contains(TWO_DIAMONDS_OVER_CLUBS), "{auction}");
        assert!(offered.contains(TWO_NT_OVER_A_MINOR), "{auction}");
    }
}

#[test]
fn an_unpassed_hand_has_no_drury() {
    for auction in ["1H P", "P 1H P"] {
        let offered = nodes(auction);
        assert!(DRURY.iter().all(|node| !offered.contains(*node)), "{auction}");
    }
    assert!(nodes("1H P").contains(JACOBY));
}

#[test]
fn drury_raises_by_support_and_strength() {
    assert_eq!(choose("P P 1H P", "K32.Q32.J432.432"), "2♥"); // 6, three hearts
    assert_eq!(choose("P P 1H P", "A32.K32.Q432.J32"), "2♣"); // 10, three hearts
    assert_eq!(choose("P P 1H P", "K32.Q432.J32.432"), "2♦"); // 6, four hearts
    assert_eq!(choose("P P 1H P", "A32.K432.Q32.J32"), "3♥"); // 10, four hearts
    assert_eq!(choose("P P 1H P", "2.KQ32.KJ32.Q432"), "3♥"); // 11, a singleton: no splinter
    assert_eq!(choose("P P 1S P", "K432.Q32.J32.432"), "2♦"); // 6, four spades
}

#[test]
fn a_passed_hand_bids_two_notrump_with_eleven_balanced() {
    // 11, four hearts and two spades: no 2♥ to bid over 1♠.
    assert_eq!(choose("P P 1S P", "32.AJ32.K432.QJ2"), "2NT");
    // Without the balanced 11, 1NT as before.
    assert_eq!(choose("P P 1S P", "32.QJ32.K432.J32"), "1NT");
}

#[test]
fn opener_answers_drury_by_strength() {
    let two_clubs = "P P 1H P 2C P";
    assert_eq!(choose(two_clubs, "A2.KQ432.K32.432"), "2♥"); // 12
    assert_eq!(choose(two_clubs, "A2.KQ432.K32.J32"), "3♥"); // 13
    assert_eq!(choose(two_clubs, "A2.KQ432.KJ2.Q32"), "4♥"); // 15
    let two_diamonds = "P P 1H P 2D P";
    assert_eq!(choose(two_diamonds, "A2.KQ432.K32.J32"), "2♥"); // 13
    assert_eq!(choose(two_diamonds, "A2.KQ432.KJ2.Q32"), "3♥"); // 15
    assert_eq!(choose(two_diamonds, "A2.AKQ32.KJ2.Q32"), "4♥"); // 19
}

/// Failures of the major-game goal by the opening side, uncontested
fn failures(prefix: &str) -> Vec<String> {
    let prefix = calls(prefix);
    CHECKS
        .iter()
        .filter(|check| check.auction.starts_with(&prefix))
        .filter(|check| {
            let opening = check.auction.iter().position(|call| *call != Call::Pass).unwrap_or(0);
            let silent = check.auction[opening..].iter().skip(1).step_by(2).all(|call| *call == Call::Pass);
            silent && (check.auction.len() - opening).is_multiple_of(2)
        })
        .filter(|check| check.goal == Goal::MajorGame && check.verdict.fails() && check.verdict != Verdict::Unexplored)
        .map(ToString::to_string)
        .collect()
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn after_drury_every_hand_knows_what_to_do() {
    let all: Vec<String> = ["P P 1H P 2H", "P P 1H P 2C", "P P 1H P 2D", "P P 1H P 3H", "P P 1S P 2C", "P P 1S P 2D"]
        .into_iter()
        .flat_map(failures)
        // Known and kept (the agreed bands): the bottom of each invitation
        // can't reach 25 opposite a passed hand, which holds at most 11 (so
        // 2♣ is really 10-11) and 9 after 2M or 2♦.  15 opposite 6-9 and 13
        // opposite 10-11 invite anyway, and accept on 23 and 24.
        .filter(|failure| {
            let invite = failure.contains("bids or invites game where it's ruled out") || failure.contains("bad game");
            let bottom = failure.contains("e.g. 15 TP") || failure.contains("e.g. 13 TP");
            !(invite && bottom)
        })
        .collect();
    assert_eq!(all, Vec::<String>::new());
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn the_drury_lines_reach_game() {
    let reached =
        |auction: &str| CHECKS.iter().any(|check| check.verdict == Verdict::Reached && check.auction == calls(auction));
    for auction in ["P P 1H P 2C P 4H P", "P P 1H P 2D P 4H P", "P P 1H P 3H P 4H P"] {
        assert!(reached(auction), "{auction}");
    }
}

/// Over opener's 3M, responder accepts with the top of what it showed.
/// (The accepted lines include the bottom invitations, so the checker calls
/// them bad games rather than reached: see above.)
#[test]
fn responder_accepts_the_invitation_with_the_top() {
    assert_eq!(choose("P P 1H P 2C P 3H P", "A32.K32.Q432.Q32"), "4♥"); // 11
    assert_eq!(choose("P P 1H P 2C P 3H P", "A32.K32.Q432.J32"), "P"); // 10
    assert_eq!(choose("P P 1H P 2D P 3H P", "K32.Q432.Q32.J32"), "4♥"); // 8
    assert_eq!(choose("P P 1H P 2D P 3H P", "K32.Q432.J32.432"), "P"); // 6
    assert_eq!(choose("P P 1H P 2H P 3H P", "K32.Q32.Q432.J32"), "4♥"); // 8
    assert_eq!(choose("P P 1H P 2H P 3H P", "K32.Q32.J432.432"), "P"); // 6
}

/// Once Drury agrees the major, opener with slam values cue bids, like any
/// agreed fit (2026-12-18); otherwise the generic major game
#[test]
fn opener_cue_bids_over_drury_with_slam_values() {
    assert_eq!(choose("P P 1S P 2C P", "AKQ32.A32.KQ32.2"), "4♣"); // 20: club control
    assert_eq!(choose("P P 1S P 2C P", "AKQ32.432.KQ32.2"), "4♠"); // 16: game
}
