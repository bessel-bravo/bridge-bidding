//! Jacoby 2NT: opener's rebids (shortness, six cards, 3NT minimum, extras)
//! and responder placing the game; and the generic minor game.

use crate::common::*;
use bridge_bidding::blocks::games::MINOR_GAME;

const JACOBY: &str = "1S P 2N P";

#[test]
fn opener_shows_shortness_first() {
    assert_eq!(choose(JACOBY, "AKJ32.3.Q432.K32"), "3♥"); // singleton heart
    assert_eq!(choose(JACOBY, "AKJ432..Q432.K32"), "3♥"); // void, and six spades: shortness first
    assert_eq!(choose(JACOBY, "AKJ32.3.Q4.KJ432"), "3♥"); // 13: shortness, whatever the strength
    assert_eq!(choose(JACOBY, "AQJ32.K32.Q8432."), "3♣"); // void in clubs, 12
    assert_eq!(choose(JACOBY, "AKJ32.3.KQ5432.2"), "3♣"); // two short suits: the cheapest
    assert_eq!(choose("1H P 2N P", "3.AKJ32.Q432.K32"), "3♠"); // a new suit over hearts: spades too
}

#[test]
fn then_six_cards_then_strength() {
    assert_eq!(choose(JACOBY, "AKJ432.K2.Q32.32"), "3♠"); // six spades
    assert_eq!(choose(JACOBY, "KQJ32.K32.Q32.Q2"), "3NT"); // 13, no shortness, five spades
    // 16 proves 28+ opposite 13+, but opener describes before asking.
    assert_eq!(choose(JACOBY, "AKJ32.K32.A32.32"), "3♠");
}

#[test]
fn responder_places_the_game() {
    assert_eq!(choose("1S P 2N P 3N P", "Q432.A32.KJ32.K2"), "4♠"); // 13 opposite 12-14
    assert_eq!(choose("1S P 2N P 3H P", "Q432.A32.KJ32.K2"), "4♠");
    assert_eq!(choose("1S P 2N P 3S P", "Q432.A32.KJ32.K2"), "4♠");
}

/// The positions offering the minor game
fn minor_game_positions() -> Vec<String> {
    compiled()
        .system
        .positions
        .iter()
        .filter(|position| position.rules.iter().any(|rule| rule.origin.as_deref().is_some_and(|o| o.contains(MINOR_GAME))))
        .map(|position| format!("{:?}", position.auction))
        .collect()
}

#[test]
fn the_minor_game_is_offered_somewhere() {
    let positions = minor_game_positions();
    assert!(!positions.is_empty());
}

#[test]
fn three_notrump_comes_before_a_minor_game() {
    // 1♠-2♣-3♣: a club fit and 30+ proven, but 3NT is still below.
    assert_eq!(choose("1S P 2C P 3C P", "32.A2.AK2.AQJ432"), "3NT");
}

/// Over opener's shortness, responder shows its own, then cue bids, up the
/// line (agreed 2026-12-29)
#[test]
fn shortness_and_cue_bids_for_both() {
    let short = "P 1S P 2N P 3C P";
    assert_eq!(choose(short, "KQ32.2.AK32.Q432"), "3♥"); // a singleton heart first
    assert_eq!(choose(short, "KQ32.K2.AK32.432"), "4♦"); // 15: the cheapest control
    assert_eq!(choose(short, "KQ32.Q32.K432.K2"), "4♠"); // 13: game
    // Opener over responder's shortness: a cue with the values, else game.
    assert_eq!(choose("P 1S P 2N P 3C P 3D P", "AKJ32.K32.Q432.2"), "4♣");
    assert_eq!(choose("P 1S P 2N P 3C P 3D P", "AQ432.K32.Q432.2"), "4♠");
}
