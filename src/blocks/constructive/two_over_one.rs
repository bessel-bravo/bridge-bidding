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
//! 5. Balanced, by strength (agreed 2026-12-12): 2NT 12-14, 4NT 18-19
//!    (quantitative).  The agreed 3NT (15-17) has no hands: 15-17 balanced
//!    opens 1NT (the compiler reports a node that can never be made), so a
//!    balanced opener of one of a suit is 12-14 or 18-19 (20-21 opens 2NT).
//! 6. Raise partner's minor with four.
//!
//! Responder then confirms a fit in opener's major at the 3 level (three
//! cards opposite five), leaving room below game; else, after a new suit at
//! the 2 level, 2NT (waiting), so opener can show a sixth card or support;
//! else the generic games.

use crate::system::view::Stage;
use crate::system::available::after;
use crate::abstractions::knowledge::fit;
use crate::abstractions::private::ShapeClass;
use super::strength::Bands;
use crate::abstractions::vocabulary::{at_least, exactly, points, shape, stopper};
use crate::constraint::{Pred, all, any, not};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
};
use crate::system::available::Available;
use crate::system::view::Role;
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::major_responses::JACOBY;
use crate::blocks::constructive::notrump_games::missing_majors;
use crate::system::view::Who;
use crate::blocks::constructive::strong_two_clubs::OPENER_SUIT_REBIDS;
use crate::blocks::constructive::responses::{TWO_DIAMONDS_OVER_CLUBS, TWO_OVER_ONE_RESPONSE};

/// The node '2/1: raise a major'
pub const TWO_ONE_RAISE_A_MAJOR: &str = "2/1: raise a major";
/// The node '2/1: rebid the suit'
pub const TWO_ONE_REBID_THE_SUIT: &str = "2/1: rebid the suit";
/// The node '2/1: raise a minor'
pub const TWO_ONE_RAISE_A_MINOR: &str = "2/1: raise a minor";
/// The node '2/1: five-five'
pub const TWO_ONE_FIVE_FIVE: &str = "2/1: five-five";
/// The node '2/1: second suit'
pub const TWO_ONE_SECOND_SUIT: &str = "2/1: second suit";
/// The node '2/1: 2NT'
pub const TWO_ONE_TWO_NT: &str = "2/1: 2NT";
/// The node '2/1: no stopper', opener's 3 of the opened suit
pub const TWO_ONE_NO_STOPPER: &str = "2/1: no stopper";
/// The node '2/1: one stopper', opener's 3M with one of two missing
pub const TWO_ONE_ONE_STOPPER: &str = "2/1: one stopper";
/// The node '2/1 responder: no stopper', 3 of my minor
pub const TWO_ONE_RESPONDER_NO_STOPPER: &str = "2/1 responder: no stopper";
/// The node '2/1 responder: one stopper', 3M with one of two missing
pub const TWO_ONE_RESPONDER_ONE_STOPPER: &str = "2/1 responder: one stopper";
/// The node '2/1: 4NT'
pub const TWO_ONE_FOUR_NT: &str = "2/1: 4NT";
/// The node '2/1: confirm the fit'
pub const TWO_ONE_CONFIRM_THE_FIT: &str = "2/1: confirm the fit";
/// The node '2/1: waiting 2NT'
pub const TWO_ONE_WAITING_TWO_NT: &str = "2/1: waiting 2NT";
/// The node '2/1 2NT: six cards'
pub const TWO_ONE_TWO_NT_SIX_CARDS: &str = "2/1 2NT: six cards";
/// The node '2/1 2NT: support'
pub const TWO_ONE_TWO_NT_SUPPORT: &str = "2/1 2NT: support";
/// The node 'Jacoby: extras'
pub const JACOBY_EXTRAS: &str = "Jacoby: extras";
/// The node 'Jacoby: shortness'
pub const JACOBY_SHORTNESS: &str = "Jacoby: shortness";
/// The node 'Jacoby: six cards'
pub const JACOBY_SIX_CARDS: &str = "Jacoby: six cards";
/// The node 'Jacoby: minimum'
pub const JACOBY_MINIMUM: &str = "Jacoby: minimum";
/// The node 'Jacoby: responder's shortness', over opener's shortness
pub const JACOBY_RESPONDER_SHORTNESS: &str = "Jacoby: responder's shortness";
/// Jacoby's answers and what follows them, which agree the major: cue bids
/// can follow them (2026-12-29)
pub const JACOBY_DESCRIPTIONS: [&str; 5] =
    [JACOBY_SHORTNESS, JACOBY_SIX_CARDS, JACOBY_MINIMUM, JACOBY_EXTRAS, JACOBY_RESPONDER_SHORTNESS];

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

