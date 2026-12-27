//! Cue bids and the key-card ask (1430), in the slam layer.

use crate::common::*;
use bridge_bidding::abstractions::state::Layer;
use bridge_bidding::system::calls;



const JACOBY: &str = "1S P 2N P 3S P"; // opener 15+ or six spades (12+), responder 13+: game forced

#[test]
fn with_28_proven_and_every_suit_controlled_responder_asks() {
    assert_eq!(choose(JACOBY, "KQ32.A32.KQ2.K32"), "4NT"); // 19 opposite 12+, every side suit controlled
    // No club control: a cue bid instead, the cheapest controlled suit.
    assert_eq!(choose(JACOBY, "KQ32.A32.KQ2.Q32"), "4♦");
    // The ask is compiled in the slam layer; the opening isn't.
    let layer = |auction: &str| compiled().system.positions.iter().find(|p| p.auction == calls(auction)).unwrap().layer;
    assert_eq!(layer(JACOBY), Layer::Slam);
    assert_eq!(layer(""), Layer::Base);
}

#[test]
fn the_answers_are_1430() {
    let asked = format!("{JACOBY} 4N P");
    assert_eq!(choose(&asked, "AJ654.KQ.Q54.K32"), "5♣"); // one
    assert_eq!(choose(&asked, "KJ654.AQ.A54.K32"), "5♦"); // three: two aces and the king
    assert_eq!(choose(&asked, "AJ654.KQ.A54.K32"), "5♥"); // two, no queen
    assert_eq!(choose(&asked, "AQ654.KQ.A54.K32"), "5♠"); // two and the queen
}

#[test]
fn the_asker_reads_the_answer_and_decides() {
    let asker = "KQ32.A32.KQ2.Q32"; // two key cards: the ♥A and ♠K
    // 5♣ is one (holding two, partner can't hold four): three between us.
    assert_eq!(choose(&format!("{JACOBY} 4N P 5C P"), asker), "5♠");
    // 5♦ is three (opener's 12+ can hold them): five between us.
    assert_eq!(choose(&format!("{JACOBY} 4N P 5D P"), asker), "6♠");
}

#[test]
fn no_ask_outside_a_game_forcing_auction_or_game() {
    // 1♦-1♥-2♥: hearts agreed, but nothing forces game.
    let has_ask = |auction: &str| {
        compiled().system.positions.iter().find(|p| p.auction == calls(auction)).is_some_and(|p| p.rules.iter().any(|r| r.call.to_string() == "4NT"))
    };
    assert!(!has_ask("1D P 1H P 2H P"));
}

#[test]
fn the_sign_off_passes_an_answer_in_5_of_the_major() {
    // Hearts agreed: 1♥ P 2NT (Jacoby, game forcing) P 3♥ P.
    const HEARTS: &str = "1H P 2N P 3H P";
    let asker = "K32.KQ32.KQ2.Q32"; // one key card, the ♥K
    // 5♥: two without the queen.  Three between us: pass, not 6♥.
    assert_eq!(choose(&format!("{HEARTS} 4N P 5H P"), asker), "P");
    // 5♠ with hearts: two and the queen, three between us: 6♥ is forced.
    assert_eq!(choose(&format!("{HEARTS} 4N P 5S P"), asker), "6♥");
}

// Cue bids (2026-12-13): spades agreed by 1♥ P 1♠ P 2♠ (opener 12-14).
const RAISED: &str = "1H P 1S P 2S P";

#[test]
fn a_cue_bid_is_the_cheapest_controlled_side_suit() {
    assert_eq!(choose(RAISED, "AKJ2.Q32.K32.A32"), "4♣"); // 17 opposite 12-14: the club ace
    assert_eq!(choose(RAISED, "AKJ2.Q32.A32.Q32"), "4♦"); // no club control: skip 4♣
    assert_eq!(choose(RAISED, "AKJ2.Q32.Q32.Q32"), "4♠"); // no side control: game
}

#[test]
fn partner_cues_back_signs_off_or_asks() {
    let cued = format!("{RAISED} 4C P");
    assert_eq!(choose(&cued, "AQT6.QJ943.A85.8"), "4♦"); // the diamond ace, no heart control
    assert_eq!(choose(&cued, "Q976.QJ943.Q8.AK"), "4♠"); // nothing to cue: sign off
    assert_eq!(choose(&cued, "AQ76.KJ943.A8.82"), "4NT"); // clubs shown, diamonds and hearts held: ask
}

#[test]
fn with_hearts_four_spades_is_a_cue_bid() {
    // 1♦ P 1♥ P 2♥: opener 12-14 with four hearts.
    assert_eq!(choose("1D P 1H P 2H P", "A432.KQJ2.QJ2.QJ"), "4♠"); // only spades controlled
    // It's past 4♥ and never passed: back to 5♥, or ask.
    assert_eq!(choose("1D P 1H P 2H P 4S P", "KQ2.A432.KJ432.2"), "4NT");
    assert_eq!(choose("1D P 1H P 2H P 4S P", "KQ2.AQ43.QJ432.2"), "5♥");
    assert_eq!(choose("1D P 1H P 2H P 4S P 5H P", "A432.KQJ2.QJ2.QJ"), "P");
    // After 4♣ and partner's 4♥ sign-off, no more cue bids.
    assert_eq!(choose("1D P 1H P 2H P 4C P 4H P", "A432.KQJ2.QJ2.AJ"), "P");
}

#[test]
fn no_cue_bid_with_a_known_hole() {
    // Hearts agreed; partner's 4♦ skipped 4♣: no club control.  Without it
    // either, the spade ace doesn't cue 4♠: slam is off, sign off in 4♥.
    assert_eq!(choose("1D P 1H P 2H P 4D P", "A432.QJ32.KQJ.32"), "4♥");
    // With the club king too, every side suit is controlled: ask.
    assert_eq!(choose("1D P 1H P 2H P 4D P", "A432.QJ32.KQ2.K2"), "4NT");
}

#[test]
fn a_cue_bid_agrees_partners_narrow_long_suit() {
    // Deal 37 (seed 1): 3♠ (8-11, seven spades) opposite 20.  4♥ agrees
    // spades and shows 28+; the pre-empter sees every control and asks.
    assert_eq!(choose("3S P", "AKJ.AK876.Q8.QJ7"), "4♥");
    assert_eq!(choose("3S P 4H P", "9876532.43.AK6.A"), "4NT");
    // The multi: 2♦ P 2NT P 3♠ (9-11, six spades).
    assert_eq!(choose("2D P 2N P 3S P", "AKJ.AK876.Q8.QJ7"), "4♥");
}
