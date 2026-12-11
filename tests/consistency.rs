//! The proof model: what calls prove, and that inconsistency can't hide.

use bridge_bidding::abstractions::abstraction::Abstraction;
use bridge_bidding::abstractions::fit::{FIVE_THREE, FOUR_FOUR, SidedFit, sided_status};
use bridge_bidding::abstractions::knowledge::Status;
use bridge_bidding::abstractions::private::ShapeClass;
use bridge_bidding::abstractions::state::{HandState, Universe};
use bridge_bidding::abstractions::vocabulary::{self, at_least, points, shape, wow};
use bridge_bidding::check::{Analysis, Finding, Proof, check};
use bridge_bidding::constraint::{Pred, all, not};
use bridge_bidding::abstractions::vocabulary::{at_least_as_long, longer};
use bridge_bidding::constraint::any;
use bridge_bidding::system::{Claim, Position, Rule, System, When, calls};
use contract_bridge::Suit;
use contract_bridge::deck::full_deal;
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::sync::Arc;

/// A small literal system to check: first-seat openings and one raise
fn system() -> System {
    let call = |text| calls(text)[0];
    let five = |suit| at_least(suit, 5);
    let no_major = || not(any(vec![five(Suit::Spades), five(Suit::Hearts)]));

    System {
        positions: vec![
            Position {
                layer: bridge_bidding::abstractions::state::Layer::Base,
            leads_into: Vec::new(),
                auction: Vec::new(),
                rules: vec![
                    Rule::new(call("1S"), all(vec![points(12..), five(Suit::Spades), at_least_as_long(Suit::Spades, Suit::Hearts)])),
                    Rule::new(call("1H"), all(vec![points(12..), five(Suit::Hearts), longer(Suit::Hearts, Suit::Spades)])),
                    Rule::new(call("1D"), all(vec![points(12..), no_major(), longer(Suit::Diamonds, Suit::Clubs)])),
                    Rule::new(call("1C"), all(vec![points(12..), no_major(), at_least_as_long(Suit::Clubs, Suit::Diamonds)])),
                    Rule::otherwise(call("P")).claims(vec![Claim::Own(points(..=11))]),
                ],
            },
            Position {
                layer: bridge_bidding::abstractions::state::Layer::Base,
            leads_into: Vec::new(),
                auction: calls("1H P"),
                rules: vec![
                    Rule::new(call("4H"), all(vec![points(13..), at_least(Suit::Hearts, 3)]))
                        .claims(vec![Claim::PartnershipPoints(25), Claim::Fit(Suit::Hearts)]),
                    Rule::otherwise(call("P")),
                ],
            },
        ],
    }
}

fn analyze(universe: &Universe, system: &System) -> Analysis {
    check(system, &vocabulary::all(), universe)
}

fn proof(analysis: &Analysis, auction: &str, call: &str) -> Proof {
    let (auction, call) = (calls(auction), calls(call)[0]);
    analysis
        .proofs
        .iter()
        .find(|proof| proof.auction == auction && proof.call == call)
        .unwrap()
        .clone()
}

/// The response position after 1H
fn responses(system: &mut System) -> &mut Position {
    let auction = calls("1H P");
    system.positions.iter_mut().find(|node| node.auction == auction).unwrap()
}

fn findings(system: &System) -> Vec<Finding> {
    analyze(&Universe::new(), system).findings
}

/// The system with one opening rule replaced
fn with_opening(call: &str, rule: Rule) -> System {
    let mut system = system();
    let index = system.positions[0]
        .rules
        .iter()
        .position(|rule| rule.call == calls(call)[0])
        .unwrap();
    system.positions[0].rules[index] = rule;
    system
}

fn without_opening(call: &str) -> System {
    let mut system = system();
    system.positions[0].rules.retain(|rule| rule.call != calls(call)[0]);
    system
}

fn opening_pred(call: &str) -> Pred {
    let rule = system().positions[0]
        .rules
        .iter()
        .find(|rule| rule.call == calls(call)[0])
        .unwrap()
        .clone();
    match rule.when {
        When::Pred(pred) => pred,
        When::Otherwise => panic!("{call} has no predicate"),
    }
}

#[test]
fn the_literal_system_is_consistent() {
    assert_eq!(findings(&system()), []);
}

