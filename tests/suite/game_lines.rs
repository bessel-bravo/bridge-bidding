//! The lines toward notrump games, after game forces, and after the weak
//! twos' 2NT ask: example hands, and the game checks over them.

use crate::common::*;
use bridge_bidding::prove::goals::{GoalCheck, Verdict};
use bridge_bidding::system::goal::Goal;
use std::sync::LazyLock;

static CHECKS: LazyLock<Vec<GoalCheck>> = LazyLock::new(|| check_goals_in(&CONTEXT, &Goal::ALL));


#[test]
fn over_the_inverted_minor_majors_show_stoppers() {
    // 12-13: 2M with exactly one stopper, else 2NT (agreed 2026-12-29).
    assert_eq!(choose("1C P 2C P", "A2.432.K2.KQ5432"), "2♠"); // 12, spades only
    assert_eq!(choose("1C P 2C P", "A2.K32.Q2.KJ5432"), "2NT"); // 13, both
    assert_eq!(choose("1C P 2C P", "432.42.AQ2.KQJ32"), "2NT"); // 12 TP, no stopper
    // Five-four in the minors, no major stopper (2026-12-29): 2♦ at 12-13,
    // the other minor at the 3 level with 14+.
    assert_eq!(choose("1C P 2C P", "432.4.KQ32.KQJ32"), "2♦");
    assert_eq!(choose("1C P 2C P", "432.4.AK32.AKJ32"), "3♦");
    assert_eq!(choose("1D P 2D P", "432.4.AKJ32.AK32"), "3♣");
    // 14+: 3M with one, 3m with none, 3NT with both, game forcing.
    assert_eq!(choose("1C P 2C P", "32.A32.AK.KQ5432"), "3♥"); // 16, hearts only
    assert_eq!(choose("1C P 2C P", "32.432.AK2.AKQ32"), "3♣"); // 16, neither
    assert_eq!(choose("1C P 2C P", "A2.K32.A2.KQ5432"), "3NT"); // 16, both
    // Responder over the 2-level stopper: 3NT with the other, else a game
    // state (5m with nine clubs), 3m with 11-12.
    assert_eq!(choose("1C P 2C P 2S P", "32.A32.Q32.AKJ32"), "3NT"); // 14, hearts stopped
    assert_eq!(choose("1C P 2C P 2S P", "32.432.KQ2.AKJ32"), "5♣"); // 13, no heart stopper: the 9-card fit
    assert_eq!(choose("1C P 2C P 2S P", "32.432.K32.AKJ32"), "3♣"); // 11
    // Over 2NT: 11-12 passes; game values show stoppers.
    assert_eq!(choose("1C P 2C P 2N P", "32.432.K32.AKJ32"), "P"); // 11
    assert_eq!(choose("1C P 2C P 2N P", "32.A32.Q32.AKJ32"), "3♥"); // 14, hearts only
    assert_eq!(choose("1C P 2C P 2N P", "32.432.KQ2.AKJ32"), "3♣"); // 13, neither
    assert_eq!(choose("1C P 2C P 2N P", "A2.A32.Q32.KJ432"), "3NT"); // 14, both
    // Opener over the check: 3NT with the open major, else a game state
    // (5♣ on the 9-card fit).
    assert_eq!(choose("1C P 2C P 2N P 3H P", "A32.432.K2.KQ432"), "3NT"); // ♠A
    assert_eq!(choose("1C P 2C P 2N P 3H P", "432.Q32.K2.AKJ32"), "5♣");
}

#[test]
fn over_two_notrump_a_balanced_thirteen_bids_game() {
    assert_eq!(choose("1D P 2N P", "A32.K32.QJ32.K32"), "3NT");
    assert_eq!(choose("1D P 2N P", "A2.A32.KQJ432.32"), "3♥"); // 14, unbalanced
}

