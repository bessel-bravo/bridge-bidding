//! Game forced, no fit yet: the development shared by every such auction
//! (agreed 2026-12-18; see `notes/end-states.md`).
//!
//! The entries:
//! - opener's 2NT after a 2/1 (12-14 balanced);
//! - 1m-1y-2NT (18+);
//! - the semi-balanced 2NT over fourth suit forcing;
//! - the 2NT answering new minor forcing;
//! - opener's new suit at the 2 level after a 2/1;
//! - opener's 2NT over Walsh's game-forcing 2M.
//!
//! Responder then, the first that applies:
//!
//! 1. A fit in opener's major: 3 of it (`2/1: confirm the fit`), or new
//!    minor forcing at the 3 level where it's on.
//! 2. Six of my major: 3 of it. Opener raises with a fit, bids 3NT with the
//!    other suits covered, and otherwise 4 of my major.
//! 3. After a 2/1, five of a new suit and five of my first: the new suit at
//!    the 3 level.
//! 4. A suspect major stopped, with another not: show the stopper (the
//!    generic `notrump game: show a stopper`).
//! 5. No stopper: 3 of opener's minor, or of my minor when opener opened a
//!    major. Opener bids 3NT with a stopper, otherwise 4m (the generic
//!    games).
//! 6. 3NT (the generic notrump game).
//!
//! "Control" in the agreement means a stopper: a singleton or void is bad
//! for 3NT. A suit bid with four or more counts as stopped.

use crate::abstractions::knowledge::game_values;
use crate::abstractions::vocabulary::at_least;
use crate::blocks::constructive::major_games::{MINOR_NOTRUMP_REBID, MINOR_REBID, NEW_MINOR_FORCING, NMF_NO_MAJOR, ONE_M_ONE_Y_TWO_NT};
use crate::blocks::constructive::responses::MINOR_ONE_OVER_ONE;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::shape;
use contract_bridge::Strain;
use crate::blocks::constructive::notrump_games::FSF_NOTRUMP;
use crate::blocks::constructive::two_over_one::{TWO_ONE_CONFIRM_THE_FIT, TWO_ONE_SECOND_SUIT, TWO_ONE_TWO_NT, TWO_ONE_WAITING_TWO_NT};
use crate::blocks::games::notrump_safe;
use crate::abstractions::vocabulary::stopper;
use crate::constraint::{Pred, all, never, not};
use crate::system::author::{Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode};
use crate::system::available::{Available, after, game_forced, last_bid_was, opening_bid};
use crate::system::view::{Role, Stage, Who};
use contract_bridge::Suit;

/// The node 'game forced: six-card major'
pub const DEVELOP_SIX_CARD_MAJOR: &str = "game forced: six-card major";
/// The node 'game forced: no stopper'
pub const DEVELOP_NO_STOPPER: &str = "game forced: no stopper";
/// The node 'no stopper: 4m'
pub const DEVELOP_NO_STOPPER_FOUR_M: &str = "game forced: no stopper either, 4m";
/// The node 'game forced: five-five'
pub const DEVELOP_FIVE_FIVE: &str = "game forced: five-five";
/// The node 'six-card major: no fit, no stopper'
pub const DEVELOP_SIX_NO_FIT: &str = "six-card major: no fit, no stopper";

/// The node 'Walsh: game-forcing major'
pub const WALSH_GAME_FORCE: &str = "Walsh: game-forcing major";
/// The node 'Walsh GF: fit'
pub const WALSH_FIT: &str = "Walsh GF: fit";
/// The node 'Walsh GF: other major'
pub const WALSH_OTHER_MAJOR: &str = "Walsh GF: other major";
/// The node 'Walsh GF: 2NT'
pub const WALSH_NOTRUMP: &str = "Walsh GF: 2NT";
/// The node 'Walsh GF: diamonds'
pub const WALSH_DIAMONDS: &str = "Walsh GF: diamonds";
/// The node 'Walsh GF: no stopper'
pub const WALSH_NO_STOPPER: &str = "Walsh GF: no stopper";

/// Opener's bids that leave responder developing, game forced with no fit
pub const DEVELOPMENT_ENTRIES: [&str; 6] = [TWO_ONE_TWO_NT, FSF_NOTRUMP, ONE_M_ONE_Y_TWO_NT, NMF_NO_MAJOR, TWO_ONE_SECOND_SUIT, WALSH_NOTRUMP];

fn developing() -> Available {
    after(Role::Responder, &DEVELOPMENT_ENTRIES).and(game_forced())
}

