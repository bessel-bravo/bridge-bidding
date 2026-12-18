//! Responses shared by major and minor openings, minor responses, and forcing.

use crate::common::*;
use bridge_bidding::abstractions::fit::FOUR_FOUR;
use bridge_bidding::abstractions::knowledge::{PairFact, Status};
use bridge_bidding::abstractions::state::HandState;
use bridge_bidding::abstractions::vocabulary::{at_least, points};
use bridge_bidding::constraint::partnership;
use bridge_bidding::prove::{Assertion, ForcingCheck, Outcome, check_forcing, prove};
use bridge_bidding::system::author::MAJORS;
use bridge_bidding::system::author::{Authored, Forcing, GenericNode};
use bridge_bidding::system::available::{has_bid, opening_was, role};
use bridge_bidding::blocks::constructive::openings::{self as opening, opening_length};
use bridge_bidding::system::view::{Role, Stage, Who};
use bridge_bidding::system::calls;
use contract_bridge::auction::Call;
use contract_bridge::{Strain, Suit};
use std::collections::BTreeSet;
use bridge_bidding::blocks::weak_twos::responses::{FIVE_FOUR_ASK, WEAK_TWO_PREEMPTIVE_RAISE};
use bridge_bidding::blocks::constructive::minor_responses::INVERTED_MINOR;
use bridge_bidding::blocks::constructive::responses::INVITATIONAL_JUMP;
use bridge_bidding::blocks::constructive::minor_responses::MINOR_JUMP_RAISE;
use bridge_bidding::blocks::constructive::responses::MINOR_ONE_OVER_ONE;
use bridge_bidding::blocks::games::NOTRUMP_GAME;
use bridge_bidding::blocks::constructive::minor_responses::NOTRUMP_OVER_A_MINOR;
use bridge_bidding::system::ORIGIN_SEPARATOR;
use bridge_bidding::blocks::constructive::responses::PREEMPTIVE_MAJOR;
use bridge_bidding::blocks::constructive::major_responses::SPLINTER;
use bridge_bidding::blocks::constructive::responses::TWO_DIAMONDS_OVER_CLUBS;
use bridge_bidding::blocks::constructive::minor_responses::TWO_NT_OVER_A_MINOR;
use bridge_bidding::blocks::constructive::responses::TWO_OVER_ONE_RESPONSE;
use bridge_bidding::blocks::weak_twos::openings::WEAK_OPENING;
use bridge_bidding::blocks::constructive::responses::MAJOR_ONE_OVER_ONE;
use bridge_bidding::blocks::games::NOTRUMP_GRAND_SLAM;
use bridge_bidding::blocks::games::NOTRUMP_SMALL_SLAM;

/// The calls each generic node offers after an auction, in the whole system
fn offered(auction: &str) -> BTreeSet<(String, String)> {
    let system = &compiled().system;
    let auction = calls(auction);
    let Some(position) = system.positions.iter().find(|position| position.auction == auction) else {
        return BTreeSet::new();
    };
    position
        .rules
        .iter()
        .filter_map(|rule| Some((rule.origin.clone()?, rule.call.to_string())))
        // The generic passes (to play, say) aren't responses.
        .filter(|(origin, _)| !origin.split(ORIGIN_SEPARATOR).all(generic_pass))
        .collect()
}

/// A pass every position may have: one of the generic passes, or none named
fn generic_pass(node: &str) -> bool {
    use bridge_bidding::blocks::passes;
    use bridge_bidding::system::compile::{NO_PASS, UNAUTHORED_PASS};
    passes::nodes().iter().any(|pass| pass.name == node) || [NO_PASS, UNAUTHORED_PASS].contains(&node)
}

fn calls_from(auction: &str, node: &str) -> BTreeSet<String> {
    offered(auction)
        .into_iter()
        .filter(|(origin, _)| origin == node)
        .map(|(_, call)| call)
        .collect()
}

fn set(calls: &[&str]) -> BTreeSet<String> {
    calls.iter().map(ToString::to_string).collect()
}

#[test]
fn opening_length_is_five_in_a_major_three_in_a_minor() {
    let lengths = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs].map(opening_length);
    assert_eq!(lengths, [5, 5, 3, 3]);
}