#[test]
fn after_one_notrump_responder_invites_by_shape() {
    assert_eq!(choose("1C P 1H P 1N P", "32.KJ432.A32.QJ2"), "2♥"); // 11, five hearts
    assert_eq!(choose("1C P 1H P 1N P", "KJ32.QJ32.K2.J32"), "2♠"); // 11, 4-4
    assert_eq!(choose("1C P 1H P 1N P", "K32.QJ32.K32.Q32"), "2NT"); // 11, balanced
    assert_eq!(choose("1C P 1H P 1N P", "K32.AJ32.K32.Q32"), "3NT"); // 13
    assert_eq!(choose("1C P 1H P 1N P 2H P", "K32.Q32.AJ32.A32"), "4♥"); // 14, three hearts
}

#[test]
fn fourth_suit_forcing_is_game_forcing() {
    assert_eq!(choose("1D P 1H P 2C P", "K32.AJ32.K2.Q432"), "2♠");
    assert_eq!(choose("1D P 1H P 2C P 2S P", "A2.K3.Q8432.A432"), "2NT"); // 13, a minimum
    // Changed 2026-12-18: the minor denies a stopper in the fourth suit;
    // with one, 3NT.
    assert_eq!(choose("1D P 1H P 2C P 2S P", "A2.3.KQ832.AJ432"), "3NT"); // ♠A
    assert_eq!(choose("1D P 1H P 2C P 2S P", "32.A.KQ832.AJ432"), "3♦"); // no ♠ stopper
}

/// The 2-over-1 rebids: a major fit, six cards, 5-5, a 5-4, then 2NT
#[test]
fn after_two_over_one_opener_shows_shape() {
    assert_eq!(choose("1H P 2D P", "32.AK5432.K32.32"), "2♥"); // six
    assert_eq!(choose("1H P 2D P", "AJ32.AK432.32.32"), "2♠"); // 5-4
    assert_eq!(choose("1H P 2C P", "2.AK432.AJ432.32"), "3♦"); // 5-5
    assert_eq!(choose("1S P 2H P", "AK432.Q32.K32.32"), "3♥"); // heart fit
    assert_eq!(choose("1H P 2D P", "AJ32.AK5432.32.2"), "2♠"); // 6-4 majors: the four first
    assert_eq!(choose("1H P 2D P 2S P 2N P", "AJ32.AK5432.32.2"), "3♥"); // then the sixth
    assert_eq!(choose("1H P 2D P 2H P", "32.Q2.AKJ32.K432"), "3♥"); // two-card fit with six: confirmed at 3
    // Over a minor opening the minor fit comes before six of mine; over a
    // major, six of mine first (2026-12-18).
    assert_eq!(choose("1C P 2D P", "2.32.KJ32.AKJ432"), "3♦");
    assert_eq!(choose("1H P 2D P", "2.AKJ432.KJ32.32"), "2♥");
    // Raising the minor comes before a 3-level new suit (2026-12-18).
    assert_eq!(choose("1H P 2D P", ".AKJ32.KJ32.Q432"), "3♦");
}

#[test]
fn after_the_weak_two_ask_responder_places_game() {
    assert_eq!(choose("2D P 2N P 3C P", "AK2.Q2.AK32.5432"), "3♥"); // 16: sign off
    assert_eq!(choose("2D P 2N P 3C P", "AK2.Q2.AK32.A432"), "4♥"); // 20, fit
    assert_eq!(choose("2D P 2N P 3H P", "AK32.2.AK32.Q432"), "3NT"); // no fit
    assert_eq!(choose("2H P", "AK2.Q2.AK32.5432"), "2NT");
    assert_eq!(choose("2H P 2N P", "2.KJ432.Q432.432"), "3♦"); // 6, diamonds
    assert_eq!(choose("2H P 2N P", "2.KQ432.Q432.K32"), "3♥"); // 10: maximum
}

/// Game-forcing auctions stop at 3NT or higher: the force is never dropped
#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn game_forcing_auctions_reach_game() {
    let dropped: Vec<String> = CHECKS
        .iter()
        .filter(|check| check.goal == Goal::AnyGame && check.verdict == Verdict::ForceDropped)
        .map(ToString::to_string)
        .collect();
    assert_eq!(dropped, Vec::<String>::new());
}

