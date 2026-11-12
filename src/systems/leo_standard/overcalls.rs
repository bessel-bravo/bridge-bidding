//! The overcaller: the first of our side to act after the opponents open.
//!
//! Each node states its default strength over a one-level suit opening in
//! the direct seat (1♥-?).  The auction moves only the minimums
//! ([`adjustments`]):
//!
//! | Node | Default | Call |
//! |---|---|---|
//! | 1NT overcall | 15-17, balanced, the opponents' suit stopped | 1NT; system on |
//! | Strong double | 18+, any shape; will bid again | X |
//! | Jump overcall | 6-10, 6+ cards; pre-emptive | 2 of a suit ranking above theirs |
//! | Overcall | 8-16, 5+ cards | the suit at the cheapest level; +3 a level above one |
//! | Takeout double | 12-17, 3+ in every unbid suit | X; +3 for each level above two partner must answer at |
//!
//! Ties go in that order.  Situations, the first that applies deciding:
//! the balancing seat (1♠-P-P-?) and a two-level opening (2♥-? and
//! 2♥-P-P-?) take 3 off every minimum but the strong double's (always 18+).
//!
//! The opening must be natural: the opener showed 2+ cards in its suit, so
//! not over a strong 2♣ or notrump (later).  Over the multi, the opponents'
//! 2♥ or 2♠ reads as the opening.  Minor stoppers are
//! 4+ cards for now: the hidden base only records honour stoppers in short
//! majors.

use crate::abstractions::private::ShapeClass;
use crate::abstractions::knowledge::game_values;
use crate::abstractions::vocabulary::{at_least, shape, stopper};
use crate::constraint::{all, always};
use crate::system::adjust::{Adjustment, Cost};
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher};
use crate::system::available::{
    Available, balancing, bid_count, has_acted, has_bid, last_bid_was, natural_opening, opening_level, role,
};
use crate::system::view::{Role, Who};
use contract_bridge::{Strain, Suit};

/// The overcaller's first call: only the opening bid, natural, and our side
/// hasn't acted
#[must_use]
pub fn overcaller() -> Available {
    role(Role::Overcaller)
        .and(!has_acted(Who::Me))
        .and(!has_acted(Who::Partner))
        .and(bid_count(1))
        .and(natural_opening(2))
}

/// 1NT: 15-17 balanced with their suit stopped, and our notrump system on
#[must_use]
pub fn notrump_overcall() -> SuitedNode {
    GenericNode::new("1NT overcall")
        .notes("15-17 HCP, balanced, with the opponents' suit stopped. Stayman and transfers are on.")
        .available(overcaller())
        .for_each_suit(SuitRole::Opponent)
        .bid(1, Strain::Notrump)
        .when(|theirs| all(vec![shape(ShapeClass::Balanced), stopper(theirs)]))
        .strength(15..=17, Cost::Free)
}

/// X: 18+, any shape, and will bid again
///
/// Always 18+: the situation's discount is for bids near the thresholds, so
/// only the takeout double's minimum goes down.  Its rebid
/// ([`strong_double_rebid`]) repeats the same strength.
#[must_use]
pub fn strong_double() -> FixedNode {
    GenericNode::new("strong double")
        .notes("18+ HCP, any shape: doubles first and will bid again.")
        .available(overcaller())
        .double()
        .when(always())
        .strength_priced(STRONG, Cost::Free)
}

/// The strong double's strength, which its rebid repeats
const STRONG: core::ops::RangeFrom<u8> = 18..;

/// My only call so far was a double, and partner didn't cue-bid (the
/// placeholders answer that)
fn after_my_double() -> Available {
    role(Role::Overcaller)
        .and(has_acted(Who::Me))
        .and(!has_bid(Who::Me))
        .and(!last_bid_was(Who::Partner, "takeout: cue bid"))
}

