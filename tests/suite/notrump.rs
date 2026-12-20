//! Stayman and transfers after Leo's 1NT and 2NT openings.

use crate::common::*;
use bridge_bidding::abstractions::state::HandState;
use bridge_bidding::blocks::constructive::openings::ONE_NOTRUMP;
use bridge_bidding::system::calls;
use bridge_bidding::system::view::Stage;
use bridge_bidding::systems::leo_standard as mine;
use bridge_bidding::blocks::constructive::major_games::BETTER_MINOR;
use bridge_bidding::blocks::constructive::major_responses::JACOBY;
use bridge_bidding::blocks::constructive::openings::MAJOR_OPENING;
use bridge_bidding::blocks::constructive::openings::MINOR_OPENING;
use bridge_bidding::system::view::MULTI;
use bridge_bidding::blocks::notrump::stayman_transfers::TRANSFER;
use bridge_bidding::blocks::notrump::stayman_transfers::TRANSFER_COMPLETION;
use bridge_bidding::blocks::notrump::continuations::STAYMAN;
use bridge_bidding::blocks::notrump::stayman_transfers::STAYMAN_NO_MAJOR;
use bridge_bidding::blocks::notrump::continuations::TWO_NT_STAYMAN;

fn choose(auction: &str, hand: &str) -> String {
    let system = &compiled().system;
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    system.choose(&calls(auction), &state).unwrap().call.to_string()
}

#[test]
fn two_notrump_opens_twenty_to_twenty_one_balanced() {
    assert_eq!(choose("", "AKQ2.AK2.Q32.Q32"), "2NT"); // 20
}

#[test]
fn stayman_is_the_cheapest_club_with_a_four_card_major() {
    assert_eq!(choose("1N P", "KJ32.Q32.K32.432"), "2♣"); // 9
    assert_eq!(choose("2N P", "KJ32.Q32.432.432"), "3♣"); // 6: 4+ over 2NT
    assert_eq!(choose("1N P", "KJ32.Q32.432.432"), "P"); // 6: under 8 over 1NT
}

/// Every invitation goes through Stayman; 10+ without a major bids 3NT
#[test]
fn over_one_notrump_invitations_go_through_stayman() {
    assert_eq!(choose("1N P", "KJ3.Q32.K432.432"), "2♣"); // 9, no major
    assert_eq!(choose("1N P", "KJ3.Q32.K432.A32"), "3NT"); // 13, no major
}

#[test]
fn opener_answers_stayman_with_hearts_then_spades_then_diamonds() {
    assert_eq!(choose("1N P 2C P", "AK32.KQ32.K2.432"), "2♥"); // 16, both majors
    assert_eq!(choose("1N P 2C P", "AK32.K32.KQ2.432"), "2♠"); // 16, spades only
    assert_eq!(choose("1N P 2C P", "AK3.K32.KQ32.432"), "2♦"); // 16, no major
    assert_eq!(choose("2N P 3C P", "AK32.KQ32.AK2.Q2"), "3♥"); // 21
}

/// Every transfer hand also has a 4-card major: 5+ transfers, and 5-5 shows spades
#[test]
fn a_five_card_major_transfers() {
    assert_eq!(choose("1N P", "KJ432.Q432.32.32"), "2♥");
    assert_eq!(choose("1N P", "KJ432.Q5432.2.32"), "2♥");
    assert_eq!(choose("1N P", "32.KJ432.Q32.432"), "2♦");
}

#[test]
fn after_stayman_hearts_responder_invites_or_bids_game() {
    assert_eq!(choose("1N P 2C P 2H P", "K32.QJ32.K32.432"), "3♥"); // 9, hearts
    assert_eq!(choose("1N P 2C P 2H P", "QJ32.K32.K32.432"), "2NT"); // 9, spades
    assert_eq!(choose("1N P 2C P 2H P", "QJ3.K32.K432.432"), "2♠"); // 9, neither
    assert_eq!(choose("1N P 2C P 2H P", "QJ32.K32.K32.A32"), "3NT"); // 13, spades
    assert_eq!(choose("1N P 2C P 2H P 3N P", "AK32.KQ32.K2.432"), "4♠");
    assert_eq!(choose("1N P 2C P 2H P 2N P", "AK32.KQ32.K2.Q32"), "4♠"); // 17
    assert_eq!(choose("1N P 2C P 2H P 2N P", "AK32.KQ32.32.Q32"), "3♠"); // 15
}

#[test]
fn after_stayman_diamonds_responder_names_the_major_invited_with() {
    assert_eq!(choose("1N P 2C P 2D P", "QJ32.K32.K32.432"), "2♥"); // spades
    assert_eq!(choose("1N P 2C P 2D P", "K32.QJ32.K32.432"), "2♠"); // hearts
    assert_eq!(choose("1N P 2C P 2D P", "QJ3.K32.K432.432"), "2NT"); // neither
}

