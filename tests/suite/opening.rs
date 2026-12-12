//! The openings: what each node allows, which discriminators are needed, and
//! what Pass is left proving.

use crate::common::*;
use bridge_bidding::abstractions::private::ShapeClass;
use bridge_bidding::abstractions::state::{HandState, StateSet, Universe};
use bridge_bidding::abstractions::vocabulary::{self, at_least, points};
use bridge_bidding::check::{Finding, check};
use bridge_bidding::prove::{Assertion, assert_proves};
use bridge_bidding::system::author::Authored;
use bridge_bidding::system::compile::{Ambiguity, ambiguity, compile};
use bridge_bidding::system::calls;
use bridge_bidding::blocks::constructive::openings as opening;
use contract_bridge::Suit;
use contract_bridge::auction::Call;
use bridge_bidding::blocks::weak_twos::openings::WEAK_OPENING;

/// Leo's openings, with natural weak twos
fn authored() -> bridge_bidding::system::author::Authored {
    opening::package(&opening::Params::default()).with(bridge_bidding::blocks::weak_twos::openings::natural(&bridge_bidding::blocks::weak_twos::openings::Params::default()))
}


fn report(universe: &Universe) -> Ambiguity {
    ambiguity(&authored().without_discriminators(), &[], universe)
}

fn hands<'a>(report: &'a Ambiguity, call: &str) -> &'a StateSet {
    let call = calls(call)[0];
    &report.offers.iter().find(|offer| offer.call == call).unwrap().hands
}

/// Every finding about the first seat, from compiling and from checking
fn findings(authored: &Authored) -> Vec<Finding> {
    let universe = &*UNIVERSE;
    let compiled = compile(authored, universe);
    let checked = check(&compiled.system, &vocabulary::all(), universe);
    compiled
        .findings
        .into_iter()
        .chain(checked.findings)
        .filter(|finding| !finding.to_string().starts_with('P'))
        .collect()
}

fn needs(found: &[Finding]) -> Vec<(Call, Call)> {
    found
        .iter()
        .filter_map(|finding| match finding {
            Finding::NeedsDiscriminator { first, second, .. } => Some((*first, *second)),
            _ => None,
        })
        .collect()
}

#[test]
fn each_node_allows_exactly_its_definition() {
    let universe = &*UNIVERSE;
    let report = report(universe);
    let length = |suit, length| universe.set_where(move |s| s.points() >= 12 && s.len(suit) >= length);
    let weak = |suit| universe.set_where(move |s| (6..=11).contains(&s.points()) && s.len(suit) >= 6);

    assert_eq!(*hands(&report, "1S"), length(Suit::Spades, 5));
    assert_eq!(*hands(&report, "1H"), length(Suit::Hearts, 5));
    // Every minor of three or more is eligible: the better minor is chosen
    // between them by a suit discriminator.
    assert_eq!(*hands(&report, "1D"), length(Suit::Diamonds, 3));
    assert_eq!(*hands(&report, "1C"), length(Suit::Clubs, 3));
    assert_eq!(
        *hands(&report, "1N"),
        universe.set_where(|s| (15..=17).contains(&s.points()) && s.shape() == ShapeClass::Balanced)
    );
    assert_eq!(
        *hands(&report, "2N"),
        universe.set_where(|s| (20..=21).contains(&s.points()) && s.shape() == ShapeClass::Balanced)
    );
    for (call, suit) in [("2S", Suit::Spades), ("2H", Suit::Hearts), ("2D", Suit::Diamonds)] {
        assert_eq!(*hands(&report, call), weak(suit), "{call}");
    }
}