#[test]
fn pass_proves_what_the_other_calls_took() {
    let universe = Universe::new();
    let pass = proof(&analyze(&universe, &system()), "", "P");
    assert_eq!(universe.summary(&pass.hands).unwrap().points, (0, 11));
}

#[test]
fn one_heart_proves_five_hearts_and_twelve_points() {
    let universe = Universe::new();
    let hearts = proof(&analyze(&universe, &system()), "", "1H");
    let summary = universe.summary(&hearts.hands).unwrap();

    assert_eq!(summary.points.0, 12);
    assert_eq!(summary.length(Suit::Hearts).0, 5);
}

fn opener_status(call: &str, suit: Suit, kind: SidedFit) -> Status {
    let universe = Universe::new();
    let opener = proof(&analyze(&universe, &system()), "", call);
    sided_status(&universe, &opener.hands, &universe.all(), suit, kind)
}

#[test]
fn one_club_rules_out_only_the_sided_five_three_in_hearts() {
    assert_eq!(opener_status("1C", Suit::Hearts, FIVE_THREE), Status::Denied);
    assert_eq!(opener_status("1C", Suit::Hearts, FOUR_FOUR), Status::Open);

    // Opener can still be the short side of a heart 5-3.
    let universe = Universe::new();
    let opener = proof(&analyze(&universe, &system()), "", "1C");
    let status = sided_status(&universe, &universe.all(), &opener.hands, Suit::Hearts, FIVE_THREE);
    assert_eq!(status, Status::Open);
}

#[test]
fn one_heart_leaves_the_spade_five_three_open() {
    assert_eq!(opener_status("1H", Suit::Spades, FIVE_THREE), Status::Open);
}

#[test]
fn exact_counts_derive_from_shape_and_fit_proofs() {
    let universe = Universe::new();
    let hearts = proof(&analyze(&universe, &system()), "", "1H");
    let balanced = hearts.hands.and(&shape(ShapeClass::Balanced).set(&universe));

    assert_eq!(universe.summary(&balanced).unwrap().length(Suit::Hearts), (5, 5));
}

#[test]
fn raise_proves_the_fit_and_the_combined_strength() {
    let universe = Universe::new();
    let raise = proof(&analyze(&universe, &system()), "1H P", "4H");
    let status = sided_status(&universe, &raise.partner, &raise.hands, Suit::Hearts, FIVE_THREE);
    assert_eq!(status, Status::Proven);
}

#[test]
fn detects_overlap() {
    let system = with_opening("1H", Rule::new(calls("1H")[0], points(12..)));
    assert!(findings(&system).iter().any(|f| matches!(f, Finding::Overlap { .. })));
}

#[test]
fn detects_a_hole() {
    let mut system = without_opening("P");
    system.positions[0].rules.retain(|rule| rule.call != calls("1C")[0]);
    assert!(findings(&system).iter().any(|f| matches!(f, Finding::Hole { .. })));
}

#[test]
fn a_forgotten_call_cannot_hide_behind_otherwise() {
    // Without 1C those hands fall to Pass, which breaks its claim of 11 or fewer.
    let found = findings(&without_opening("1C"));
    assert!(
        found.iter().any(|f| matches!(f, Finding::UnsoundClaim { call, .. } if *call == calls("P")[0])),
        "{found:?}"
    );
}

#[test]
fn detects_a_dead_rule_from_contradicting_earlier_proofs() {
    let mut system = system();
    // Opener already proved 12+, so a rebid showing 11 or fewer can't happen.
    system.positions.push(Position {
        layer: bridge_bidding::abstractions::state::Layer::Base,
            leads_into: Vec::new(),
        auction: calls("1H P 2H P"),
        rules: vec![
            Rule::new(calls("3H")[0], points(..=11)),
            Rule::otherwise(calls("P")[0]),
        ],
    });
    responses(&mut system).rules.insert(
        0,
        Rule::new(calls("2H")[0], all(vec![points(6..=9), at_least(Suit::Hearts, 3)])),
    );

    let found = findings(&system);
    assert!(
        found.iter().any(|f| matches!(f, Finding::DeadRule { call, .. } if *call == calls("3H")[0])),
        "{found:?}"
    );
}

#[test]
fn detects_an_unsound_strength_claim() {
    let mut system = system();
    // 11 + opener's 12 is only 23, so 4H can't promise 25.
    responses(&mut system).rules[0] = Rule::new(
        calls("4H")[0],
        all(vec![points(11..), at_least(Suit::Hearts, 3)]),
    )
    .claims(vec![Claim::PartnershipPoints(25)]);

    let found = findings(&system);
    assert!(found.iter().any(|f| matches!(f, Finding::UnsoundClaim { .. })), "{found:?}");
}

