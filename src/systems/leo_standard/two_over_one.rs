//! After a game force: 2-over-1, Jacoby 2NT, and the 1M-1NT-2NT relay.
//!
//! Game is settled, so every bid looks for the strain, and nobody needs to
//! escape: there's room to show shape exactly.
//!
//! Opener's rebid after a 2-over-1, the first that applies:
//!
//! 1. Raise partner's major with a fit: the fit is found.
//! 2. Rebid the opened suit with six (with 6-4 in the majors, the four-card
//!    major comes first, and the sixth card next turn).
//! 3. Jump in a new suit with 5-5, where the cheapest bid would be at the 2
//!    level (so the jump is to the 3 level).
//! 4. A new four-card suit at the cheapest level: every 5-4.
//! 5. 2NT, balanced.
//! 6. Raise partner's minor.
//!
//! Responder then bids game in a major fit, or 3NT.  After a new suit at the
//! 2 level, responder without a fit bids 2NT (waiting), leaving opener room to
//! show a sixth card in the first major at the 3 level, or support.

use super::major_games::after;
use super::strength::opener_minimum;
use crate::abstractions::knowledge::fit;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, exactly, hcp, shape};
use crate::constraint::{Pred, all, always, any, not};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
    longest_then_higher,
};
use crate::system::available::Available;
use crate::system::goal::Goal;
use crate::system::view::Role;
use contract_bridge::{Strain, Suit};

const MAJOR: Goal = Goal::MajorGame;

/// The other major, or `None` for a minor
const fn other_major(suit: Suit) -> Option<Suit> {
    match suit {
        Suit::Spades => Some(Suit::Hearts),
        Suit::Hearts => Some(Suit::Spades),
        _ => None,
    }
}

/// Six in a major, four in the other: shows the four first
fn major_six_four(mine: Suit) -> Pred {
    match other_major(mine) {
        Some(other) => all(vec![exactly(mine, 6), at_least(other, 4)]),
        None => crate::constraint::never(),
    }
}

const TWO_OVER_ONE: [&str; 2] = ["2-over-1", "2♦ over 1♣"];

fn after_two_over_one() -> Available {
    after(Role::Opener, &TWO_OVER_ONE)
}

/// 3 of partner's major, with a fit
#[must_use]
pub fn raise_major() -> SuitedNode {
    GenericNode::new("2/1: raise a major")
        .notes("A fit in partner's major: raise it.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(fit)
}

/// 3 of partner's minor, with four
///
/// Partner's minor may be four cards, so this doesn't prove a fit.
#[must_use]
pub fn raise_minor() -> SuitedNode {
    GenericNode::new("2/1: raise a minor")
        .notes("Four or more in partner's minor.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Minor)
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 4))
}