#[test]
fn one_over_one_bids_suits_ranking_above_the_opening() {
    assert_eq!(calls_from("1C P", MAJOR_ONE_OVER_ONE), set(&["1♠", "1♥"]));
    assert_eq!(calls_from("1C P", MINOR_ONE_OVER_ONE), set(&["1♦"]));
    assert_eq!(calls_from("1D P", MAJOR_ONE_OVER_ONE), set(&["1♠", "1♥"]));
    assert!(calls_from("1D P", MINOR_ONE_OVER_ONE).is_empty());
    assert_eq!(calls_from("1H P", MAJOR_ONE_OVER_ONE), set(&["1♠"]));
    assert!(calls_from("1S P", MAJOR_ONE_OVER_ONE).is_empty());
}

#[test]
fn two_over_one_bids_suits_ranking_below_the_opening() {
    assert_eq!(calls_from("1S P", TWO_OVER_ONE_RESPONSE), set(&["2♣", "2♦", "2♥"]));
    assert_eq!(calls_from("1H P", TWO_OVER_ONE_RESPONSE), set(&["2♣", "2♦"]));
    assert_eq!(calls_from("1D P", TWO_OVER_ONE_RESPONSE), set(&["2♣"]));
    assert!(calls_from("1C P", TWO_OVER_ONE_RESPONSE).is_empty());
    assert_eq!(calls_from("1C P", TWO_DIAMONDS_OVER_CLUBS), set(&["2♦"]));
    assert!(calls_from("1D P", TWO_DIAMONDS_OVER_CLUBS).is_empty());
}

#[test]
fn pre_empts_jump_in_a_major_ranking_above_the_opening() {
    assert_eq!(calls_from("1C P", PREEMPTIVE_MAJOR), set(&["2♠", "2♥"]));
    assert_eq!(calls_from("1D P", PREEMPTIVE_MAJOR), set(&["2♠", "2♥"]));
    assert_eq!(calls_from("1H P", PREEMPTIVE_MAJOR), set(&["2♠"]));
    assert!(calls_from("1S P", PREEMPTIVE_MAJOR).is_empty());
}

#[test]
fn minor_responses_follow_only_a_minor_opening() {
    for auction in ["1C P", "1D P"] {
        let nodes: BTreeSet<String> = offered(auction).into_iter().map(|(node, _)| node).collect();
        for node in [INVERTED_MINOR, MINOR_JUMP_RAISE, NOTRUMP_OVER_A_MINOR, TWO_NT_OVER_A_MINOR] {
            assert!(nodes.contains(node), "{auction}: {node}");
        }
    }
    assert!(calls_from("1H P", INVERTED_MINOR).is_empty());
    assert_eq!(calls_from("1D P", INVERTED_MINOR), set(&["2♦"]));
    assert_eq!(calls_from("1C P", MINOR_JUMP_RAISE), set(&["3♣"]));
}

#[test]
fn the_five_four_weak_two_is_asked_with_two_notrump() {
    // The generic games and notrump slams are offered everywhere; the only
    // specific responses are the ask and the pre-emptive raise.
    let nodes: BTreeSet<String> = offered("2H P").into_iter().map(|(node, _)| node).collect();
    assert_eq!(nodes, set(&[FIVE_FOUR_ASK, WEAK_TWO_PREEMPTIVE_RAISE, NOTRUMP_GAME, NOTRUMP_SMALL_SLAM, NOTRUMP_GRAND_SLAM]));
}

fn forcing() -> Vec<ForcingCheck> {
    check_forcing_in(&CONTEXT)
}

/// Whether our side opened: the first bid came from the bidder's side
fn we_opened(auction: &[Call]) -> bool {
    let first = auction.iter().position(|call| matches!(call, Call::Bid(_)));
    first.is_some_and(|index| (auction.len() - index).is_multiple_of(2))
}

/// In uncontested auctions.  In competition the points needn't add up: after
/// 1♥-P-P-1NT (balancing, 12-17) a transfer by the passed advancer is still
/// forcing, though game is out.
#[test]
fn every_forcing_bid_is_borne_out_by_points() {
    for check in forcing().into_iter().filter(|check| we_opened(&check.auction)) {
        assert_eq!(check.points, Ok(()), "{} after {:?}", check.call, check.auction);
    }
}