/// Over the pre-emptive major, 18-19 invites: 3M with a fit, 3m with a long
/// minor, else 2NT; responder accepts with 6-7 (24 opposite an invitation)
#[test]
fn over_the_preempt_eighteen_to_nineteen_invites() {
    assert_eq!(choose("1D P 2S P", "KT3.AJ3.AJ76.KQ7"), "3♠"); // 18, a fit
    assert_eq!(choose("1D P 2S P", "2.AJ3.AKJ76.KQ72"), "3♦"); // 19, no fit, five diamonds
    assert_eq!(choose("1D P 2S P", "2.AKJ3.AJ76.KQ72"), "2NT"); // 19, 1=4=4=4
    assert_eq!(choose("1D P 2S P 3S P", "QJ9874.K52.5.J54"), "4♠"); // 7: accepts
    assert_eq!(choose("1D P 2S P 3D P", "QJ9874.852.5.J54"), "3♠"); // 4: signs off
}

#[test]
fn over_the_two_notrump_relay_a_second_suit_has_four() {
    let relay = "1S P 1N P 2N P 3C P";
    assert_eq!(choose(relay, "AKQ432.K2.A2.K32"), "3♠"); // six spades
    assert_eq!(choose(relay, "AKQ32.KQ32.A2.32"), "3♥"); // four hearts
    assert_eq!(choose(relay, "AKQ32.2.KQ32.A32"), "3♦"); // four diamonds
    assert_eq!(choose(relay, "AKQ32.K32.A32.K2"), "3NT"); // balanced
    assert_eq!(choose(relay, "AKQ32.K2.A2.KJ32"), "3NT"); // clubs: not shown
    // Responder with four hearts raises the second suit.
    assert_eq!(choose("1S P 1N P 2N P 3C P 3H P", "2.KJ32.K432.Q432"), "4♥");
}

/// Notrump slams by total points alone: 6NT at 34 proven, 7NT at 37
#[test]
fn notrump_slams_by_points() {
    assert_eq!(choose("1N P", "AK2.Q32.AQJ2.K32"), "6NT"); // 19 opposite 15-17: 34+
    assert_eq!(choose("1N P", "AK2.KQ2.AKJ2.K32"), "7NT"); // 23: 38+
    assert_eq!(choose("1N P", "K32.K32.AQ32.KQ2"), "4NT"); // 17: 32-34, quantitative
    assert_eq!(choose("1N P", "K32.Q32.Q432.K32"), "3NT"); // 10: slam out of reach
}

/// Quantitative notrump invitations, directly over partner's natural
/// notrump limited to 3 wide: 4NT where 34 is possible but not proven, 5NT
/// likewise for 37 (34 proven); partner accepts once the slam's points are
/// proven
#[test]
fn quantitative_notrump_invitations() {
    // 1♣-1♠-2NT is 18-21 any shape, artificial and game forcing here: not
    // a natural limited notrump, so no invitation over it.
    assert_ne!(choose("1C P 1S P 2N P", "AJ32.K32.QJ2.A32"), "4NT");
    // Never over a suit rebid, or opposite an unlimited opener.
    assert_ne!(choose("1H P 1S P 3H P", "AKJ2.32.KQ32.K32"), "4NT");
    assert_ne!(choose("1H P", "AK2.32.KQ32.KJ32"), "4NT");
    assert_eq!(choose("1N P 4N P", "A32.K32.KQ2.KQ32"), "6NT"); // 17 accepts
    assert_eq!(choose("1N P 4N P", "A32.K32.KQ2.K432"), "P"); // 15 declines
    assert_eq!(choose("1N P", "AK2.KQ2.AQ32.K32"), "5NT"); // 21: 36-38
}

