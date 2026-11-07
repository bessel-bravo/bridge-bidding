//! Responses to a major opening: where they apply, and what they prove.

use bridge_bidding::abstractions::fit::THREE_FIVE;
use bridge_bidding::abstractions::knowledge::{PairFact, Status};
use bridge_bidding::abstractions::state::{HandState, Universe};
use bridge_bidding::abstractions::vocabulary::{self, exactly, hcp};
use bridge_bidding::check::check;
use bridge_bidding::constraint::partnership;
use bridge_bidding::prove::{Assertion, assert_proves};
use bridge_bidding::system::compile::compile;
use bridge_bidding::system::{calls, mine};
use contract_bridge::Suit;
use contract_bridge::auction::Call;

fn calls_at(auction: &str) -> Option<Vec<String>> {
    let universe = Universe::new();
    let system = compile(&mine::authored(), &universe).system;
    let auction = calls(auction);
    let position = system.positions.iter().find(|position| position.auction == auction)?;
    Some(position.rules.iter().map(|rule| rule.call.to_string()).collect())
}

#[test]
fn responses_follow_a_major_opening() {
    assert_eq!(calls_at("1H P"), Some(vec!["2♥".into(), "3♥".into(), "1NT".into(), "P".into()]));
    assert_eq!(calls_at("1S P"), Some(vec!["2♠".into(), "3♠".into(), "1NT".into(), "P".into()]));
    assert_eq!(calls_at("P 1S P"), calls_at("1S P"));
}

#[test]
fn responses_need_the_opening_to_be_a_major_opening() {
    // A weak two shows hearts too, but it isn't a major opening.
    assert_eq!(calls_at("2H P"), None);
    assert_eq!(calls_at("1D P"), None);
    assert_eq!(calls_at("1N P"), None);
}

#[test]
fn responder_bids_once() {
    assert_eq!(calls_at("1H P 2H P"), None);
    assert_eq!(calls_at("1H P 2H P P P"), None);
}

#[test]
fn the_responses_never_overlap_so_the_system_is_consistent() {
    let universe = Universe::new();
    let compiled = compile(&mine::authored(), &universe);
    let found = check(&compiled.system, &vocabulary::all(), &universe).findings;

    assert_eq!(compiled.findings, []);
    assert_eq!(found, []);
}

#[test]
fn four_card_support_always_jump_raises() {
    assert_proves(&mine::authored(), &Assertion::proves("1H P", "2H", exactly(Suit::Hearts, 3)));

    let universe = Universe::new();
    let system = compile(&mine::authored(), &universe).system;
    let auction = calls("1H P");
    for state in universe.iter(&universe.all()) {
        if (6..=10).contains(&state.hcp) && state.len(Suit::Hearts) >= 4 {
            assert_eq!(system.choose(&auction, state).unwrap().call, calls("3H")[0], "{state}");
        }
    }
}

#[test]
fn eleven_or_twelve_with_three_or_more_support_bids_notrump() {
    let universe = Universe::new();
    let system = compile(&mine::authored(), &universe).system;
    let auction = calls("1S P");
    for state in universe.iter(&universe.all()) {
        if (11..=12).contains(&state.hcp) && state.len(Suit::Spades) >= 3 {
            assert_eq!(system.choose(&auction, state).unwrap().call, calls("1N")[0], "{state}");
        }
    }
}

#[test]
fn a_single_raise_proves_a_spade_five_three_fit() {
    let fit = partnership(PairFact::Fit(Suit::Spades, THREE_FIVE), Status::Proven);
    assert_proves(&mine::authored(), &Assertion::proves("1S P", "2S", fit));
}

#[test]
fn the_notrump_response_proves_six_to_twelve() {
    assert_proves(&mine::authored(), &Assertion::proves("1H P", "1N", hcp(6..=12)));
}

#[test]
fn every_response_node_carries_notes() {
    for node in bridge_bidding::system::major_responses::nodes() {
        assert!(!node.notes().is_empty(), "{}", node.name);
    }
}

#[test]
fn typical_responses() {
    let universe = Universe::new();
    let system = compile(&mine::authored(), &universe).system;
    let respond = |hand: &str| {
        let state = HandState::of(hand.parse().unwrap()).unwrap();
        system.choose(&calls("1H P"), &state).unwrap().call
    };

    assert_eq!(respond("K32.Q32.J432.432"), calls("2H")[0]); // 6, three hearts
    assert_eq!(respond("K32.AQ3.Q432.432"), calls("1N")[0]); // 11, three hearts
    assert_eq!(respond("K32.AQ32.Q32.432"), calls("1N")[0]); // 11, four hearts
    assert_eq!(respond("K32.Q432.J32.432"), calls("3H")[0]); // 6, four hearts
    assert_eq!(respond("K432.32.QJ32.K32"), calls("1N")[0]); // 9, two hearts
    assert_eq!(respond("5432.32.5432.432"), Call::Pass); // too weak
    assert_eq!(respond("AK32.AK3.KJ32.32"), Call::Pass); // 17: nothing authored yet
}