/// Every node declared forcing is bid somewhere (unless it can never fire),
/// and nothing else is checked as forcing
#[test]
fn the_forcing_bids_are_the_ones_marked() {
    let authored = &*MINE;
    let dead: BTreeSet<String> = compiled()
        .findings
        .clone()
        .into_iter()
        .filter_map(|finding| match finding {
            bridge_bidding::check::Finding::DeadRule { node, .. } => Some(node),
            _ => None,
        })
        .collect();
    let marked: BTreeSet<(String, Forcing)> = forcing().into_iter().map(|check| (check.node, check.forcing)).collect();
    let declared: BTreeSet<(String, Forcing)> = authored
        .nodes
        .iter()
        .filter(|node| !dead.contains(&node.name))
        // A copy in another stage is bid under its menu's name.
        .filter_map(|node| Some((node.menu().to_owned(), node.forcing()?)))
        .collect();
    assert_eq!(marked, declared);
}

#[test]
fn forcing_bids_without_continuations_are_caught_by_outcome() {
    // Every forcing bid is answered.
    let unanswered: BTreeSet<String> = forcing()
        .into_iter()
        .filter(|check| check.auction.first() != Some(&Call::Pass) && check.outcome.is_err())
        .map(|check| check.outcome.unwrap_err())
        // 4m without a stopper for 3NT ends a game force (agreed
        // 2026-12-14: 4m at 25-26 is acceptable).
        .filter(|stop| !stop.starts_with("can stop in 4♣") && !stop.starts_with("can stop in 4♦"))
        .collect();
    // The messy game-forced menu (2026-12-14): partner's forcing pass, then
    // a penalty double of their part score ends the game force; or they bid
    // 3NT themselves (game, so no longer forced) and then 4♦.
    // d* (2026-12-17) moved these: the 1m takeout doubles now need what a
    // 1M one does, so the cue-bidder's 2NT lines reach over 1♣/1♦ too, and
    // four forcing lines in the messy stage are left unanswered (TODO).
    // 2026-12-18 (passes read as shown, 1m doubles 3 cheaper again): the
    // cue-bidder's 2NT over 1♣/1♦ goes, except after 1♣ (1♦); the
    // negative double's 3♥ stops come in.
    let known: BTreeSet<String> = [
        "can stop in 2NT: 1♠ P P X P 2♠ P 2NT P P P",
        "can stop in 2NT: 1♠ X P 2♠ P 2NT P P P",
        "can stop in 2NT: 1♣ 1♦ X P 2♦ P 2NT P P P",
        "can stop in 2NT: 1♥ P P X P 2♥ P 2NT P P P",
        "can stop in 2NT: 1♥ X P 2♥ P 2NT P P P",
        "can stop in 3♠: 1♣ P 2♦ X 3♣ P 3♦ 3♠ P P X P P P",
        "can stop in 3♠: 1♦ P 2♣ X 2♦ P 3♣ 3♠ P P X P P P",
        "can stop in 3♥: 1♠ P 2♣ X 2♠ P 3♣ 3♥ P P X P P P",
        "can stop in 3♥: 1♠ P 2♦ X 2♠ P 3♦ 3♥ P P X P P P",
        "can stop in 3♦: 1♠ 2♣ X P 3♣ P 3♦ P P P",
        // The no-stopper 3m (2026-12-18): their 3♦, a forcing pass, then
        // our penalty double, as in the other forcing-pass lines.
        "can stop in 3♦: 1♣ 1♦ 3♣ 3♦ P P X P P P",
        "can stop in 3♦: 1♥ 1♠ X P 2♠ P 3♦ P P P",
        "can stop in 3♦: 1♥ 2♣ X P 3♣ P 3♦ P P P",
        "nothing is authored for partner after 1♠ P 2♥ X 2♠ P 3♥, so partner passes",
        "nothing is authored for partner after 2♣ P 2♦ P 3♣ P 3♠ X 4♣ P 4♦, so partner passes",
        "nothing is authored for partner after 2♣ P 2♦ P 3♣ P 3♥ X 4♣ P 4♦, so partner passes",
        "nothing is authored for partner after 2♣ P 2♦ P 3♣ X 3♦ P 4♣, so partner passes",
    ]
    .map(str::to_owned)
    .into();
    assert_eq!(unanswered, known);
}