/// 5m is a fallback for when we can't reach 3NT, never a pull from it
#[test]
fn no_minor_game_after_our_three_notrump() {
    // W 14 with five spades and four clubs, opposite 1♣-1♠-2NT-3♦-3NT.
    assert_ne!(choose("1C P 1S P 2N P 3D P 3N P", "AKJ32.32.Q2.KJ32"), "5C");
}

/// Uncontested, opener's second suit needs only four
#[test]
fn opener_second_suit_has_four() {
    assert_eq!(choose("1D P 1S P", "K2.Q3.KQ832.A432"), "2♣"); // 5-4, 12-14
    assert_eq!(choose("1D P 1S P", "A2.K3.QJ832.A432"), "2♣"); // 5-4, 15-17
    assert_eq!(choose("1D P 1S P", "2.KJ32.AQ32.K432"), "2♣"); // 1=4=4=4, 13
    assert_eq!(choose("1D P 1S P", "K2.3.KQ832.AJ432"), "2♣"); // 5-5
}

/// After opener's two-suited rebid: 6-10 at the 2 level, 11-12 at the 3
/// level, and opener invites with 15-17 after the 2-level preference
#[test]
fn after_the_two_suiter_invite_bands() {
    assert_eq!(choose("1H P 1S P 2D P", "K8432.Q32.J3.Q32"), "2♥"); // 8, preference
    // 8, more diamonds: opener may have only four (2026-12-12), so prefer hearts
    assert_eq!(choose("1H P 1S P 2D P", "K8432.Q3.J32.Q32"), "2♥");
    assert_eq!(choose("1H P 1S P 2D P", "KJ8432.Q3.J3.432"), "2♠"); // 7, six spades
    assert_eq!(choose("1H P 1S P 2D P", "KQ432.3.KJ32.Q32"), "3♦"); // 11-12, a diamond fit
    assert_eq!(choose("1H P 1S P 2D P 2H P", "3.AKJ32.AQ432.32"), "3♥"); // 15-17 invites
    assert_eq!(choose("1H P 1S P 2D P 2H P", "3.KQJ32.Q8432.K2"), "P"); // minimum
}

/// Over the fourth suit, 2NT is a semi-balanced minimum without support
#[test]
fn over_the_fourth_suit_two_notrump_is_a_minimum() {
    assert_eq!(choose("1D P 1H P 2C P 2S P", "A2.K3.Q8432.A432"), "2NT");
    assert_eq!(choose("1D P 1H P 2C P 2S P", "2.32.AQJ32.KJ432"), "3♦"); // a singleton: the minor
}

#[test]
fn book_three_notrumps_are_marked() {
    use bridge_bidding::blocks::constructive::major_games::RELAY_THREE_NT;
    use bridge_bidding::blocks::constructive::strong_two_clubs::OPENER_OTHER;
    use bridge_bidding::blocks::games::NOTRUMP_GAME;
    let mut book: Vec<&str> = MINE.nodes.iter().filter(|node| node.is_book_game()).map(|node| node.name.as_str()).collect();
    book.sort_unstable();
    let mut expected = [RELAY_THREE_NT, OPENER_OTHER];
    expected.sort_unstable();
    assert_eq!(book, expected);
    assert!(!book.contains(&NOTRUMP_GAME));
}

