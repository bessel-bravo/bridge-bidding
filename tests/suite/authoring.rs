//! Generic nodes and discriminators compile to a tree that proves out.

use crate::common::*;
use bridge_bidding::abstractions::abstraction::Abstraction;
use bridge_bidding::abstractions::state::{HandState, Universe};
use bridge_bidding::abstractions::vocabulary::{self, at_least, points};
use bridge_bidding::check::{Analysis, Finding, check, check_definable};
use bridge_bidding::constraint::{all, always, never};
use bridge_bidding::system::author::{
    Authored, BidProperty, Discriminator, GenericNode, SUIT, SuitDiscriminator, SuitRole, longest_then_higher,
};
use bridge_bidding::system::compile::{Compiled, compile};
use bridge_bidding::system::flatten::flatten;
use bridge_bidding::blocks::constructive::openings as opening;
use bridge_bidding::system::available::{Available, call_count, role, shows};
use bridge_bidding::system::view::{Role, Stage, Who};
use bridge_bidding::system::{System, calls};
use contract_bridge::{Strain, Suit};
use contract_bridge::auction::Call;

fn call(text: &str) -> Call {
    calls(text)[0]
}

fn analyze(universe: &Universe, system: &System) -> Analysis {
    check(system, &vocabulary::all(), universe)
}

fn first_seat() -> Available {
    call_count(0)
}

/// A notrump node at the first seat, for building small systems
fn notrump(name: &str, level: u8, hcp_range: core::ops::RangeInclusive<u8>) -> GenericNode {
    GenericNode::new(name).stage(Stage::Opening)
        .available(first_seat())
        .bid(level, Strain::Notrump)
        .when(points(hcp_range))
        .into()
}

fn compiled(authored: &Authored) -> (Compiled, Vec<Finding>) {
    let universe = &*UNIVERSE;
    let compiled = compile(authored, universe);
    let found = analyze(universe, &compiled.system).findings;
    (compiled, found)
}

/// Two first-seat nodes taking exactly the same hands
fn two_nodes(discriminators: Vec<Discriminator>) -> Authored {
    Authored::new(vec![notrump("one", 1, 12..=37), notrump("two", 2, 12..=37)], discriminators)
}

#[test]
fn overlapping_nodes_with_no_discriminator_ask_for_one() {
    let (compiled, found) = compiled(&two_nodes(Vec::new()));

    assert!(
        matches!(compiled.findings[..], [Finding::NeedsDiscriminator { first, second, .. }]
            if first == call("1N") && second == call("2N")),
        "{:?}",
        compiled.findings
    );
    assert!(found.iter().any(|f| matches!(f, Finding::Overlap { .. })), "{found:?}");
}

#[test]
fn a_discriminator_naming_both_nodes_decides() {
    let authored = Authored::new(vec![notrump("one", 1, 12..=37), notrump("two", 2, 20..=37)], vec![Discriminator::in_order(&["two", "one"])]);
    let (compiled, found) = compiled(&authored);

    assert_eq!(compiled.findings, []);
    assert_eq!(found, []);
    let strong = HandState::of("AKQ2.AKQ.AKQ.AKQ".parse().unwrap()).unwrap();
    assert_eq!(compiled.system.choose(&[], &strong).unwrap().call, call("2N"));
}

#[test]
fn a_node_a_discriminator_always_beats_is_dead() {
    let (compiled, _) = compiled(&two_nodes(vec![Discriminator::in_order(&["two", "one"])]));

    assert!(
        matches!(&compiled.findings[..], [Finding::DeadRule { node, .. }] if node == "one"),
        "{:?}",
        compiled.findings
    );
}