/// 3 of my major: six or more
#[must_use]
pub fn six_card_major() -> SuitedNode {
    GenericNode::new(DEVELOP_SIX_CARD_MAJOR)
        .stage(Stage::Continuation)
        .notes("Game forced, no fit yet: six or more of my major, at the 3 level. Opener raises with a fit, bids 3NT with the rest covered, else 4 of it.")
        .available(developing())
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        // My first suit: a later one may be artificial (the fourth suit).
        .when_seen(|view, suit, _| if view.own_suits.first() == Some(&suit) { at_least(suit, 6) } else { never() })
        .forcing(Forcing::Game)
}

/// A new suit at the 3 level: five of it and five of my first suit
#[must_use]
pub fn five_five() -> SuitedNode {
    GenericNode::new(DEVELOP_FIVE_FIVE)
        .stage(Stage::Continuation)
        .notes("Game forced, no fit yet: five of a new suit as well as five of my first, at the 3 level.")
        // After a 2/1 only: over 1m-1M-2NT the 3-level minor is new minor
        // forcing, and after the fourth suit nothing is new.
        .available(after(Role::Responder, &[TWO_ONE_TWO_NT, TWO_ONE_SECOND_SUIT]).and(game_forced()))
        .for_each_suit(SuitRole::Unbid)
        // A minor: a 2/1 responder with five spades bid 1♠ first.
        .within(SuitRole::Minor)
        .within(SuitRole::CheapestAt(3))
        .bid_cheapest(SUIT)
        .when_seen(|view, suit, _| match view.own_suits.first() {
            Some(first) => all(vec![at_least(suit, 5), at_least(*first, 5)]),
            None => never(),
        })
        .forcing(Forcing::Game)
}

