//! Bidding toward a major game, proved from where the auction stops.

use crate::common::*;
use bridge_bidding::abstractions::knowledge::fit;
use bridge_bidding::abstractions::vocabulary::at_least;
use bridge_bidding::prove::goals::{GoalCheck, Verdict, check_goal};
use bridge_bidding::system::author::Authored;
use bridge_bidding::system::calls;
use bridge_bidding::system::goal::{Goal, Margin};
use bridge_bidding::systems::leo_standard as mine;
use contract_bridge::Suit;
use std::sync::LazyLock;

static CHECKS: LazyLock<Vec<GoalCheck>> = LazyLock::new(|| check_goals_in(&CONTEXT, &[Goal::MajorGame]));

/// The checks at auctions starting with these calls
fn under(prefix: &str) -> Vec<&'static GoalCheck> {
    let prefix = calls(prefix);
    CHECKS.iter().filter(|check| check.auction.starts_with(&prefix)).collect()
}

/// Whether the call is the opening side's, in an uncontested auction: the
/// defenders' games, and ours once they come in, are competition's concern
/// (see `cargo run -- games`)
fn by_the_opening_side(check: &GoalCheck) -> bool {
    use contract_bridge::auction::Call;
    let opening = check.auction.iter().position(|call| *call != Call::Pass).unwrap_or(0);
    let silent = check.auction[opening..].iter().skip(1).step_by(2).all(|call| *call == Call::Pass);
    silent && (check.auction.len() - opening).is_multiple_of(2)
}

fn failures(prefix: &str) -> Vec<String> {
    under(prefix)
        .into_iter()
        .filter(|check| by_the_opening_side(check))
        // The fit-exploration check is its own, indicative concern: see `tests/game_lines.rs`.
        .filter(|check| check.goal == Goal::MajorGame && check.verdict.fails() && check.verdict != Verdict::Unexplored)
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_fit_needs_what_partner_has_not_shown() {
    let opener = UNIVERSE.set_where(|state| state.len(Suit::Hearts) >= 5);
    let raise = fit(Suit::Hearts).resolve(&opener, &UNIVERSE);
    assert_eq!(raise.set(&UNIVERSE), at_least(Suit::Hearts, 3).set(&UNIVERSE));
    assert_eq!(raise.to_string(), "♥ fit");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn after_a_single_raise_every_hand_knows_what_to_do() {
    // 12-14 passes, 15-17 invites, 18-21 bids game; responder accepts with 9-10.
    for raise in ["1H P 2H P", "1S P 2S P"] {
        assert_eq!(failures(raise), Vec::<String>::new(), "{raise}");
    }
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn after_a_raise_of_responder_major_every_hand_knows_what_to_do() {
    // Not after 2♥: see `a_twelve_count_proves_game_opposite_a_minimum`.
    for raise in ["1D P 1S P 3S", "1C P 1S P 4S"] {
        assert_eq!(failures(raise), Vec::<String>::new(), "{raise}");
    }
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn the_raise_lines_reach_game() {
    let reached = |auction: &str| {
        under(auction)
            .iter()
            .any(|check| check.verdict == Verdict::Reached && check.auction == calls(auction))
    };
    assert!(reached("1H P 2H P 4H P"));
    assert!(reached("1H P 2H P 3H P 4H P"));
    assert!(reached("1D P 1S P 2S P 3S P 4S P"));
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn responder_may_pass_one_of_a_major_with_up_to_five() {
    assert!(under("1H P").iter().all(|check| check.auction != calls("1H P") || check.verdict != Verdict::Missed));

    // Without the wider margin there, 21 opposite 5 could hold 26.
    let strict = Authored {
        margin: Margin::default(),
        ..mine::authored()
    };
    let missed = check_goal(&strict, &UNIVERSE, Goal::MajorGame)
        .into_iter()
        .any(|check| check.auction == calls("1H P") && check.verdict == Verdict::Missed);
    assert!(missed);
}

/// Game must be bid only once 25 is proven: a 12-count opposite a 12-14
/// opener holds 24-26, so it may invite
#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn a_twelve_count_may_invite_opposite_a_minimum() {
    assert_eq!(failures("1D P 1H P 2H"), Vec::<String>::new());
}

/// New minor forcing is game forcing: opener shows a major, responder picks
/// the strain, and opener corrects 3NT to 4♠ holding both majors
#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn new_minor_forcing_finds_the_major_game() {
    assert_eq!(failures("1C P 1H P 1NT P 2D"), Vec::<String>::new());
    let reached = |auction: &str| CHECKS.iter().any(|check| check.verdict == Verdict::Reached && check.auction == calls(auction));
    assert!(reached("1C P 1H P 1NT P 2D P 2H P 4H P"));
    assert!(reached("1C P 1H P 1NT P 2D P 2H P 3NT P 4S P"));
}

/// After 1M-1NT, the second suits are 12-17 (agreed 2026-12-10: mostly
/// 12-14), so responder's 2NT invitation and 3-level fit leave opener a
/// clear choice, and the only misses are the accepted ones: a responder
/// short of an invitation passing a 15-17 opener
#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn after_one_notrump_forcing_the_minimum_rebids_are_judged() {
    for rebid in ["1H P 1NT P 2C", "1S P 1NT P 2D", "1S P 1NT P 2H"] {
        for failure in failures(rebid) {
            // Passing the rebid, or escaping back to the major (5-2, not
            // 4-3) and opener passing: the same short-of-an-invite miss.
            let accepted = failure.contains(" P P: missed game")
                || (failure.contains(" P (P): missed game") && (failure.contains("P 2♥ P") || failure.contains("P 2♠ P")));
            assert!(accepted, "{rebid}: {failure}");
        }
    }
}

/// 3M shows six (2026-12-10), so responder with a doubleton has the fit:
/// accepting, it bids 4M, never 3NT
#[test]
fn the_three_level_invite_shows_the_sixth_card() {
    use bridge_bidding::abstractions::state::HandState;
    
    let system = compiled().system.clone();
    let doubleton = HandState::of("32.K32.QJ32.K432".parse().unwrap()).unwrap(); // 9
    assert_eq!(system.choose(&calls("1S P 1NT P 3S P"), &doubleton).unwrap().call.to_string(), "4♠");
}