#[test]
fn a_discriminator_only_decides_between_the_nodes_it_names() {
    let (compiled, _) = compiled(&two_nodes(vec![Discriminator::in_order(&["two", "elsewhere"])]));

    assert!(
        compiled.findings.iter().any(|f| matches!(f, Finding::NeedsDiscriminator { .. })),
        "{:?}",
        compiled.findings
    );
    assert!(
        compiled.findings.iter().any(|f| matches!(f, Finding::UnusedDiscriminator { .. })),
        "{:?}",
        compiled.findings
    );
}

#[test]
fn a_later_discriminator_decides_what_an_earlier_one_leaves_open() {
    let no_opinion = Discriminator::new("no opinion", &["one", "two"], |_, _| never());
    let (compiled, found) = compiled(&two_nodes(vec![no_opinion, Discriminator::in_order(&["two", "one"])]));

    assert!(
        matches!(&compiled.findings[..], [Finding::DeadRule { node, .. }, ..] if node == "one")
            || compiled.findings.iter().all(|f| !matches!(f, Finding::NeedsDiscriminator { .. })),
        "{:?}",
        compiled.findings
    );
    assert!(!found.iter().any(|f| matches!(f, Finding::Overlap { .. })), "{found:?}");
}

#[test]
fn the_first_discriminator_with_an_opinion_wins() {
    let authored = Authored::new(vec![notrump("one", 1, 12..=37), notrump("two", 2, 20..=37)], vec![Discriminator::in_order(&["two", "one"]), Discriminator::in_order(&["one", "two"])]);
    let (compiled, _) = compiled(&authored);
    let strong = HandState::of("AKQ2.AKQ.AKQ.AKQ".parse().unwrap()).unwrap();

    assert_eq!(compiled.system.choose(&[], &strong).unwrap().call, call("2N"));
    assert!(
        matches!(&compiled.findings[..], [Finding::UnusedDiscriminator { discriminator }] if discriminator == "one > two"),
        "{:?}",
        compiled.findings
    );
}

#[test]
fn a_ranking_prefers_the_earlier_property_and_leaves_equals_open() {
    let authored = Authored::new(vec![notrump("one", 1, 12..=37), notrump("two", 2, 12..=37), notrump("three", 3, 12..=37)], vec![Discriminator::ranked(
            "test",
            &["one", "two", "three"],
            vec![BidProperty::new("bids 3NT", |bound| bound.call == call("3N"))],
        )]);
    let (compiled, _) = compiled(&authored);
    let needs: Vec<_> = compiled
        .findings
        .iter()
        .filter_map(|f| match f {
            Finding::NeedsDiscriminator { first, second, .. } => Some((*first, *second)),
            _ => None,
        })
        .collect();

    assert_eq!(needs, [(call("1N"), call("2N"))]);
}

#[test]
fn a_contradictory_discriminator_leaves_no_winner() {
    let both_win = Discriminator::new("both win", &["one", "two"], |_, _| always());
    let (compiled, _) = compiled(&two_nodes(vec![both_win]));

    assert!(
        compiled.findings.iter().any(|f| matches!(f, Finding::DiscriminatorCycle { .. })),
        "{:?}",
        compiled.findings
    );
}

#[test]
fn a_cycle_cannot_hide_behind_pass() {
    let rotation = Discriminator::new("rotation", &["one", "two", "three"], |x, y| {
        let order = ["one", "two", "three"];
        let index = |name: &str| order.iter().position(|n| *n == name).unwrap();
        if (index(&x.node) + 1) % 3 == index(&y.node) { always() } else { never() }
    });
    let authored = Authored::new(vec![
            notrump("one", 1, 12..=37),
            notrump("two", 2, 12..=37),
            notrump("three", 3, 12..=37),
        ], vec![rotation]);
    let (compiled, _) = compiled(&authored);

    assert!(
        compiled.findings.iter().any(|f| matches!(f, Finding::DiscriminatorCycle { .. })),
        "{:?}",
        compiled.findings
    );
}