#[test]
fn a_forcing_bid_without_the_points_is_caught() {
    let mut nodes = opening::nodes(&opening::Params::default());
    nodes.extend(bridge_bidding::blocks::weak_twos::openings::natural(&bridge_bidding::blocks::weak_twos::openings::Params::default()).nodes);
    nodes.push(
        GenericNode::new("weak forcing raise").stage(Stage::Responding)
            .available(role(Role::Responder).and(opening_was(WEAK_OPENING)).and(!has_bid(Who::Me)))
            .bid(3, Strain::Notrump)
            .when(points(0..=5))
            .forcing(Forcing::OneRound)
            .into(),
    );
    let authored = Authored::new(nodes, opening::discriminators());

    let checks: Vec<_> = check_forcing(&authored, &UNIVERSE)
        .into_iter()
        .filter(|check| check.node == "weak forcing raise")
        .collect();
    assert!(!checks.is_empty());
    for check in checks {
        let Err(why) = check.points else { panic!("{check:?}") };
        assert!(why.contains("game is ruled out"), "{why}");
    }
}

/// Prove every assertion against the whole system, compiling once
///
/// A call no hand can reach proves anything, so it passes too.
fn all_proved(assertions: &[Assertion]) {
    for (assertion, outcome) in assertions.iter().zip(prove(assertions, &CONTEXT.analysis, &UNIVERSE)) {
        assert!(matches!(outcome, Outcome::Proved | Outcome::Unreachable), "{assertion}: {outcome:?}");
    }
}

fn denies_four_four(suit: Suit) -> bridge_bidding::constraint::Pred {
    partnership(PairFact::Fit(suit, FOUR_FOUR), Status::Denied)
}

#[test]
fn over_a_minor_every_response_but_a_major_denies_a_four_four_major_fit() {
    let mut assertions = Vec::new();
    for auction in ["1C P", "1D P"] {
        let made: BTreeSet<String> = offered(auction).into_iter().map(|(_, call)| call).collect();
        // Walsh: 1♣-1♦ may hold a four-card major (see the Walsh test).
        let walsh = |call: &str| auction == "1C P" && call == "1♦";
        for call in made.iter().filter(|call| !call.contains('♠') && !call.contains('♥') && !walsh(call)) {
            let call = calls(call.replace('♣', "C").replace('♦', "D").as_str())[0].to_string();
            let text = call.replace('♣', "C").replace('♦', "D");
            for suit in MAJORS {
                assertions.push(Assertion::proves(auction, &text, denies_four_four(suit)));
            }
        }
    }
    assert!(assertions.len() >= 14, "{}", assertions.len());
    all_proved(&assertions);
}

#[test]
fn over_one_heart_a_two_over_one_denies_a_spade_fit_and_heart_support() {
    let mut assertions = Vec::new();
    for call in ["2C", "2D"] {
        assertions.push(Assertion::proves("1H P", call, denies_four_four(Suit::Spades)));
        assertions.push(Assertion::proves("1H P", call, denies_four_four(Suit::Hearts)));
    }
    all_proved(&assertions);
}

#[test]
fn jacoby_proves_support_and_game_values() {
    all_proved(&[
        Assertion::proves("1H P", "2N", partnership(PairFact::Fit(Suit::Hearts, FOUR_FOUR), Status::Proven)),
        Assertion::proves("1S P", "2N", partnership(PairFact::CombinedPoints(25), Status::Proven)),
    ]);
}

#[test]
fn confirming_a_fit_beats_proposing_one() {
    let system = &compiled().system;
    let respond = |hand: &str| {
        let state = HandState::of(hand.parse().unwrap()).unwrap();
        system.choose(&calls("1H P"), &state).unwrap().call.to_string()
    };

    assert_eq!(respond("K432.Q32.J32.432"), "2♥"); // 6, three hearts and four spades: raise
    assert_eq!(respond("KJ32.Q432.Q2.432"), "3♥"); // 8, four of each: jump raise
    assert_eq!(respond("KQ32.Q432.A2.432"), "1NT"); // 11, four of each: forcing 1NT with support
    assert_eq!(respond("AQ32.K32.Q32.432"), "1NT"); // 11, three hearts and four spades
    assert_eq!(respond("AK32.KQ32.A2.432"), "2NT"); // 16, four of each: Jacoby
    assert_eq!(respond("KQ32.32.A432.432"), "1♠"); // 9, two hearts: propose spades
}

#[test]
fn a_pre_empt_beats_a_one_over_one() {
    let system = &compiled().system;
    let state = HandState::of("KQ8765.J432.32.2".parse().unwrap()).unwrap();
    assert_eq!(system.choose(&calls("1C P"), &state).unwrap().call.to_string(), "2♠");
}

#[test]
fn a_two_club_response_over_one_heart_proves_four_clubs() {
    all_proved(&[Assertion::proves("1H P", "2C", at_least(Suit::Clubs, 4))]);
}