#[test]
fn without_discriminators_the_compiler_asks_for_exactly_the_expected_ones() {
    let found = findings(&authored().without_discriminators());
    let pair = |a: &str, b: &str| (calls(a)[0], calls(b)[0]);

    let mut asked = needs(&found);
    let mut expected = vec![
        // Within each node: a suit discriminator.
        pair("1S", "1H"),
        pair("1D", "1C"),
        pair("2S", "2H"),
        pair("2S", "2D"),
        pair("2H", "2D"),
        // Between 1NT, 2NT, 2♣, major and minor openings: a discriminator naming both.
        pair("1N", "1S"),
        pair("1N", "1H"),
        pair("1N", "1D"),
        pair("1N", "1C"),
        pair("2N", "1S"),
        pair("2N", "1H"),
        pair("2N", "1D"),
        pair("2N", "1C"),
        pair("2C", "1S"),
        pair("2C", "1H"),
        pair("2C", "1D"),
        pair("2C", "1C"),
        pair("1S", "1D"),
        pair("1S", "1C"),
        pair("1H", "1D"),
        pair("1H", "1C"),
        // A seven-card pre-empt against a weak two: in its suit, or (with
        // seven and six) the other.
        pair("3S", "2S"),
        pair("3S", "2H"),
        pair("3S", "2D"),
        pair("3H", "2S"),
        pair("3H", "2H"),
        pair("3H", "2D"),
        pair("3D", "2S"),
        pair("3D", "2H"),
        pair("3D", "2D"),
        pair("3C", "2S"),
        pair("3C", "2H"),
        pair("3C", "2D"),
    ];
    let key = |(a, b): &(Call, Call)| (a.to_string(), b.to_string());
    asked.sort_by_key(key);
    expected.sort_by_key(key);
    assert_eq!(asked, expected);
}

#[test]
fn weak_openings_never_compete_with_the_others() {
    let universe = &*UNIVERSE;
    let report = report(universe);

    for (a, b, _) in &report.contests {
        let (a, b) = (&report.offers[*a].node, &report.offers[*b].node);
        // Only the three-level pre-empt shares hands with them.
        let preempt = opening::THREE_LEVEL_PREEMPT;
        assert!(
            a == b || (a != WEAK_OPENING && b != WEAK_OPENING) || a == preempt || b == preempt,
            "{a} vs {b}"
        );
    }
}

#[test]
fn with_discriminators_the_opening_is_consistent() {
    assert_eq!(findings(&authored()), []);
}

#[test]
fn one_notrump_proves_at_least_two_spades() {
    assert_proves(&authored(), &Assertion::proves("", "1N", at_least(Suit::Spades, 2)));
}

/// Once false, because 4=4=3=2 hands had no opening; true since 1♣ needs only 2 clubs.
#[test]
fn pass_proves_eleven_or_fewer() {
    assert_proves(&authored(), &Assertion::proves("", "P", points(..=11)));
}

#[test]
fn every_hand_with_opening_strength_opens() {
    // Without a five-card major, a hand has a three-card minor (4=4=3=2 opens
    // 1♦ on three).  Natural weak
    // twos are in diamonds, hearts and spades only; seven clubs pre-empts
    // from 8.
    let universe = &*UNIVERSE;
    let report = report(universe);
    assert_eq!(report.by_count[0], universe.set_where(|state| state.points() < 6 || (6..=11).contains(&state.points()) && [Suit::Spades, Suit::Hearts, Suit::Diamonds].iter().all(|&suit| state.len(suit) < 6) && !(state.points() >= 8 && state.len(Suit::Clubs) >= 7)));
}

#[test]
fn the_tie_breakers_are_needed_for_determinism() {
    for name in [
        "major opening: higher-ranking suit",
        "minor opening: better minor",
        "weak opening: higher-ranking suit",
        "1NT opening > 2NT opening > strong 2♣ > major opening > minor opening",
    ] {
        let found = findings(&authored().without_discriminator(name));
        assert!(!needs(&found).is_empty(), "{name} was not needed");
    }
}

#[test]
fn longest_suit_is_a_choice_not_a_necessity() {
    // Higher-ranking alone already orders every pair of suits, so dropping
    // "longest suit" stays deterministic.  It changes calls instead.
    let without = authored().without_discriminator("major opening: longest suit");
    assert!(needs(&findings(&without)).is_empty());

    let universe = &*UNIVERSE;
    let compiled = compile(&without, universe);
    let six_hearts = HandState::of("AK432.AKQ432.2.2".parse().unwrap()).unwrap();
    assert_eq!(compiled.system.choose(&[], &six_hearts).unwrap().call.to_string(), "1♠");
}