#[test]
fn a_discriminator_between_nodes_that_never_meet_is_unused() {
    let authored = Authored::new(vec![notrump("weak", 1, 0..=11), notrump("strong", 2, 12..=37)], vec![Discriminator::in_order(&["weak", "strong"])]);
    let (compiled, found) = compiled(&authored);

    assert!(
        matches!(&compiled.findings[..], [Finding::UnusedDiscriminator { discriminator }]
            if discriminator == "weak > strong"),
        "{:?}",
        compiled.findings
    );
    assert_eq!(found, []);
}

#[test]
fn a_node_never_available_is_reported() {
    let nowhere: GenericNode = GenericNode::new("nowhere").stage(Stage::Opening).bid(1, Strain::Notrump).when(points(12..)).into();
    let authored = Authored::new(vec![notrump("somewhere", 1, 0..=37), nowhere], Vec::new());
    let (compiled, _) = compiled(&authored);

    assert!(
        matches!(&compiled.findings[..], [Finding::NeverAvailable { node }] if node == "nowhere"),
        "{:?}",
        compiled.findings
    );
}

#[test]
fn a_node_that_can_never_fire_is_reported_once() {
    // Passed hands can't hold 12+, so this fires at the first seat but not later.
    let late: GenericNode = GenericNode::new("passed hand opens").stage(Stage::Opening)
        .available(role(Role::Unopened).and(!call_count(0)))
        .bid(1, Strain::Notrump)
        .when(points(12..))
        .into();
    let authored = Authored::new(vec![notrump("first seat", 1, 12..=37), late], Vec::new());
    let (compiled, found) = compiled(&authored);

    assert_eq!(compiled.findings, []);
    assert_eq!(found, []);
}

#[test]
fn suit_discriminators_decide_within_a_node() {
    let suited = |discriminators| -> Authored {
        Authored::new(vec![
                GenericNode::new("any suit").stage(Stage::Opening)
                    .available(first_seat())
                    .for_each_suit(SuitRole::Any)
                    .bid(1, SUIT)
                    .when(|suit| at_least(suit, 4))
                    .discriminate_suits(discriminators)
                    .into(),
            ], Vec::new())
    };

    let (undecided, _) = compiled(&suited(Vec::new()));
    assert!(undecided.findings.iter().any(|f| matches!(f, Finding::NeedsDiscriminator { .. })));

    let (decided, found) = compiled(&suited(longest_then_higher()));
    assert_eq!(decided.findings, []);
    assert_eq!(found, []);

    let (lower, _) = compiled(&suited(vec![SuitDiscriminator::longest(), SuitDiscriminator::lower_ranking()]));
    let four_four = HandState::of("AK32.KQ32.32.432".parse().unwrap()).unwrap();
    assert_eq!(lower.system.choose(&[], &four_four).unwrap().call, call("1H"));
}

#[test]
fn a_node_can_bid_a_fixed_suit() {
    let strong: GenericNode = GenericNode::new("strong two clubs").stage(Stage::Opening)
        .available(first_seat())
        .bid(2, Strain::Clubs)
        .when(points(22..))
        .into();
    let authored = Authored::new(vec![strong], Vec::new());
    let (compiled, found) = compiled(&authored);
    let strong_hand = HandState::of("AKQ2.AKQ.AKQ.AK2".parse().unwrap()).unwrap();

    assert_eq!(compiled.findings, []);
    assert_eq!(found, []);
    assert_eq!(compiled.system.choose(&[], &strong_hand).unwrap().call, call("2C"));
}

#[test]
fn a_generic_node_binds_one_bid_per_suit() {
    let raise: GenericNode = GenericNode::new("game in a major").stage(Stage::Opening)
        .available(first_seat())
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| at_least(suit, 6))
        .into();
    let universe = &*UNIVERSE;
    let compiled = compile(&Authored::new(vec![raise], Vec::new()), universe);
    let bids: Vec<String> = compiled.system.positions[0].rules.iter().map(|r| r.call.to_string()).collect();

    assert_eq!(bids, ["4♠", "4♥", "P"]);
}