/// The strong doubler bids again, cheapest, never in their suit: a 4+ major,
/// else a 5+ minor, else notrump (every other hand, so no stopper needed)
#[must_use]
pub fn strong_double_rebid() -> Vec<GenericNode> {
    let suit = |name: &str, notes: &str, within: SuitRole, length: u8| -> GenericNode {
        GenericNode::new(name)
            .notes(notes)
            .available(after_my_double())
            .for_each_suit(SuitRole::NotOpponent)
            .within(within)
            .bid_cheapest(SUIT)
            .when(move |suit| at_least(suit, length))
            .strength_priced(STRONG, Cost::Free)
            .discriminate_suits(longest_then_higher())
            .contested()
            .into()
    };
    vec![
        GenericNode::new("strong double: major game")
            .notes("The strong double's rebid with game values and a five-card or longer major: game in it.")
            .available(after_my_double())
            .for_each_suit(SuitRole::NotOpponent)
            .within(SuitRole::Major)
            .bid(4, SUIT)
            .when(|suit| all(vec![at_least(suit, 5), game_values()]))
            .strength_priced(STRONG, Cost::Free)
            .discriminate_suits(longest_then_higher())
            .contested()
            .into(),
        suit("strong double: major", "The strong double's rebid: a four-card or longer major, cheapest.", SuitRole::Major, 4),
        suit("strong double: minor", "The strong double's rebid: a five-card or longer minor, cheapest.", SuitRole::Minor, 5),
        GenericNode::new("strong double: notrump")
            .notes("The strong double's rebid without a four-card major or five-card minor: notrump, cheapest.")
            .available(after_my_double())
            .bid_cheapest(Strain::Notrump)
            .when(always())
            .strength_priced(STRONG, Cost::Free)
            .contested()
            .into(),
    ]
}

/// 2 of a higher suit, jumping: 6-10 with six or more
#[must_use]
pub fn jump_overcall() -> SuitedNode {
    GenericNode::new("jump overcall")
        .notes("6-10 HCP with six or more cards: a jump to 2 of a suit ranking above theirs.")
        .available(overcaller())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::CheapestAt(1))
        .bid(2, SUIT)
        .when(|suit| at_least(suit, 6))
        .strength(6..=10, Cost::Free)
        .preemptive()
        .discriminate_suits(longest_then_higher())
}

/// A suit at the cheapest level: 8-16 with five or more, more a level higher
#[must_use]
pub fn overcall() -> SuitedNode {
    GenericNode::new("overcall")
        .notes("8-16 HCP with five or more cards, at the cheapest level: 3 more for each level above one.")
        .available(overcaller())
        .for_each_suit(SuitRole::Unbid)
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 5))
        .strength(8..=16, Cost::Above(1))
        .discriminate_suits(longest_then_higher())
}

/// X: 12-17 with three or more in every suit they haven't bid
#[must_use]
pub fn takeout_double() -> SuitedNode {
    GenericNode::new("takeout double")
        .notes(
            "12-17 HCP with three or more cards in every unbid suit: 3 more for each level above two \
             partner must answer at (2♠-X: 15, 3♠-X: 18).",
        )
        .available(overcaller())
        .for_each_suit(SuitRole::Opponent)
        .double()
        .when(|theirs| all(Suit::ASC.into_iter().filter(|suit| *suit != theirs).map(|suit| at_least(suit, 3)).collect()))
        .strength(12..=17, Cost::Advance)
}

// Over the multi the overcaller waits: once their major shows (2♦-P-2♥-?,
// or 2♦-P-2♥-P-P-?) the auction reads as a natural weak two
// ([`AuctionView::with_history`]), and these nodes act over it.
//
// [`AuctionView::with_history`]: crate::system::view::AuctionView::with_history

/// Every overcaller node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        notrump_overcall().into(),
        strong_double().into(),
        jump_overcall().into(),
        overcall().into(),
        takeout_double().into(),
    ]
    .into_iter()
    .chain(strong_double_rebid())
    .collect()
}

/// The overcaller's order
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&["1NT overcall", "strong double", "jump overcall", "overcall", "takeout double"])
            .named("overcaller: 1NT, strong double, jump overcall, overcall, takeout double"),
        Discriminator::in_order(&[
            "strong double: major game",
            "strong double: major",
            "strong double: minor",
            "strong double: notrump",
        ])
        .named("strong double: a major game, a major, a minor, notrump"),
    ]
}

/// What the auction does to competitive minimums: the first that applies decides
#[must_use]
pub fn adjustments() -> Vec<Adjustment> {
    vec![
        Adjustment::new("balancing seat", balancing(), -3),
        Adjustment::new("over a two-level opening", opening_level(2), -3),
    ]
}
