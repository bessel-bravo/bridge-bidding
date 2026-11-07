//! Assertions about a system, and whether each discriminator is needed.

use bridge_bidding::abstractions::state::Universe;
use bridge_bidding::abstractions::vocabulary::{self, at_least, hcp};
use bridge_bidding::check::check;
use bridge_bidding::prove::{Assertion, Outcome, necessity, prove};
use bridge_bidding::system::compile::compile;
use bridge_bidding::system::opening::authored;
use contract_bridge::Suit;

fn outcomes(assertions: &[Assertion]) -> (Universe, Vec<Outcome>) {
    let universe = Universe::new();
    let compiled = compile(&authored(), &universe);
    let analysis = check(&compiled.system, &vocabulary::all(), &universe);
    let outcomes = prove(assertions, &analysis, &universe);
    (universe, outcomes)
}

#[test]
fn pass_proving_eleven_or_fewer_is_disproved_by_exactly_the_four_four_three_two_hands() {
    let (universe, outcomes) = outcomes(&[Assertion::proves("", "P", hcp(..=11))]);
    let Outcome::Disproved(hands) = &outcomes[0] else {
        panic!("expected a disproof, got {:?}", outcomes[0]);
    };

    let expected = universe.set_where(|state| {
        let lengths = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs].map(|suit| state.len(suit));
        lengths == [4, 4, 3, 2] && state.hcp >= 12 && !(15..=17).contains(&state.hcp)
    });
    assert_eq!(*hands, expected);
}

#[test]
fn true_assertions_are_proved() {
    let (_, outcomes) = outcomes(&[
        Assertion::proves("", "1C", at_least(Suit::Clubs, 3)),
        Assertion::proves("", "1D", at_least(Suit::Diamonds, 4)),
        Assertion::proves("", "2H", hcp(6..=11)),
        Assertion::proves("P", "1S", hcp(12..)),
    ]);
    assert_eq!(outcomes, [Outcome::Proved, Outcome::Proved, Outcome::Proved, Outcome::Proved]);
}

#[test]
fn an_assertion_about_a_position_the_system_never_reaches_says_so() {
    let (_, outcomes) = outcomes(&[Assertion::proves("1H P", "1S", hcp(6..))]);
    assert_eq!(outcomes, [Outcome::Unreachable]);
}

#[test]
fn only_the_tie_breakers_are_needed() {
    let universe = Universe::new();
    let found = necessity(&authored(), &universe);
    let named = |name: &str| found.iter().find(|n| n.name == name).unwrap();

    for node in ["major opening", "minor opening", "weak opening"] {
        let longest = named(&format!("{node}: longest suit"));
        assert!(!longest.is_needed() && longest.changes > 0, "{node}");
        assert!(named(&format!("{node}: higher-ranking suit")).is_needed(), "{node}");
    }
    assert!(named("1NT opening > major opening > minor opening").is_needed());
    assert_eq!(found.len(), 7);
}

#[test]
fn ties_already_there_do_not_make_a_discriminator_look_needed() {
    // The whole system still has the two raises tied; "longest suit" must
    // still read as a choice.
    let universe = Universe::new();
    let found = necessity(&bridge_bidding::system::mine::authored(), &universe);
    let longest = found.iter().find(|n| n.name == "major opening: longest suit").unwrap();

    assert!(!longest.is_needed(), "{longest:?}");
}

#[test]
fn counts_are_the_same_in_every_seat() {
    let universe = Universe::new();
    for necessity in necessity(&authored(), &universe) {
        assert_eq!(necessity.positions, 4);
        assert_eq!(necessity.changes % 4, 0, "{}", necessity.name);
        assert_eq!(necessity.ties % 4, 0, "{}", necessity.name);
    }
}