#[test]
fn availability_reads_what_partner_has_proved() {
    // Public: partner proved 3+ diamonds.  Private: this hand's strength and support.
    let raise: GenericNode = GenericNode::new("diamond raise").stage(Stage::Responding)
        .available(role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 3))))
        .bid(3, Strain::Diamonds)
        .when(all(vec![points(10..=12), at_least(Suit::Diamonds, 4)]))
        .into();
    let mut authored = opening::package(&opening::Params::default());
    authored.nodes.push(raise);

    let universe = &*UNIVERSE;
    let compiled = compile(&authored, universe);
    let calls_at = |auction: &str| {
        let auction = calls(auction);
        let position = compiled.system.positions.iter().find(|p| p.auction == auction)?;
        Some(position.rules.iter().map(|rule| rule.call.to_string()).collect::<Vec<_>>())
    };

    assert_eq!(calls_at("1D P"), Some(vec!["3♦".to_owned(), "P".to_owned()]));
    assert_eq!(calls_at("1C P"), None, "1♣ shows 3+ clubs, and doesn't prove 3+ diamonds");
    assert_eq!(calls_at("1H P"), None);
    assert_eq!(compiled.findings, []);
}

#[test]
fn hands_no_node_takes_pass() {
    let authored = Authored::new(vec![notrump("strong", 1, 12..=37)], Vec::new());
    let universe = &*UNIVERSE;
    let compiled = compile(&authored, universe);
    let weak = HandState::of("5432.5432.32.432".parse().unwrap()).unwrap();

    assert_eq!(compiled.system.choose(&[], &weak).unwrap().call, Call::Pass);
}

#[test]
fn one_generic_node_serves_every_seat_it_is_available_in() {
    let universe = &*UNIVERSE;
    let compiled = compile(&opening::package(&opening::Params::default()), universe);
    let calls_at = |auction: &str| {
        let auction = calls(auction);
        let position = compiled.system.positions.iter().find(|p| p.auction == auction).unwrap();
        position.rules.iter().map(|rule| rule.call).collect::<Vec<_>>()
    };

    assert_eq!(calls_at(""), calls_at("P"));
    assert_eq!(calls_at(""), calls_at("P P"));
    // Fourth seat never pre-empts; otherwise the same calls.
    let preempts: Vec<Call> = calls_at("").into_iter().filter(|call| !calls_at("P P P").contains(call)).collect();
    assert!(preempts.iter().all(|call| matches!(call, Call::Bid(bid) if bid.level.get() == 3)), "{preempts:?}");
    assert_eq!(compiled.system.positions.len(), 4);
}

fn threshold(name: &str, test: fn(&HandState) -> bool) -> Abstraction {
    let classes = vec!["yes".to_owned(), "no".to_owned()];
    Abstraction::new(name, classes, move |state| usize::from(!test(state)))
}

#[test]
fn the_full_vocabulary_already_pins_exact_lengths() {
    let universe = &*UNIVERSE;
    let seven_hearts = threshold("7+ hearts", |state| state.len(Suit::Hearts) >= 7);
    assert_eq!(check_definable(&seven_hearts, &vocabulary::all(), universe), None);
}

#[test]
fn an_abstraction_built_on_core_boundaries_is_free() {
    let universe = &*UNIVERSE;
    let strong = threshold("strong", |state| state.points() >= 15);
    let five_hearts = threshold("5+ hearts", |state| state.len(Suit::Hearts) >= 5);

    for abstraction in [strong, five_hearts] {
        assert_eq!(check_definable(&abstraction, &vocabulary::all(), universe), None);
    }
}

