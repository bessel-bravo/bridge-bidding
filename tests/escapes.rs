//! Escapes from unacceptable part scores, and the check that finds them.

use bridge_bidding::abstractions::fit::is_acceptable;
use bridge_bidding::abstractions::knowledge::acceptable;
use bridge_bidding::abstractions::state::{HandState, Universe};
use bridge_bidding::abstractions::vocabulary::at_least;
use bridge_bidding::prove::fits::{Unacceptable, check_unacceptable};
use bridge_bidding::system::calls;
use bridge_bidding::system::compile::{Compiled, compile};
use bridge_bidding::systems::leo_standard as mine;
use contract_bridge::Suit;
use contract_bridge::auction::Call;
use std::sync::LazyLock;

static UNIVERSE: LazyLock<Universe> = LazyLock::new(Universe::new);
static COMPILED: LazyLock<Compiled> = LazyLock::new(|| compile(&mine::authored(), &UNIVERSE));
static FOUND: LazyLock<Vec<Unacceptable>> = LazyLock::new(|| check_unacceptable(&mine::authored(), &UNIVERSE));

fn choose(auction: &str, hand: &str) -> String {
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    COMPILED.system.choose(&calls(auction), &state).unwrap().call.to_string()
}

#[test]
fn acceptable_is_six_zero_five_two_or_four_four() {
    for (me, partner) in [(6, 0), (5, 2), (4, 4), (2, 5), (0, 7), (5, 3)] {
        assert!(is_acceptable(me, partner), "{me}-{partner}");
    }
    for (me, partner) in [(4, 3), (5, 1), (3, 4), (5, 0), (3, 3)] {
        assert!(!is_acceptable(me, partner), "{me}-{partner}");
    }
}

#[test]
fn acceptable_reads_what_partner_has_shown() {
    let five = UNIVERSE.set_where(|state| state.len(Suit::Hearts) >= 5);
    let four = UNIVERSE.set_where(|state| state.len(Suit::Hearts) >= 4);
    let two = UNIVERSE.set_where(|state| state.len(Suit::Hearts) >= 2);
    let resolve = |partner| acceptable(Suit::Hearts).resolve(partner, &UNIVERSE).set(&UNIVERSE);
    assert_eq!(resolve(&five), at_least(Suit::Hearts, 2).set(&UNIVERSE));
    assert_eq!(resolve(&four), at_least(Suit::Hearts, 4).set(&UNIVERSE));
    assert_eq!(resolve(&two), at_least(Suit::Hearts, 5).set(&UNIVERSE));
}

#[test]
fn weak_responder_returns_to_openers_major_with_two() {
    // 1♥-1NT-2♦ with three diamonds: back to 2♥ (5-2).
    assert_eq!(choose("1H P 1N P 2D P", "Q87.J4.986.KJ652"), "2♥");
}

#[test]
fn weak_responder_passes_an_acceptable_minor() {
    // Five clubs opposite opener's two or more: 5-2.
    assert_eq!(choose("1H P 1N P 2C P", "Q87.4.9862.KJ652"), "P");
}

#[test]
fn weak_responder_rebids_a_six_card_suit() {
    // 1♦-1♥-2♣ with three clubs and one diamond: 2♥ with six of them.
    assert_eq!(choose("1D P 1H P 2C P", "984.KJ9853.4.Q98"), "2♥");
}

#[test]
fn an_invitation_comes_before_an_escape() {
    // 11 HCP, two spades: 2NT invites rather than escaping to 2♠.
    assert_eq!(choose("1S P 1N P 2H P", "K8.Q87.KJ64.Q954"), "2NT");
}

#[test]
fn the_check_skips_openings_passed_out_and_reports_real_misfits() {
    assert!(!FOUND.is_empty(), "some lines (4-4-4-1 hands) have no escape");
    for line in FOUND.iter() {
        let bids = line.auction.iter().filter(|call| matches!(call, Call::Bid(_))).count();
        assert!(bids >= 2, "{line}");
        let suit = line.contract.strain.suit().expect("suit contracts only");
        let (bidder, passer) = &line.example;
        assert!(!is_acceptable(bidder.len(suit), passer.len(suit)), "{line}");
        assert!(line.pairs > 0 && line.pairs <= line.total, "{line}");
    }
}

#[test]
fn escapes_cut_the_misfits_after_one_major_one_notrump() {
    // Before the escapes 1♠-1NT-2♥ could stop in a misfit in 105189 of 226395 pairs.
    let line = FOUND
        .iter()
        .find(|line| line.auction == calls("1S P 1N P 2H P P"))
        .expect("some 4-3 hands remain");
    assert!(line.pairs * 20 < line.total, "{line}");
}