/// Game forced with no fit, the shared development (agreed 2026-12-18): a
/// fit, a six-card major, then 3NT with the suspect major stopped, or 3 of
/// the minor (opener's, or mine when opener opened a major) without
#[test]
fn game_forced_without_a_fit_shows_stoppers() {
    // 1♥-2♣-2NT: 3♣ without a spade stopper, 3NT with one, 3♥ with a fit.
    assert_eq!(choose("1H P 2C P 2NT P", "32.K2.AQ3.KQJ432"), "3♣");
    assert_eq!(choose("1H P 2C P 2NT P", "A2.32.K32.KQJ432"), "3NT");
    assert_eq!(choose("1H P 2C P 2NT P", "32.K32.AQ.KQJ432"), "3♥");
    // Opener over 3♣: 3NT with the stopper, else back to clubs.
    assert_eq!(choose("1H P 2C P 2NT P 3C P", "A32.KQ432.Q32.32"), "3NT");
    assert_eq!(choose("1H P 2C P 2NT P 3C P", "432.AKJ32.Q32.Q2"), "4♣");
    // 1♦-1♥-2NT: six hearts, then opener's minor without a spade stopper.
    assert_eq!(choose("1D P 1H P 2NT P", "32.AKJ432.32.432"), "3♥");
    assert_eq!(choose("1D P 1H P 2NT P", "32.KJ32.Q32.K432"), "3♦");
    assert_eq!(choose("1D P 1H P 2NT P", "A2.KJ32.Q32.5432"), "3NT");
    // After a 2/1, five of a new minor and five of mine: the new minor.
    assert_eq!(choose("1H P 2D P 2NT P", "2.32.AKJ32.KQJ32"), "3♣");
    // After a failed new minor (agreed 2026-12-29): no stopper bids; the
    // game states place it, and a 9-card club fit ranks above an
    // unchecked 3NT.
    assert_eq!(choose("1C P 1H P 1NT P 2D P 2NT P", "2.AKJ32.AQ3.5432"), "5♣"); // singleton spade
}

/// Walsh: after 1♣-1♦ (game values with a major) and opener's 1NT or 2♣,
/// responder's 2M is game forcing; opener shows a fit, the other major, 2NT
/// balanced, four diamonds, or 3♣ without a stopper (agreed 2026-12-18)
#[test]
fn walsh_game_forcing_major() {
    assert_eq!(choose("1C P 1D P 1NT P", "32.AQ32.KQ32.K32"), "2♥");
    assert_eq!(choose("1C P 1D P 1NT P 2H P", "K32.KJ32.Q2.A432"), "3♥"); // four hearts
    assert_eq!(choose("1C P 1D P 1NT P 2H P", "KJ32.K32.Q2.A432"), "2♠"); // four spades
    assert_eq!(choose("1C P 1D P 1NT P 2H P", "K32.K32.Q32.AJ32"), "2NT");
    assert_eq!(choose("1C P 1D P 2C P 2S P", "2.A32.Q2.KQJ5432"), "3NT"); // hearts stopped
    assert_eq!(choose("1C P 1D P 2C P 2S P", "2.432.Q2.AKQJ432"), "3♣"); // no heart stopper
    assert_eq!(choose("1C P 1D P 2C P 2S P", "2.32.KQ32.AQJ432"), "3♦"); // four diamonds
}

/// 1M-1NT at 18+ (agreed 2026-12-29, `notes/3nt.md`): 3NT with the other
/// major stopped, else 2NT; over the relay, 3♦ and 3NT deny the stopper, and
/// responder without it goes to the game states
#[test]
fn after_one_notrump_forcing_the_strong_rebids_check_the_other_major() {
    assert_eq!(choose("1S P 1N P", "AKJ32.KQ2.A32.K2"), "3NT"); // ♥KQx
    assert_eq!(choose("1S P 1N P", "AKJ32.432.AK2.KQ"), "2NT"); // no heart stopper
    assert_eq!(choose("1H P 1N P 2N P 3C P", "432.AKJ32.AKQ2.A"), "3♦");
    // Over 3♦: the 5-2 game ahead of the escape.
    assert_eq!(choose("1H P 1N P 2N P 3C P 3D P", "32.Q2.J432.KJ432"), "4♥");
    // Over the relay 3NT: pass with the stopper, else the 5-2 game.
    assert_eq!(choose("1H P 1N P 2N P 3C P 3N P", "A32.2.J432.QJ432"), "P");
    assert_eq!(choose("1H P 1N P 2N P 3C P 3N P", "432.Q2.J432.KJ32"), "4♥");
    // The minor raise: four diamonds will do.
    assert_eq!(choose("1S P 1N P 2D P", "32.432.KQ32.KJ32"), "3♦");
}