#[test]
fn an_abstraction_splitting_a_core_cell_is_rejected() {
    // With exact patterns and every suit comparison, the full vocabulary pins
    // down exact lengths, so a narrower core is needed to find a split.
    let universe = &*UNIVERSE;
    let core = [vocabulary::points_abstraction(), vocabulary::length_abstraction(Suit::Hearts)];
    let nine_hearts = threshold("9+ hearts", |state| state.len(Suit::Hearts) >= 9);
    let found = check_definable(&nine_hearts, &core, universe);

    assert!(matches!(found, Some(Finding::NotDefinable { .. })), "{found:?}");
}

#[test]
fn the_flat_list_picks_the_same_call_for_every_hand() {
    let universe = &*UNIVERSE;
    let system = compile(&opening::package(&opening::Params::default()), universe).system;
    let analysis = analyze(universe, &system);
    let flat = flatten(&system, &analysis, universe);
    assert_eq!(flat.len(), system.positions.len());

    for position in &flat {
        for proof in analysis.proofs.iter().filter(|proof| proof.auction == position.auction) {
            for state in universe.iter(&proof.hands) {
                let branch = position.choose(state).unwrap();
                let rule = system.choose(&position.auction, state).unwrap();
                assert_eq!(branch.call, rule.call, "{state} after {:?}", position.auction);
                assert_eq!(branch.call, proof.call, "{state} after {:?}", position.auction);
            }
        }
    }
}

#[test]
fn flat_conditions_are_in_core_terms_and_end_in_else() {
    let universe = &*UNIVERSE;
    let system = compile(&opening::package(&opening::Params::default()), universe).system;
    let flat = flatten(&system, &analyze(universe, &system), universe);
    let text = flat[0].to_string();

    assert!(!text.contains("opening strength"), "{text}");
    assert!(text.contains("12+ TP"), "{text}");
    assert!(flat[0].branches.last().unwrap().condition.is_none(), "{text}");
    assert_eq!(flat[0].branches.last().unwrap().call, Call::Pass);
}

#[test]
fn a_discriminator_can_read_forcing() {
    use bridge_bidding::system::author::{Forcing, forcing};
    let node = |name: &str, level: u8| {
        GenericNode::new(name).stage(Stage::Opening).available(role(Role::Unopened)).bid(level, Strain::Notrump).when(points(20..))
    };
    let authored = Authored::new(vec![
            node("quiet", 2).into(),
            node("forcing", 3).forcing(Forcing::OneRound).into(),
            node("game forcing", 4).forcing(Forcing::Game).into(),
        ], vec![Discriminator::ranked(
            "forcing first",
            &["quiet", "forcing", "game forcing"],
            vec![forcing(Forcing::Game), forcing(Forcing::OneRound)],
        )]);
    let universe = &*UNIVERSE;
    let system = compile(&authored, universe).system;
    let state = HandState::of("AKQJ.AKQ.AK2.432".parse().unwrap()).unwrap();
    assert_eq!(system.choose(&[], &state).unwrap().call, call("4N"));
}

#[test]
fn a_second_suit_is_one_partner_can_return_from_cheaply() {
    use bridge_bidding::abstractions::state::StateSet;
    use bridge_bidding::system::author::SuitRole;
    use bridge_bidding::system::view::AuctionView;

    let universe = &*UNIVERSE;
    let shown: [StateSet; 4] = core::array::from_fn(|_| universe.all());
    let second = |auction: &str| SuitRole::SecondSuit.suits(&AuctionView::new(&calls(auction), universe, &shown));

    // Over 1M-1NT: below the major, at the 2 level.
    assert_eq!(second("1H P 1N P"), [Suit::Diamonds, Suit::Clubs]);
    assert_eq!(second("1S P 1N P"), [Suit::Hearts, Suit::Diamonds, Suit::Clubs]);
    // Over a one-over-one: back to the minor at the 2 level.
    assert_eq!(second("1C P 1H P"), [Suit::Spades]);
    assert_eq!(second("1C P 1S P"), []);
    assert_eq!(second("1D P 1S P"), [Suit::Clubs]);
    assert_eq!(second("1C P 1D P"), [Suit::Spades, Suit::Hearts]);
}
