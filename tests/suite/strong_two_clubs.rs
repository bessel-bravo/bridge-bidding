//! The strong 2♣ opening, uncontested: control responses, opener's rebids,
//! and the generic continuations that take over.

use crate::common::*;
use bridge_bidding::abstractions::state::Layer;
use bridge_bidding::system::calls;
use contract_bridge::auction::Call;

#[test]
fn responder_shows_controls() {
    assert_eq!(choose("2C P", "8765.432.J32.432"), "2♦"); // none
    assert_eq!(choose("2C P", "K8765.432.Q32.32"), "2♦"); // one: a king
    assert_eq!(choose("2C P", "QJ765.QJ2.QJ2.Q2"), "2♦"); // 11 HCP, no controls
    assert_eq!(choose("2C P", "2.A5432.5432.432"), "2♥"); // an ace
    assert_eq!(choose("2C P", "K2.K5432.5432.32"), "2♥"); // two kings
    assert_eq!(choose("2C P", "AK2.Q32.J432.432"), "2♠"); // three, balanced
    assert_eq!(choose("2C P", "AK32.K432.Q432.2"), "2NT"); // four, 4-4-4-1
    assert_eq!(choose("2C P", "A2.A5432.5432.32"), "2NT"); // two aces
    assert_eq!(choose("2C P", "AK2.K32.K432.432"), "3♣"); // five
    assert_eq!(choose("2C P", "AK2.AK2.A432.432"), "3♣"); // eight
}

#[test]
fn only_responders_first_bid_is_in_the_controls_layer() {
    let layer = |auction: &str| compiled().system.positions.iter().find(|p| p.auction == calls(auction)).unwrap().layer;
    assert_eq!(layer("2C P"), Layer::Controls);
    // The responses keep the line there for the opponents' call only:
    // theirs read no controls, so opener rebids in the base.
    assert_eq!(layer("2C P 2H P"), Layer::Base);
    assert_eq!(layer(""), Layer::Base);
    assert_eq!(layer("1C P"), Layer::Base);
    assert_eq!(layer("2C P 2D P 2H P"), Layer::Base);
    // Every position in the layer is responder's first bid or the
    // opponents' call after it, in any seat.
    let long: Vec<String> = compiled()
        .system
        .positions
        .iter()
        .filter(|p| p.layer == Layer::Controls && p.auction.iter().skip_while(|c| **c == Call::Pass).count() > 3)
        .map(|p| format!("{:?}", p.auction))
        .collect();
    assert!(long.is_empty(), "{long:?}");
}

#[test]
fn opener_rebids_over_the_waiting_two_diamonds() {
    let waited = "2C P 2D P";
    assert_eq!(choose(waited, "AKQ2.AK3.AQ2.KJ2"), "2NT"); // 27 balanced
    assert_eq!(choose(waited, "AKQ32.AK3.AQ2.K2"), "2NT"); // balanced, even with five spades
    assert_eq!(choose(waited, "AKQ32.AKJ3.AQ2.2"), "2♠");
    assert_eq!(choose(waited, "A.AKQ32.AKJ3.K32"), "2♥");
    assert_eq!(choose(waited, "A2.AK2.KQ2.AKQ32"), "2NT"); // 5-3-3-2 is balanced
    assert_eq!(choose(waited, "A2.AK.KQ2.AKQ432"), "3♣");
    assert_eq!(choose(waited, "AKQ2.AKJ2.AKJ2.2"), "3NT"); // 4-4-4-1
}

#[test]
fn over_two_notrump_the_notrump_system_is_on() {
    let notrump = "2C P 2D P 2NT P";
    assert_eq!(choose(notrump, "J432.Q432.32.432"), "3♣"); // Stayman
    assert_eq!(choose(notrump, "J5432.432.32.432"), "3♥"); // transfer to spades
    assert_eq!(choose(notrump, "432.432.432.5432"), "3NT"); // nothing: still game
}

#[test]
fn a_major_fit_is_confirmed_then_game() {
    // Three hearts opposite five: confirmed below game.
    assert_eq!(choose("2C P 2D P 2H P", "432.Q32.5432.432"), "3♥");
    // No fit: 3NT.
    assert_eq!(choose("2C P 2D P 2H P", "432.32.Q5432.432"), "3NT");
    // Opener with the fit and nothing extra bids game.
    assert_eq!(choose("2C P 2D P 2H P 3H P", "A2.AKQ32.AKJ3.Q2"), "4♥");
}

#[test]
fn opener_shows_a_suit_over_a_control_response() {
    assert_eq!(choose("2C P 2H P", "AKQ32.2.AKJ3.AK2"), "2♠");
    assert_eq!(choose("2C P 2H P", "AK.2.AKQJ32.AQ32"), "3♦");
    assert_eq!(choose("2C P 2S P", "A2.AKQ32.AKJ3.K2"), "3♥");
    assert_eq!(choose("2C P 2H P", "KQ2.KQ3.AKJ2.AK2"), "2NT"); // nothing to show
    assert_eq!(choose("2C P 2N P", "KQ2.KQ3.AKJ2.AK2"), "3NT");
    // Clubs over 3♣ would pass 3NT: notrump instead.
    assert_eq!(choose("2C P 3C P", "A2.K2.KQ2.AKQJ32"), "3NT");
}
