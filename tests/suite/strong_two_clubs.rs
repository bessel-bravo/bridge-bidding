//! The strong 2♣ opening, uncontested: control responses, opener's rebids,
//! and the generic continuations that take over.

use crate::common::*;
use bridge_bidding::abstractions::state::Layer;
use bridge_bidding::system::calls;

#[test]
fn responder_bids_a_natural_positive_with_an_ace_or_two_kings() {
    // Waiting: no controls, one king, or no long suit.
    assert_eq!(choose("2C P", "8765.432.J32.432"), "2♦"); // nothing
    assert_eq!(choose("2C P", "K8765.432.Q32.32"), "2♦"); // five spades, one king
    assert_eq!(choose("2C P", "AK2.Q32.J432.432"), "2♦"); // three controls, balanced
    assert_eq!(choose("2C P", "AK32.K432.Q432.2"), "2♦"); // four controls, 4-4-4-1
    assert_eq!(choose("2C P", "A2.A5432.K32.432"), "2♥"); // balanced, five hearts: bid them
    // Positives: five of a major, six of a minor, 5-5 minors, with an ace or two kings.
    assert_eq!(choose("2C P", "2.A5432.5432.432"), "2♥"); // an ace
    assert_eq!(choose("2C P", "2.K5432.K432.432"), "2♥"); // two kings
    assert_eq!(choose("2C P", "AQ432.2.5432.432"), "2♠");
    assert_eq!(choose("2C P", "2.32.AQ5432.K432"), "3♦");
    assert_eq!(choose("2C P", "2.32.K432.AQ5432"), "3♣");
    assert_eq!(choose("2C P", "2.2.AQ5432.K5432"), "2NT"); // both minors
    // Between positives: a five-card major first; 5-5 majors the higher.
    assert_eq!(choose("2C P", "A5432.K5432.2.32"), "2♠");
    assert_eq!(choose("2C P", "2.A5432.2.K65432"), "2♥"); // six clubs, five hearts: the major
    assert_eq!(choose("2C P", "2.A5432.32.K5432"), "2♥"); // five-five: the higher
}

#[test]
fn only_responders_first_bid_is_in_the_controls_layer() {
    let layer = |auction: &str| compiled().system.positions.iter().find(|p| p.auction == calls(auction)).unwrap().layer;
    assert_eq!(layer("2C P"), Layer::Slam);
    // The responses keep the line there for the opponents' call only:
    // theirs read no controls, so opener rebids in the base.
    assert_eq!(layer("2C P 2H P"), Layer::Base);
    assert_eq!(layer(""), Layer::Base);
    assert_eq!(layer("1C P"), Layer::Base);
    assert_eq!(layer("2C P 2D P 2H P"), Layer::Base);
    // The slam layer also holds the key-card lines once a major is agreed
    // (2♣ P 2♦ P 2♥ P 3♥ P): opener's rebid after a waiting 2♦ isn't there.
    assert_eq!(layer("2C P 2D P 2S P"), Layer::Base);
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
    // No fit: 3NT, stoppers unproven (2026-12-29: no escape unless a
    // stopper is disproven); with one, 3NT too.
    assert_eq!(choose("2C P 2D P 2H P", "432.32.Q5432.432"), "3NT");
    assert_eq!(choose("2C P 2D P 2H P", "K32.32.Q5432.432"), "3NT");
    // Opener with the fit and nothing extra bids game.
    assert_eq!(choose("2C P 2D P 2H P 3H P", "A2.AKQ32.AKJ3.Q2"), "4♥");
}

#[test]
fn opener_raises_a_positive_major_else_shows_a_suit() {
    assert_eq!(choose("2C P 2H P", "AK2.Q32.AKJ3.AK2"), "3♥"); // three hearts: raise
    assert_eq!(choose("2C P 2H P", "AKQ32.2.AKJ3.AK2"), "2♠");
    assert_eq!(choose("2C P 2H P", "AK.2.AKQJ32.AQ32"), "3♦");
    assert_eq!(choose("2C P 2S P", "A2.AKQ32.AKJ3.K2"), "3♥");
    assert_eq!(choose("2C P 2H P", "KQ2.K3.AKJ2.AK32"), "2NT"); // nothing to show
    assert_eq!(choose("2C P 2N P", "KQ2.KQ3.AKJ2.AK2"), "3NT");
    // Clubs over 3♦ would pass 3NT: notrump instead.
    assert_eq!(choose("2C P 3D P", "A2.K2.KQ2.AKQJ32"), "3NT");
}
