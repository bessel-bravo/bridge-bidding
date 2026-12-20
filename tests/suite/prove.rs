//! Assertions about a system, and whether each discriminator is needed.

use crate::common::*;
use bridge_bidding::abstractions::state::Universe;
use bridge_bidding::abstractions::vocabulary::{self, at_least, points};
use bridge_bidding::check::check;
use bridge_bidding::prove::{Assertion, Outcome, necessity, necessity_of, prove};
use bridge_bidding::system::compile::compile;
use bridge_bidding::blocks::constructive::openings as opening;
use contract_bridge::Suit;
use bridge_bidding::blocks::constructive::openings::MAJOR_OPENING;
use bridge_bidding::blocks::constructive::openings::MINOR_OPENING;
use bridge_bidding::blocks::weak_twos::openings::WEAK_OPENING;

/// Leo's openings, with natural weak twos
fn authored() -> bridge_bidding::system::author::Authored {
    opening::package(&opening::Params::default()).with(bridge_bidding::blocks::weak_twos::openings::natural(&bridge_bidding::blocks::weak_twos::openings::Params::default()))
}


fn outcomes(assertions: &[Assertion]) -> (&'static Universe, Vec<Outcome>) {
    let universe = &*UNIVERSE;
    let compiled = compile(&authored(), universe);
    let analysis = check(&compiled.system, &vocabulary::all(), universe);
    let outcomes = prove(assertions, &analysis, universe);
    (universe, outcomes)
}

#[test]
fn a_false_assertion_is_disproved_by_exactly_the_hands_that_break_it() {
    // 4=4=3=2 opens 1♦ on three, so 1♦ doesn't prove 4.
    let (universe, outcomes) = outcomes(&[Assertion::proves("", "1D", at_least(Suit::Diamonds, 4))]);
    let Outcome::Disproved(hands) = &outcomes[0] else {
        panic!("expected a disproof, got {:?}", outcomes[0]);
    };

    assert!(!hands.is_empty());
    assert!(universe.iter(hands).all(|state| state.len(Suit::Diamonds) == 3 && state.len(Suit::Clubs) == 2 && state.len(Suit::Spades) == 4));
}

#[test]
fn true_assertions_are_proved() {
    let (_, outcomes) = outcomes(&[
        Assertion::proves("", "1C", at_least(Suit::Clubs, 3)),
        Assertion::proves("", "1D", at_least(Suit::Diamonds, 3)),
        Assertion::proves("", "2H", points(6..=11)),
        Assertion::proves("P", "1S", points(12..)),
    ]);
    assert_eq!(outcomes, [Outcome::Proved, Outcome::Proved, Outcome::Proved, Outcome::Proved]);
}

#[test]
fn an_assertion_about_a_position_the_system_never_reaches_says_so() {
    let (_, outcomes) = outcomes(&[Assertion::proves("1H P", "1S", points(6..))]);
    assert_eq!(outcomes, [Outcome::Unreachable]);
}

#[test]
fn only_the_tie_breakers_are_needed() {
    let universe = &*UNIVERSE;
    let found = necessity(&authored(), universe);
    let named = |name: &str| found.iter().find(|n| n.name == name).unwrap();

    for node in [MAJOR_OPENING, MINOR_OPENING, WEAK_OPENING] {
        let longest = named(&format!("{node}: longest suit"));
        assert!(!longest.is_needed() && longest.changes > 0, "{node}");
        // The minors' tie-breaker is the better minor.
        let tie = if node == MINOR_OPENING { "better minor" } else { "higher-ranking suit" };
        assert!(named(&format!("{node}: {tie}")).is_needed(), "{node}");
    }
    assert!(named("1NT opening > 2NT opening > strong 2♣ > major opening > minor opening").is_needed());
    // And the weak twos' "seven cards pre-empt at the three level".
    assert_eq!(found.len(), 8);
}

#[test]
#[ignore = "slow: compiles the whole system twice; run with --ignored"]
fn ties_already_there_do_not_make_a_discriminator_look_needed() {
    // Ties elsewhere in the system mustn't make "longest suit" look needed:
    // it decides (takes priority), it isn't redundant.
    let universe = &*UNIVERSE;
    let name = "major opening: longest suit".to_owned();
    let found = necessity_of(&bridge_bidding::systems::leo_standard::authored(), universe, &[name]);
    let longest = found.iter().find(|n| n.name == "major opening: longest suit").unwrap();

    assert!(!longest.is_needed() && !longest.is_redundant(), "{longest:?}");
}

/// Every discriminator applies in all four seats.  Counts may differ by
/// seat: the deal bounds later seats (three passes leave fourth seat 7+).
#[test]
fn every_discriminator_applies_in_every_seat() {
    let universe = &*UNIVERSE;
    for necessity in necessity(&authored(), universe) {
        assert_eq!(necessity.positions, 4, "{}", necessity.name);
    }
}