#[test]
fn every_discriminator_name_can_be_dropped() {
    let authored = authored();
    let names = authored.discriminator_names();
    assert_eq!(names.len(), 8);

    for name in &names {
        let without = authored.without_discriminator(name);
        assert_eq!(without.discriminator_names().len(), 7, "{name}");
    }
    assert!(authored.without_discriminators().discriminator_names().is_empty());
}

#[test]
fn the_discriminated_opening_is_deterministic() {
    let found = findings(&authored());
    assert!(!found.iter().any(|f| matches!(f, Finding::Overlap { .. })), "{found:?}");
}

#[test]
fn typical_hands_open_as_expected() {
    let universe = &*UNIVERSE;
    let compiled = compile(&authored(), universe);
    let open = |hand: &str| {
        let state = HandState::of(hand.parse().unwrap()).unwrap();
        compiled.system.choose(&[], &state).unwrap().call.to_string()
    };

    assert_eq!(open("AKQ32.AK432.32.2"), "1♠"); // 5-5 majors: higher-ranking
    assert_eq!(open("AK432.AKQ432.2.2"), "1♥"); // 6 hearts beat 5 spades
    assert_eq!(open("AKQ32.32.K32.K32"), "1NT"); // 1NT beats a 5-card major
    assert_eq!(open("AK32.Q2.Q432.K32"), "1♦"); // 4 diamonds beat 3 clubs
    assert_eq!(open("AK3.Q2.Q432.K432"), "1♦"); // 4-4 minors: higher-ranking
    assert_eq!(open("AK3.Q32.Q2.K5432"), "1♣"); // 5 clubs beat 2 diamonds
    assert_eq!(open("KQJ432.32.32.432"), "2♠");
    assert_eq!(open("KQJ432.2.QJ5432."), "2♠"); // 6-6: higher-ranking
    assert_eq!(open("KQJ5432.K2.32.32"), "3♠"); // 9 and seven: the three level
}

/// A block's numbers are its parameters: a weak notrump opens 1NT with
/// 12-14 instead of a one-level suit
#[test]
fn a_weak_notrump_is_a_parameter() {
    let universe = &*UNIVERSE;
    let weak = opening::Params { one_notrump: bridge_bidding::abstractions::vocabulary::Points::range(12, 14), ..opening::Params::default() };
    let system = compile(&opening::package(&weak), universe).system;
    let state = HandState::of("KQ2.Q32.KJ32.Q32".parse().unwrap()).unwrap(); // 13, balanced
    assert_eq!(system.choose(&[], &state).unwrap().call.to_string(), "1NT");
    let standard = compile(&opening::package(&opening::Params::default()), universe).system;
    assert_eq!(standard.choose(&[], &state).unwrap().call.to_string(), "1♦");
}

/// Where strength alone decides and no bid is affordable, the pass is "too
/// weak": not opening, not responding, not overcalling, not accepting
#[test]
fn too_weak_names_the_strength_passes() {
    use bridge_bidding::blocks::passes::{CANT_COMPETE, TOO_WEAK};
    let origin = |auction: &str| {
        compiled()
            .passes
            .iter()
            .find(|record| record.auction == calls(auction))
            .map(|record| record.origin.clone())
            .unwrap_or_default()
    };
    assert_eq!(origin(""), TOO_WEAK); // can't open
    assert_eq!(origin("1H P"), TOO_WEAK); // can't respond
    assert_eq!(origin("1H"), TOO_WEAK); // can't overcall
    assert_eq!(origin("1C P 1S P 1N P 2N P"), TOO_WEAK); // can't accept the invitation
    assert!(origin("1H 1S P 2S").starts_with(CANT_COMPETE)); // opener over their raise
}