#[test]
fn detects_an_unsound_fit_claim() {
    let mut system = system();
    // Two hearts opposite five isn't a listed fit.
    responses(&mut system).rules[0] = Rule::new(calls("4H")[0], points(13..)).claims(vec![Claim::Fit(Suit::Hearts)]);

    let found = findings(&system);
    assert!(found.iter().any(|f| matches!(f, Finding::UnsoundClaim { .. })), "{found:?}");
}

#[test]
fn detects_illegal_calls_and_stray_nodes() {
    let mut system = system();
    // A hand that can exist opposite the opening: the deal bounds responder.
    responses(&mut system).rules.insert(0, Rule::new(calls("1C")[0], points(20..)));
    system.positions.push(Position {
        layer: bridge_bidding::abstractions::state::Layer::Base,
            leads_into: Vec::new(),
        auction: calls("7N"),
        rules: vec![Rule::otherwise(calls("P")[0])],
    });

    let found = findings(&system);
    assert!(found.iter().any(|f| matches!(f, Finding::IllegalCall { .. })), "{found:?}");
    assert!(found.iter().any(|f| matches!(f, Finding::UnreachableNode { .. })), "{found:?}");
}

#[test]
fn detects_a_call_with_two_rules() {
    let mut system = system();
    system.positions[0].rules.push(Rule::new(calls("1H")[0], points(37..)));
    assert!(findings(&system).iter().any(|f| matches!(f, Finding::DuplicateCall { .. })));
}

/// A new state scoped to one class of an existing one
fn long_hearts(leak: bool) -> Arc<Abstraction> {
    Arc::new(Abstraction::scoped(
        "long hearts",
        vec!["yes".to_owned(), "no".to_owned()],
        shape(ShapeClass::Long),
        move |state: &HandState| {
            (leak || state.shape() == ShapeClass::Long)
                .then(|| usize::from(state.len(Suit::Hearts) < 6))
        },
    ))
}

#[test]
fn a_new_scoped_state_keeps_the_system_consistent() {
    let universe = Universe::new();
    let mut abstractions = vocabulary::all();
    abstractions.push(long_hearts(false));
    assert_eq!(check(&system(), &abstractions, &universe).findings, []);
}

#[test]
fn a_new_state_that_leaks_past_its_boundary_is_caught() {
    let universe = Universe::new();
    let found = long_hearts(true).check(&universe);
    assert!(matches!(found[..], [Finding::ScopeLeak { .. }]), "{found:?}");
}

#[test]
fn a_rule_split_on_a_new_state_is_rechecked() {
    // Carving wow hands out of 1H is caught until 1H stops claiming them.
    let wow_hearts = all(vec![opening_pred("1H"), wow()]);
    let mut overlapping = system();
    overlapping.positions[0].rules.push(Rule::new(calls("2H")[0], wow_hearts.clone()));
    let found = findings(&overlapping);
    assert!(found.iter().any(|f| matches!(f, Finding::Overlap { .. })), "{found:?}");

    let narrowed = all(vec![opening_pred("1H"), not(wow())]);
    let mut fixed = with_opening("1H", Rule::new(calls("1H")[0], narrowed));
    fixed.positions[0].rules.push(Rule::new(calls("2H")[0], wow_hearts));
    assert_eq!(findings(&fixed), []);
}

#[test]
fn every_real_hand_is_in_the_universe_and_gets_exactly_one_call() {
    let universe = Universe::new();
    let system = system();
    let analysis = analyze(&universe, &system);
    let mut rng = StdRng::seed_from_u64(1);

    for _ in 0..5_000 {
        let deal = full_deal(&mut rng);

        for hand in deal {
            let state = HandState::of(hand).unwrap();
            let index = universe.index(&state).unwrap();

            let rule = system.choose(&[], &state).unwrap();
            let matching: Vec<_> = analysis
                .proofs
                .iter()
                .filter(|proof| proof.auction.is_empty())
                .filter(|proof| proof.hands.contains(index))
                .collect();
            assert_eq!(matching.len(), 1, "{hand}");
            assert_eq!(matching[0].call, rule.call, "{hand}");
        }
    }
}