#[test]
fn a_two_club_response_over_one_spade_proves_three_clubs() {
    all_proved(&[Assertion::proves("1S P", "2C", at_least(Suit::Clubs, 3))]);

    // And no more: 3=4=3=3 has no other 2-over-1.
    let system = &compiled().system;
    let state = HandState::of("AK2.KQ32.Q32.432".parse().unwrap()).unwrap();
    assert_eq!(system.choose(&calls("1S P"), &state).unwrap().call.to_string(), "2♣");
}

fn choose(auction: &str, hand: &str) -> String {
    let system = &compiled().system;
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    system.choose(&calls(auction), &state).unwrap().call.to_string()
}

#[test]
fn splinters_double_jump_in_every_other_suit() {
    // One node, binding the short suit and opener's major.
    assert_eq!(calls_from("1H P", SPLINTER), set(&["3♠", "4♦", "4♣"]));
    assert_eq!(calls_from("1S P", SPLINTER), set(&["4♥", "4♦", "4♣"]));
    assert!(calls_from("1C P", SPLINTER).is_empty());
}

#[test]
fn a_splinter_beats_forcing_notrump_with_support() {
    // 11, four hearts, a singleton spade.
    assert_eq!(choose("1H P", "2.KQ32.KJ32.Q432"), "3♠");
}

#[test]
fn invitational_jumps_are_three_of_a_lower_suit() {
    assert_eq!(calls_from("1H P", INVITATIONAL_JUMP), set(&["3♦", "3♣"]));
    assert_eq!(calls_from("1S P", INVITATIONAL_JUMP), set(&["3♥", "3♦", "3♣"]));
    assert_eq!(calls_from("1D P", INVITATIONAL_JUMP), set(&["3♣"]));
    assert!(calls_from("1C P", INVITATIONAL_JUMP).is_empty());
}

#[test]
fn one_spade_three_hearts_is_invitational() {
    // 12, six hearts, two spades.
    assert_eq!(choose("1S P", "Q2.AQJ432.K32.32"), "3♥");
}

#[test]
fn a_splinter_beats_a_jump_raise() {
    // 10, four hearts, a singleton spade: eligible for 3♥ too.
    assert_eq!(choose("1H P", "2.KQ32.KJ32.J432"), "3♠");
}

#[test]
fn with_two_short_suits_the_cheapest_splinter() {
    // Singletons in spades and clubs over 1♥: 3♠ comes before 4♣.
    assert_eq!(choose("1H P", "2.AQ432.KJ5432.2"), "3♠");
    // Over 1♠ every splinter is at the 4 level, so the lowest: 4♣ before 4♥.
    assert_eq!(choose("1S P", "AQ432.2.KJ5432.2"), "4♣");
}

#[test]
fn an_invitational_jump_beats_one_notrump_forcing() {
    assert_eq!(choose("1H P", "32.2.AQJ432.KJ32"), "3♦");
}

#[test]
fn an_invitational_six_six_bids_the_lower_minor() {
    assert_eq!(choose("1S P", "2..KQJ432.KJ5432"), "3♣");
}

/// Every response to a suit opening is decided
#[test]
fn every_response_to_a_suit_opening_is_decided() {
    let compiled = compiled();
    let found = CONTEXT.analysis.findings.clone();
    let undecided = |finding: &&bridge_bidding::check::Finding| {
        use bridge_bidding::check::Finding::{NeedsDiscriminator, Overlap};
        match finding {
            NeedsDiscriminator { node, .. } | Overlap { node, .. } => !node.contains("NT"),
            _ => false,
        }
    };

    assert_eq!(compiled.findings.iter().filter(undecided).count(), 0, "{:?}", compiled.findings);
    assert_eq!(found.iter().filter(undecided).count(), 0, "{found:?}");
}

#[test]
fn major_one_over_ones_go_longest_then_up_with_four_and_down_with_five() {
    assert_eq!(choose("1C P", "KJ32.Q432.32.432"), "1♥"); // 4-4: hearts
    assert_eq!(choose("1C P", "KJ432.Q5432.2.32"), "1♠"); // 5-5: spades
    assert_eq!(choose("1C P", "KJ32.Q5432.32.32"), "1♥"); // 4-5: the longer
}

#[test]
fn pre_empts_go_longest_then_higher() {
    assert_eq!(choose("1C P", "QJ8765.J87654.2."), "2♠");
}