const TWO_OVER_ONE: [&str; 2] = [TWO_OVER_ONE_RESPONSE, TWO_DIAMONDS_OVER_CLUBS];

fn after_two_over_one() -> Available {
    after(Role::Opener, &TWO_OVER_ONE)
}

/// 3 of partner's major, with a fit
#[must_use]
pub fn raise_major() -> SuitedNode {
    GenericNode::new(TWO_ONE_RAISE_A_MAJOR)
        .stage(Stage::Continuation)
        .notes("A fit in partner's major: raise it.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(fit)
}


/// The opened suit again, cheapest: six or more
#[must_use]
pub fn six_card_rebid() -> SuitedNode {
    GenericNode::new(TWO_ONE_REBID_THE_SUIT)
        .stage(Stage::Continuation)
        .notes("Six or more in the opened suit, at the 2 level. With six in a major and four in the other, the four first.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::Own)
        // At the 2 level: over 1♣-2♦, 3♣ is the stopper bid (2026-12-29).
        .within(SuitRole::CheapestAt(2))
        .bid_cheapest(SUIT)
        .when(|suit| all(vec![at_least(suit, 6), not(major_six_four(suit))]))
}

/// 3 of partner's minor: proves an 8+ fit, from what partner's 2/1 showed
/// (2♣ 3+, 2♦ 4+), so five over 2♣ and four over 2♦
#[must_use]
pub fn raise_minor() -> SuitedNode {
    GenericNode::new(TWO_ONE_RAISE_A_MINOR)
        .stage(Stage::Continuation)
        .notes("Proves an 8+ fit in partner's minor, from what partner has shown (2♣ 3+, 2♦ 4+).")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Minor)
        .bid_cheapest(SUIT)
        .when(fit)
}

/// A jump to 3 in a new suit: 5-5
#[must_use]
pub fn five_five() -> SuitedNode {
    GenericNode::new(TWO_ONE_FIVE_FIVE)
        .stage(Stage::Continuation)
        .notes("Five in a new suit as well as the opened one, as a jump to the 3 level.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::CheapestAt(2))
        .bid_jump(1, SUIT)
        .when(|suit| at_least(suit, 5))
}

/// A new major at the 2 level: four or more, with five in the opened suit
/// (or six in a major and four in the other); agreed 2026-12-29, when the
/// new minors went (the stopper bids say the rest)
#[must_use]
pub fn second_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(TWO_ONE_SECOND_SUIT)
        .stage(Stage::Continuation)
        .notes("Four or more in a new major, at the 2 level: 5-4, and 6-4 in the majors.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .within(SuitRole::CheapestAt(2))
        .with_suit(SuitRole::OpeningSuit)
        .bid_cheapest(SUIT)
        .when(|[suit, mine]| {
            let length = if Some(suit) == other_major(mine) { major_six_four(mine) } else { crate::constraint::never() };
            all(vec![at_least(suit, 4), any(vec![not(at_least(mine, 6)), length])])
        })
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// 2NT: balanced, a minimum
#[must_use]
pub fn notrump(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(TWO_ONE_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP balanced, without a fit or a four-card suit to show.", bands.minimum()))
        .available(after_two_over_one())
        .bid(2, Strain::Notrump)
        .when(all(vec![bands.opener_minimum(), shape(ShapeClass::Balanced)]))
}

/// 4NT: balanced, 18+, quantitative
///
/// Opposite a 2/1 slam is possible: responder bids 6NT with the points for
/// it (the generic notrump slams), and otherwise passes.
#[must_use]
pub fn four_notrump(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(TWO_ONE_FOUR_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP balanced, without a fit or a four-card suit to show: quantitative.", bands.game()))
        .available(after_two_over_one())
        .bid(4, Strain::Notrump)
        .when(all(vec![bands.opener_game(), shape(ShapeClass::Balanced)]))
}

// The stopper bids (agreed 2026-12-29, `notes/3nt.md`): only the majors
// neither of us has bid are checked.  3NT (the generic game) shows them all.

/// Not balanced: a balanced hand bids notrump instead
fn unbalanced() -> Pred {
    not(shape(ShapeClass::Balanced))
}

/// 3 of the opened suit: no stopper in a missing major
#[must_use]
pub fn no_stopper() -> SuitedNode {
    GenericNode::new(TWO_ONE_NO_STOPPER)
        .stage(Stage::Continuation)
        .notes("No stopper in the majors neither of us has bid: 3 of the opened suit. Responder bids 3NT with them, else 4 of our minor.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid(3, SUIT)
        .when_seen(|view, _, _| {
            let missing = missing_majors(view);
            if missing.is_empty() {
                return crate::constraint::never();
            }
            all(missing.into_iter().map(|major| not(stopper(major))).collect())
        })
}

/// 3 of a missing major: a stopper in it and none in the other, when both
/// majors are missing (1♦-2♣ or 1♣-2♦)
#[must_use]
pub fn one_stopper() -> SuitedNode {
    GenericNode::new(TWO_ONE_ONE_STOPPER)
        .stage(Stage::Continuation)
        .notes("Both majors unbid, and a stopper in this one only: 3 of it. Responder bids 3NT with the other, else 4 of our minor.")
        .available(after_two_over_one())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when_seen(|view, suit, _| if missing_majors(view).len() == 2 { one_of_two(suit) } else { crate::constraint::never() })
        .artificial()
}

/// A stopper in this major, none in the other
fn one_of_two(major: Suit) -> Pred {
    let other = other_major(major).expect("a major");
    all(vec![stopper(major), not(stopper(other))])
}

/// Opener's rebids after which responder checks the stoppers
const RESPONDER_CHECKS_AFTER: [&str; 3] = [TWO_ONE_TWO_NT, TWO_ONE_REBID_THE_SUIT, TWO_ONE_SECOND_SUIT];

/// Responder's 3 of my minor: not balanced, no stopper in a missing major
#[must_use]
pub fn responder_no_stopper() -> SuitedNode {
    GenericNode::new(TWO_ONE_RESPONDER_NO_STOPPER)
        .stage(Stage::Continuation)
        .notes("Not balanced, and no stopper in the majors neither of us has bid: 3 of my minor. Opener bids 3NT with them, else 4 of our minor.")
        .available(after(Role::Responder, &RESPONDER_CHECKS_AFTER))
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Minor)
        .bid(3, SUIT)
        .when_seen(|view, suit, _| {
            let missing = missing_majors(view);
            if view.own_suits.first() != Some(&suit) || missing.is_empty() {
                return crate::constraint::never();
            }
            let none: Vec<Pred> = missing
                .into_iter()
                .filter(|major| !view.proves(Who::Partner, &stopper(*major)))
                .map(|major| not(stopper(major)))
                .collect();
            if none.is_empty() { crate::constraint::never() } else { all(vec![unbalanced(), all(none)]) }
        })
}

/// Responder's 3 of a missing major: not balanced, a stopper in it and none
/// in the other, when both majors are missing
#[must_use]
pub fn responder_one_stopper() -> SuitedNode {
    GenericNode::new(TWO_ONE_RESPONDER_ONE_STOPPER)
        .stage(Stage::Continuation)
        .notes("Not balanced, both majors unbid, and a stopper in this one only: 3 of it. Opener bids 3NT with the other, else 4 of our minor.")
        .available(after(Role::Responder, &RESPONDER_CHECKS_AFTER))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when_seen(|view, suit, _| if missing_majors(view).len() == 2 { all(vec![unbalanced(), one_of_two(suit)]) } else { crate::constraint::never() })
        .artificial()
}

// Responder's second bid

/// Opener's rebids that show a long first suit or more shape
const OPENER_REBIDS: [&str; 5] =
    [TWO_ONE_REBID_THE_SUIT, TWO_ONE_FIVE_FIVE, TWO_ONE_SECOND_SUIT, TWO_ONE_TWO_NT, TWO_ONE_RAISE_A_MINOR];

/// Confirm a fit in one of opener's majors at the 3 level: room below game
#[must_use]
pub fn confirm_fit() -> SuitedNode {
    GenericNode::new(TWO_ONE_CONFIRM_THE_FIT)
        .stage(Stage::Continuation)
        .notes("A fit in opener's major (three opposite five): 3 of it, below game.")
        // And after the strong 2♣ opener's suit (agreed 2026-12-11).
        // And after 1m-1y-2NT (2026-12-18: the shared development).
        .available(
            after(Role::Responder, &OPENER_REBIDS)
                .or(after(Role::Responder, &OPENER_SUIT_REBIDS))
                .or(after(Role::Responder, &[crate::blocks::constructive::major_games::ONE_M_ONE_Y_TWO_NT])),
        )
        .for_each_suit(SuitRole::Partner)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(fit)
        .discriminate_suits(vec![SuitDiscriminator::longest()])
}

/// 2NT over opener's new major or six-card rebid: 13-15 balanced, no fit
/// yet (agreed 2026-12-29), leaving opener room to show a sixth card or
/// support
#[must_use]
pub fn waiting() -> FixedNode {
    GenericNode::new(TWO_ONE_WAITING_TWO_NT)
        .stage(Stage::Continuation)
        .notes("13-15 balanced, no major fit yet: leaves opener room to show a sixth card or support.")
        .available(after(Role::Responder, &[TWO_ONE_SECOND_SUIT, TWO_ONE_REBID_THE_SUIT]))
        .bid(2, Strain::Notrump)
        .when(all(vec![points(13..=15), shape(ShapeClass::Balanced)]))
}

// Opener over the waiting 2NT

fn after_waiting() -> Available {
    after(Role::Opener, &[TWO_ONE_WAITING_TWO_NT])
}

/// 3 of the opened major: the sixth card, after showing the other major
#[must_use]
pub fn waiting_six_cards() -> SuitedNode {
    GenericNode::new(TWO_ONE_TWO_NT_SIX_CARDS)
        .stage(Stage::Continuation)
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
    GenericNode::new(TWO_ONE_TWO_NT_SUPPORT)
        .stage(Stage::Continuation)
        .notes("A fit in partner's suit.")
        .available(after_waiting())
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(3, SUIT)
        .when(fit)
}

// ---------------------------------------------------------------------------
// Jacoby 2NT: opener's rebid, the first that applies (agreed 2026-12-11)
//
// 1. A new suit at the 3 level: a singleton or void in it (with two, the
//    cheapest).
// 2. 3M: six or more in the major.
// 3. 3NT: 12-14, no shortness, no sixth card.
// 4. 3M: 15+ (no shortness, no sixth card): extras, as before.
//
// Responder then places the contract through the generic major game and the
// key-card ask, or shows shortness of its own and cue bids (2026-12-29).

fn after_jacoby() -> Available {
    after(Role::Opener, &[JACOBY])
}

/// A new suit at the 3 level: a singleton or void in it
#[must_use]
pub fn jacoby_shortness() -> SuitedNode {
    GenericNode::new(JACOBY_SHORTNESS)
        .stage(Stage::Continuation)
        .notes("A singleton or void in the suit bid, at the 3 level, whatever the strength. With two, the cheapest.")
        .available(after_jacoby())
        .for_each_suit(SuitRole::Unbid)
        .bid(3, SUIT)
        .when(|suit| not(at_least(suit, 2)))
        .artificial()
        .forcing(Forcing::Game)
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// Over opener's shortness, responder's own singleton or void at the 3
/// level (agreed 2026-12-29: shortness and cue bids for both, up the line),
/// with slam possible
#[must_use]
pub fn jacoby_responder_shortness() -> SuitedNode {
    GenericNode::new(JACOBY_RESPONDER_SHORTNESS)
        .stage(Stage::Continuation)
        .notes("Over opener's shortness, a singleton or void of mine at the 3 level, the cheapest: slam is possible. Opener cue bids with the values, else signs off in 4M.")
        .available(after(Role::Responder, &[JACOBY_SHORTNESS]).and(crate::system::available::slam_possible(crate::blocks::slam::SLAM_HCP)))
        .for_each_suit(SuitRole::Unbid)
        .bid(3, SUIT)
        .when(|suit| not(at_least(suit, 2)))
        .artificial()
        .forcing(Forcing::Game)
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// 3 of the major: six or more, no shortness
#[must_use]
pub fn jacoby_six_cards() -> SuitedNode {
    GenericNode::new(JACOBY_SIX_CARDS)
        .stage(Stage::Continuation)
        .notes("Six or more in the major, without a singleton or void to show.")
        .available(after_jacoby())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|suit| at_least(suit, 6))
}

/// 3NT: a minimum, without shortness or a sixth card
#[must_use]
pub fn jacoby_minimum(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(JACOBY_MINIMUM)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP, without shortness or a sixth card.", bands.minimum()))
        .available(after_jacoby())
        .bid(3, Strain::Notrump)
        .when(bands.minimum().hands())
        // Shows a hand, not a wish to play 3NT: responder goes back to the major.
        .artificial()
}

/// 3 of the major: extras, without shortness or a sixth card
#[must_use]
pub fn jacoby_extras(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(JACOBY_EXTRAS)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP, without shortness or a sixth card: slam interest.", bands.extras()))
        .available(after_jacoby())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(move |_| bands.extras().hands())
}

// ---------------------------------------------------------------------------
// 1M-1NT-2NT-3♣ and opener's answer: responder places the game

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    let bands = *bands;
    vec![
        raise_major().into(),
        six_card_rebid().into(),
        confirm_fit().into(),
        raise_minor().into(),
        five_five().into(),
        second_suit().into(),
        notrump(&bands).into(),
        four_notrump(&bands).into(),
        no_stopper().into(),
        one_stopper().into(),
        responder_no_stopper().into(),
        responder_one_stopper().into(),
        waiting().into(),
        waiting_six_cards().into(),
        waiting_support().into(),
        jacoby_shortness().into(),
        jacoby_responder_shortness().into(),
        jacoby_six_cards().into(),
        jacoby_minimum(&bands).into(),
        jacoby_extras(&bands).into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        // Over 1m-2m the fit before six of mine; over 1M-2m six of mine first
        // (agreed 2026-12-18).
        Discriminator::new("2/1: over a minor opening, the minor fit before six", &[TWO_ONE_RAISE_A_MINOR, TWO_ONE_REBID_THE_SUIT], |x, y| {
            let minor = matches!(y.suit(), Some(Suit::Clubs | Suit::Diamonds));
            if x.node == TWO_ONE_RAISE_A_MINOR && y.node == TWO_ONE_REBID_THE_SUIT && minor { crate::constraint::always() } else { crate::constraint::never() }
        }),
        Discriminator::in_order(&[
            TWO_ONE_RAISE_A_MAJOR,
            TWO_ONE_REBID_THE_SUIT,
            TWO_ONE_FIVE_FIVE,
            TWO_ONE_SECOND_SUIT,
            TWO_ONE_TWO_NT,
            TWO_ONE_FOUR_NT,
            TWO_ONE_RAISE_A_MINOR,
            TWO_ONE_NO_STOPPER,
            TWO_ONE_ONE_STOPPER,
        ])
        .named("2/1: a major fit, then shape, then notrump, then the stoppers"),
        Discriminator::in_order(&[
            TWO_ONE_CONFIRM_THE_FIT,
            crate::blocks::constructive::development::DEVELOP_SIX_CARD_MAJOR,
            crate::blocks::constructive::development::DEVELOP_FIVE_FIVE,
            TWO_ONE_WAITING_TWO_NT,
            TWO_ONE_RESPONDER_ONE_STOPPER,
            TWO_ONE_RESPONDER_NO_STOPPER,
        ])
        .named("2/1 responder: a fit, six, five-five, 2NT balanced, then the stoppers"),
        Discriminator::in_order(&[JACOBY_SHORTNESS, JACOBY_SIX_CARDS, JACOBY_MINIMUM, JACOBY_EXTRAS])
            .named("Jacoby: shortness, then six cards, then strength"),
        Discriminator::prefer(
            "Jacoby: opener describes before asking for key cards",
            &[JACOBY_SHORTNESS, JACOBY_SIX_CARDS, JACOBY_MINIMUM, JACOBY_EXTRAS],
            &[crate::blocks::slam::ASK],
        ),
        Discriminator::prefer("2/1 2NT: the sixth card before support", &[TWO_ONE_TWO_NT_SIX_CARDS], &[TWO_ONE_TWO_NT_SUPPORT]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), discriminators())
}