/// 4 of partner's six-card major: no fit, and 3NT not safe
#[must_use]
pub fn six_no_fit() -> SuitedNode {
    GenericNode::new(DEVELOP_SIX_NO_FIT)
        .stage(Stage::Continuation)
        .notes("No fit for partner's six-card major and 3NT not safe: 4 of it anyway.")
        .available(after(Role::Opener, &[DEVELOP_SIX_CARD_MAJOR]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when_seen(|view, _, _| not(notrump_safe(view)))
}

/// 3 of the minor: no stopper in a suspect major
///
/// Opener's minor when opener opened one, else my own minor.
#[must_use]
pub fn no_stopper() -> SuitedNode {
    GenericNode::new(DEVELOP_NO_STOPPER)
        .stage(Stage::Continuation)
        .notes("Game forced, no fit yet, and a major nobody has shown not stopped: 3 of opener's minor (my own when opener opened a major). Opener bids 3NT with a stopper, else 4 of a minor.")
        .available(developing())
        .for_each_suit(SuitRole::Ours)
        .within(SuitRole::Minor)
        .bid(3, SUIT)
        .when_seen(|view, suit, _| {
            let opening = view.opening.and_then(|bid| bid.strain.suit());
            let minor = |suit: &Suit| matches!(suit, Suit::Clubs | Suit::Diamonds);
            let wanted = match opening {
                Some(opened) if minor(&opened) => Some(opened),
                _ => view.own_suits.iter().copied().find(minor),
            };
            if wanted != Some(suit) {
                return never();
            }
            // No stopper to show either: none in a major neither of us has
            // bid or partner has shown stopped.
            let showable: Vec<Pred> = [Suit::Hearts, Suit::Spades]
                .into_iter()
                .filter(|major| !view.own_suits.contains(major) && !view.proves(Who::Partner, &stopper(*major)))
                .map(|major| not(stopper(major)))
                .collect();
            all(vec![game_values(), not(notrump_safe(view)), all(showable)])
        })
        .artificial()
}

/// 4 of partner's minor over "no stopper", without one either; with one,
/// 3NT (the generic notrump game)
#[must_use]
pub fn no_stopper_four_m() -> SuitedNode {
    GenericNode::new(DEVELOP_NO_STOPPER_FOUR_M)
        .stage(Stage::Continuation)
        .notes("No stopper in the suspect major either: 4 of partner's minor. With one, 3NT.")
        .available(after(Role::Opener, &[DEVELOP_NO_STOPPER]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when_seen(|view, _, _| not(notrump_safe(view)))
}

// ---------------------------------------------------------------------------
// Walsh: 1♣-1♦ (game forcing with a major), then opener's 1NT or 2♣, then
// responder's major at the 2 level: game forcing, no fit yet (agreed
// 2026-12-18)

/// 2 of my major after Walsh's 1♦ and opener's 1NT or 2♣: game values and
/// four or more, game forcing
#[must_use]
pub fn walsh_game_force() -> SuitedNode {
    GenericNode::new(WALSH_GAME_FORCE)
        .stage(Stage::Continuation)
        .notes("After Walsh's 1♦ and opener's 1NT or 2♣: game values with four or more in the major, game forcing. With both, hearts.")
        .available(
            after(Role::Responder, &[MINOR_NOTRUMP_REBID, MINOR_REBID])
                .and(last_bid_was(Who::Me, MINOR_ONE_OVER_ONE))
                .and(opening_bid("1C")),
        )
        .for_each_suit(SuitRole::Major)
        .bid(2, SUIT)
        .when(|suit| all(vec![game_values(), at_least(suit, 4)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
}

fn after_walsh_game_force() -> Available {
    after(Role::Opener, &[WALSH_GAME_FORCE])
}

/// 3 of partner's major: four of it, an 8-card fit
#[must_use]
pub fn walsh_fit() -> SuitedNode {
    GenericNode::new(WALSH_FIT)
        .stage(Stage::Continuation)
        .notes("Four of partner's major: the fit, at the 3 level, leaving room below game.")
        .available(after_walsh_game_force())
        .for_each_suit(SuitRole::PartnerLast)
        .bid(3, SUIT)
        .when(|suit| at_least(suit, 4))
}

/// 2♠ over 2♥: four spades, without four hearts
#[must_use]
pub fn walsh_other_major() -> SuitedNode {
    GenericNode::new(WALSH_OTHER_MAJOR)
        .stage(Stage::Continuation)
        .notes("Four of the other major, without four of partner's: 2♠ over 2♥.")
        .available(after_walsh_game_force())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .within(SuitRole::CheapestAt(2))
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 4))
}

/// 2NT: balanced, no fit
#[must_use]
pub fn walsh_notrump() -> FixedNode {
    GenericNode::new(WALSH_NOTRUMP)
        .stage(Stage::Continuation)
        .notes("Balanced (the 1NT rebid), without four of either major: responder develops as after any game-forcing 2NT.")
        .available(after_walsh_game_force())
        .bid(2, Strain::Notrump)
        .when(shape(ShapeClass::Balanced))
}

/// 3♦: four or more diamonds, a fit with responder's 1♦
#[must_use]
pub fn walsh_diamonds() -> FixedNode {
    GenericNode::new(WALSH_DIAMONDS)
        .stage(Stage::Continuation)
        .notes("Four or more diamonds: a fit with responder's 1♦.")
        .available(after_walsh_game_force())
        .bid(3, Strain::Diamonds)
        .when(at_least(Suit::Diamonds, 4))
}

/// 3♣: none of the above, and no stopper in the other major; with one, 3NT
#[must_use]
pub fn walsh_no_stopper() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(WALSH_NO_STOPPER)
        .stage(Stage::Continuation)
        .notes("No fit and no stopper in the other major: 3♣. With one, 3NT.")
        .available(after_walsh_game_force())
        .for_each_suit(SuitRole::OpeningSuit)
        .with_suit(SuitRole::PartnerLast)
        .bid(3, SUIT)
        .when(|[_, major]| {
            let other = if major == Suit::Hearts { Suit::Spades } else { Suit::Hearts };
            not(stopper(other))
        })
}

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        six_card_major().into(),
        six_no_fit().into(),
        no_stopper().into(),
        no_stopper_four_m().into(),
        five_five().into(),
        walsh_game_force().into(),
        walsh_fit().into(),
        walsh_other_major().into(),
        walsh_notrump().into(),
        walsh_diamonds().into(),
        walsh_no_stopper().into(),
    ]
}

/// The choices between these nodes: a fit, then a search, then the stoppers
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[TWO_ONE_CONFIRM_THE_FIT, NEW_MINOR_FORCING, DEVELOP_SIX_CARD_MAJOR, DEVELOP_FIVE_FIVE, DEVELOP_NO_STOPPER])
            .named("game forced: a fit, new minor, six cards, then stoppers"),
        Discriminator::prefer("2/1: five-five before waiting", &[DEVELOP_FIVE_FIVE], &[TWO_ONE_WAITING_TWO_NT]),
        Discriminator::in_order(&[WALSH_FIT, WALSH_OTHER_MAJOR, WALSH_NOTRUMP, WALSH_DIAMONDS, WALSH_NO_STOPPER])
            .named("Walsh GF: a fit, the other major, balanced, diamonds, then no stopper"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(), discriminators())
}