#[test]
fn leos_minor_order() {
    assert_eq!(choose("1C P", "K32.Q32.AKJ2.432"), "2♦"); // 13, four diamonds: 2♦ over 1♣
    assert_eq!(choose("1C P", "K32.2.QJ32.AJ432"), "2♣"); // 12 TP, both minors: inverted
    assert_eq!(choose("1C P", "32.2.KJ32.Q65432"), "1♦"); // 6, both minors: 1-over-1 before 3♣
    assert_eq!(choose("1D P", "K32.Q32.AKJ2.432"), "2♣"); // 13: 2-over-1 before inverted
}

#[test]
fn every_system_is_named_and_alex_starts_as_leo() {
    use bridge_bidding::systems;
    for name in systems::NAMES {
        assert!(systems::by_name(name).is_some(), "{name}");
    }
    assert!(systems::by_name("nope").is_none());

    let names = |name| -> Vec<String> {
        systems::by_name(name).unwrap().nodes.iter().map(|node| node.name.clone()).collect()
    };
    assert_eq!(names("alex_experimental"), names("leo_standard"));
}

/// "Responder passes only with 5 or fewer", in every seat the opening can come in
fn pass_proves_five_or_fewer(opening: &str) -> Vec<Assertion> {
    ["", "P ", "P P ", "P P P "]
        .map(|seat| Assertion::proves(&format!("{seat}{opening} P"), "P", points(..=5)))
        .to_vec()
}

#[test]
fn responder_always_responds_with_six_or_more_over_one_club_or_a_major() {
    for opening in ["1C", "1H", "1S"] {
        all_proved(&pass_proves_five_or_fewer(opening));
    }
}

#[test]
fn responder_always_responds_with_six_or_more_over_one_diamond() {
    for assertion in pass_proves_five_or_fewer("1D") {
        assert_proves_in(&CONTEXT, &assertion);
    }
}

/// 11-12 with six clubs and four diamonds over 1♦: the invitational jump,
/// not the inverted raise (agreed 2026-11-13)
#[test]
fn six_clubs_and_four_diamonds_jump_over_one_diamond() {
    assert_eq!(choose("1D P", "Q32..K432.KJ5432"), "3♣");
}

#[test]
fn walsh_over_one_club_diamonds_and_a_major_bid_one_diamond() {
    let system = &compiled().system;
    let choose = |auction: &str, hand: &str| {
        let state = HandState::of(hand.parse().unwrap()).unwrap();
        system.choose(&calls(auction), &state).unwrap().call.to_string()
    };
    // Game forcing only (changed 2026-12-18): below that, the major first.
    assert_eq!(choose("1C P", "32.KJ32.Q5432.32"), "1♥"); // 6
    assert_eq!(choose("1C P", "K2.KJ32.Q5432.32"), "1♥"); // 9
    assert_eq!(choose("1C P", "AK2.KJ32.AQ32.32"), "1♦"); // 17: not 2♦
    assert_eq!(choose("1C P", "KJ32.32.Q432.432"), "1♠"); // four spades, weak
    assert_eq!(choose("1C P", "AKJ2.32.AQ32.432"), "1♦"); // four spades, 14
    // Without four diamonds, the major.
    assert_eq!(choose("1C P", "32.KJ32.Q32.5432"), "1♥");
    // Six of a major, weak: still the pre-empt.
    assert_eq!(choose("1C P", "2.KJ5432.Q432.32"), "2♥");
    // Opener shows a four-card major, up the line, but balanced rebids 1NT
    // (changed 2026-12-18).
    assert_eq!(choose("1C P 1D P", "K32.KJ32.Q2.A432"), "1NT"); // 13 balanced
    assert_eq!(choose("1C P 1D P", "KJ32.KJ32.2.A432"), "1♥"); // both: hearts
    assert_eq!(choose("1C P 1D P", "K32.KJ2.Q32.A432"), "1NT"); // no major
    // Responder: pass, or the game-forcing raise; then opener bids game.
    assert_eq!(choose("1C P 1D P 1H P", "32.KJ32.Q5432.32"), "P"); // 6
    assert_eq!(choose("1C P 1D P 1H P", "AK2.KJ32.AQ32.32"), "2♥"); // 17: GF
    assert_eq!(choose("1C P 1D P 1H P 2H P", "K32.Q432.Q2.A432"), "4♥");
}