#[test]
fn after_a_transfer_responder_invites_or_bids_game_by_length() {
    assert_eq!(choose("1N P 2D P 2H P", "32.KJ432.Q32.K32"), "2NT"); // 9, five
    assert_eq!(choose("1N P 2D P 2H P", "2.QJ5432.Q32.K32"), "3♥"); // 8, six
    assert_eq!(choose("1N P 2D P 2H P", "32.KJ432.Q32.AK2"), "3NT"); // 13, five
    assert_eq!(choose("1N P 2D P 2H P", "2.KJ5432.Q32.AK2"), "4♥"); // 13, six
    assert_eq!(choose("1N P 2D P 2H P 3N P", "AK3.K32.KQ32.432"), "4♥");
}

/// 17 with four trumps jumps; responder with 8+ then bids game
#[test]
fn opener_super_accepts_with_seventeen_and_four_trumps() {
    assert_eq!(choose("1N P 2D P", "AK3.KJ32.KQ32.J2"), "3♥"); // 17
    assert_eq!(choose("1N P 2D P", "AK3.KJ32.Q432.32"), "2♥"); // 15
    assert_eq!(choose("1N P 2D P 3H P", "32.Q5432.K32.K32"), "4♥"); // 8
}

#[test]
fn opener_completes_a_transfer() {
    assert_eq!(choose("1N P 2D P", "AK3.K32.KQ32.432"), "2♥");
    assert_eq!(choose("1N P 2H P", "AK3.K32.KQ32.432"), "2♠");
    assert_eq!(choose("2N P 3H P", "AK32.KQ32.AK2.Q2"), "3♠");
}

#[test]
fn stayman_and_transfers_are_forcing_and_answered() {
    for check in check_forcing_in(&CONTEXT) {
        if [STAYMAN, TWO_NT_STAYMAN, TRANSFER].contains(&check.node.as_str()) {
            assert_eq!(check.outcome, Ok(()), "{} after {:?}", check.call, check.auction);
        }
    }
}

/// A node declared artificial is artificial somewhere it's bid.  In some
/// seats the earlier auction can make it natural by accident: new minor
/// forcing over 1♥-1♠-2NT by a passed hand always holds three clubs, since
/// a passed hand with five spades and four of a side suit would have opened
/// a weak 2♠.
#[test]
fn every_bid_declared_artificial_is() {
    let checks = check_artificial_in(&CONTEXT);
    let declared: std::collections::BTreeSet<&str> =
        checks.iter().filter(|check| check.declared).map(|check| check.node.as_str()).collect();
    let wrong: Vec<&str> = declared
        .into_iter()
        .filter(|node| checks.iter().filter(|check| check.node == *node).all(|check| check.is_wrong()))
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    for node in [STAYMAN, TRANSFER, STAYMAN_NO_MAJOR, MULTI, JACOBY] {
        assert!(checks.iter().any(|check| check.node == node && check.declared), "{node}");
    }
}

/// Artificial without saying so: what the check lists for a decision
#[test]
fn the_undeclared_artificial_bids_are_listed() {
    let checks = check_artificial_in(&CONTEXT);
    let undeclared = |node: &str| checks.iter().any(|check| check.node == node && check.is_undeclared());
    assert!(undeclared(TRANSFER_COMPLETION)); // opener may hold 2
    assert!(!undeclared(MINOR_OPENING)); // 3+ since 2026-12-10
    assert!(undeclared(BETTER_MINOR)); // 4=5=2=2 bids 2♣ on two
    assert!(!undeclared(MAJOR_OPENING));
}

fn names(nodes: Vec<bridge_bidding::system::author::GenericNode>) -> Vec<String> {
    nodes.into_iter().map(|node| node.name).collect()
}

/// Opener answers Stayman and completes transfers with every hand: neither
/// leaves anything to the default pass
#[test]
fn opener_always_answers_stayman_and_transfers() {
    use bridge_bidding::prove::falls_back_to_pass;
    use bridge_bidding::blocks::notrump::stayman_transfers as notrump;

    let mut answers = names(notrump::stayman_replies(&[STAYMAN, TWO_NT_STAYMAN]).into_iter().map(Into::into).collect());
    answers.push(TRANSFER_COMPLETION.to_owned());
    let answers: Vec<&str> = answers.iter().map(String::as_str).collect();

    let found = falls_back_to_pass_in(&CONTEXT, &answers);
    assert!(found.is_empty(), "{:?}", found.iter().map(|(auction, hands)| (auction, hands.count())).collect::<Vec<_>>());

    // Without the reply for no major, those hands would pass.  Only the 1NT
    // opening and silent opponents are kept, so this compiles a small tree.
    let mut without = mine::authored();
    // (and without the generic 4m, which a 17 opposite Stayman's 8 would bid)
    without.nodes.retain(|node| {
        let opens = node.declared_stage() == Some(Stage::Opening);
        (!opens || node.name == ONE_NOTRUMP)
            && node.declared_stage() != Some(Stage::Overcalling)
            && node.name != STAYMAN_NO_MAJOR
            && node.name != bridge_bidding::blocks::games::NOTRUMP_NO_STOPPER
    });
    let found = falls_back_to_pass(&without, &UNIVERSE, &answers);
    assert!(found.iter().any(|(auction, _)| *auction == calls("1N P 2C P")));
}