/// The opened suit again, cheapest: six or more
#[must_use]
pub fn six_card_rebid() -> SuitedNode {
    GenericNode::new("2/1: six-card rebid")
        .notes("Six or more in the opened suit. With six in a major and four in the other, the four first.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(|suit| all(vec![at_least(suit, 6), not(major_six_four(suit))]))
}

/// A jump to 3 in a new suit: 5-5
#[must_use]
pub fn five_five() -> SuitedNode {
    GenericNode::new("2/1: five-five")
        .notes("Five in a new suit as well as the opened one, as a jump to the 3 level.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::CheapestAt(2))
        .bid_jump(1, SUIT)
        .when(|suit| at_least(suit, 5))
}

/// A new suit at the cheapest level: four or more, with five in the opened suit
/// (or six in a major and four in the other)
#[must_use]
pub fn second_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("2/1: second suit")
        .notes("Four or more in a new suit, at the cheapest level: every 5-4, and 6-4 in the majors.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::Unbid)
        .with_suit(SuitRole::OpeningSuit)
        .bid_cheapest(SUIT)
        .when(|[suit, mine]| {
            let length = if Some(suit) == other_major(mine) { major_six_four(mine) } else { crate::constraint::never() };
            all(vec![at_least(suit, 4), any(vec![not(at_least(mine, 6)), length])])
        })
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// 2NT: balanced
#[must_use]
pub fn notrump() -> FixedNode {
    GenericNode::new("2/1: 2NT")
        .notes("Balanced, without a fit or a four-card suit to show.")
        .available(after_two_over_one())
        .bid(2, Strain::Notrump)
        .when(shape(ShapeClass::Balanced))
}

// Responder's second bid

const OPENER_REBIDS: [&str; 6] = [
    "2/1: raise a major",
    "2/1: raise a minor",
    "2/1: six-card rebid",
    "2/1: five-five",
    "2/1: second suit",
    "2/1: 2NT",
];

const AFTER_WAITING: [&str; 2] = ["2/1 2NT: six cards", "2/1 2NT: support"];

fn responder_next() -> Available {
    after(Role::Responder, &OPENER_REBIDS).or(after(Role::Responder, &AFTER_WAITING))
}

/// Game in a major fit
#[must_use]
pub fn game_in_the_fit() -> SuitedNode {
    GenericNode::new("2/1: game in the fit")
        .notes("A fit in a major, from what opener has shown: game.")
        .available(responder_next())
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        .discriminate_suits(longest_then_higher())
        .to_play(MAJOR)
}

/// 2NT over opener's new suit at the 2 level: no fit yet, waiting
#[must_use]
pub fn waiting() -> FixedNode {
    GenericNode::new("2/1: waiting 2NT")
        .notes("No major fit yet: leaves opener room to show a sixth card or support.")
        .available(after(Role::Responder, &["2/1: second suit"]))
        .bid(2, Strain::Notrump)
        .when(always())
        .artificial()
}

/// 3NT: no major fit
#[must_use]
pub fn notrump_game() -> FixedNode {
    GenericNode::new("2/1: 3NT")
        .notes("No major fit: 3NT.")
        .available(responder_next())
        .bid(3, Strain::Notrump)
        .when(always())
}

// Opener over the waiting 2NT

fn after_waiting() -> Available {
    after(Role::Opener, &["2/1: waiting 2NT"])
}

/// 3 of the opened major: the sixth card, after showing the other major
#[must_use]
pub fn waiting_six_cards() -> SuitedNode {
    GenericNode::new("2/1 2NT: six cards")
        .notes("Six cards in the opened major, after showing four in the other.")
        .available(after_waiting())
        .for_each_suit(SuitRole::OpeningSuit)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| at_least(suit, 6))
}

/// 3 of partner's suit: support
#[must_use]
pub fn waiting_support() -> SuitedNode {
    GenericNode::new("2/1 2NT: support")
        .notes("A fit in partner's suit.")
        .available(after_waiting())
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(3, SUIT)
        .when(fit)
}

/// 3NT: nothing more to show
#[must_use]
pub fn waiting_notrump() -> FixedNode {
    GenericNode::new("2/1 2NT: 3NT")
        .notes("Neither a sixth card nor support.")
        .available(after_waiting())
        .bid(3, Strain::Notrump)
        .when(always())
}

// ---------------------------------------------------------------------------
// Jacoby 2NT: opener's rebid, the simplest standard way

/// 4 of the major: a minimum, no slam interest
#[must_use]
pub fn jacoby_minimum() -> SuitedNode {
    GenericNode::new("Jacoby: minimum")
        .notes("12-14 HCP: game.")
        .available(after(Role::Opener, &["Jacoby 2NT"]))
        .for_each_suit(SuitRole::Own)
        .bid(4, SUIT)
        .when(|_| opener_minimum())
        .to_play(MAJOR)
}

/// 3 of the major: extras, slam interest
#[must_use]
pub fn jacoby_extras() -> SuitedNode {
    GenericNode::new("Jacoby: extras")
        .notes("15+ HCP: slam interest. Slam bidding is to come; responder bids game.")
        .available(after(Role::Opener, &["Jacoby 2NT"]))
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|_| hcp(15..))
        .forcing(Forcing::Game)
}

/// Over 3M: game
#[must_use]
pub fn jacoby_game() -> SuitedNode {
    GenericNode::new("Jacoby: game")
        .notes("Game, until slam bidding comes.")
        .available(after(Role::Responder, &["Jacoby: extras"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when(|_| always())
        .to_play(MAJOR)
}

// ---------------------------------------------------------------------------
// 1M-1NT-2NT-3♣ and opener's answer: responder places the game

const RELAY_ANSWERS: [&str; 2] = ["relay: six-card major", "relay: second suit"];

/// Game in a major fit after the relay answer
#[must_use]
pub fn relay_game() -> SuitedNode {
    GenericNode::new("relay: game in the fit")
        .notes("A fit in one of opener's suits that's a major: game.")
        .available(after(Role::Responder, &RELAY_ANSWERS))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        .discriminate_suits(vec![SuitDiscriminator::longest()])
        .to_play(MAJOR)
}

/// 3NT after the relay answer: no major fit
#[must_use]
pub fn relay_notrump() -> FixedNode {
    GenericNode::new("relay: 3NT")
        .notes("No major fit: 3NT.")
        .available(after(Role::Responder, &RELAY_ANSWERS))
        .bid(3, Strain::Notrump)
        .when(always())
}

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        raise_major().into(),
        raise_minor().into(),
        six_card_rebid().into(),
        five_five().into(),
        second_suit().into(),
        notrump().into(),
        game_in_the_fit().into(),
        waiting().into(),
        notrump_game().into(),
        waiting_six_cards().into(),
        waiting_support().into(),
        waiting_notrump().into(),
        jacoby_minimum().into(),
        jacoby_extras().into(),
        jacoby_game().into(),
        relay_game().into(),
        relay_notrump().into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[
            "2/1: raise a major",
            "2/1: six-card rebid",
            "2/1: five-five",
            "2/1: second suit",
            "2/1: 2NT",
            "2/1: raise a minor",
        ])
        .named("2/1: a major fit, then shape, then notrump"),
        Discriminator::in_order(&["2/1: game in the fit", "2/1: waiting 2NT", "2/1: 3NT"])
            .named("2/1: a fit, then wait, then 3NT"),
        Discriminator::in_order(&["2/1 2NT: six cards", "2/1 2NT: support", "2/1 2NT: 3NT"])
            .named("2/1 2NT: the sixth card, then support"),
        Discriminator::prefer("relay: the fit before 3NT", &["relay: game in the fit"], &["relay: 3NT"]),
    ]
}
