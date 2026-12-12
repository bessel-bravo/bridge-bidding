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
//! | Takeout double | 12-17, 3+ in every unbid suit (4+ in each of two) | X; +3 for each level of their bid above one |
//!
//! Ties go in that order.  The 1NT and jump overcalls are only over the
//! opening bid (1♥-? and 1♥-P-P-?); the rest come in wherever only the
//! opponents have bid, after a natural opening, below 3NT (never at game
//! level).  Situations, the first that
//! applies deciding, move every minimum but the strong double's (always
//! 18+).  The plain lines are the cheapest places to come in; any other
//! line costs +2, since their auction shows more than an opening:
//!
//! | Line | Situation | Shift |
//! |---|---|---|
//! | 1x P 1y | over a one-over-one response | +2 |
//! | 1x P 1y P 1N | over opener's 1NT rebid | 0 |
//! | 1x P 1y P 1N P P | balancing after a 1NT rebid | -1 |
//! | 1M P 1N | over 1M-1NT | +2 |
//! | 1M P 2M | over a single raise | +1 |
//! | 1M P 2M P P | balancing over a single raise, presuming a fit | -5 (-3 balancing, -2 the presumed fit) |
//! | 1m P 3M, or a pre-emptive jump | over a weak jump response | -1 |
//! | 1♠ P P | the balancing seat | -3 |
//! | 2♥, 2♥ P P, 3♣, 3♣ P P | over a pre-emptive opening (2 or 3 level) | -3 |
//! | anything else they've bid | their auction shows more | +2 |
//!
//! Most of their auctions show more than a bare opening, so cost more;
//! balancing after they've stopped low costs less (agreed 2026-11-13).
//!
//! The opening must be natural: the opener showed 2+ cards in its suit, so
//! not over a strong 2♣ or notrump (later).  Over the multi, the opponents'
//! 2♥ or 2♠ reads as the opening.  Minor stoppers are
//! 4+ cards for now: the hidden base only records honour stoppers in short
//! majors.

use crate::system::view::Stage;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::knowledge::game_values;
use crate::abstractions::vocabulary::{Points, at_least, shape, stopper};
use crate::constraint::{Pred, all, always};
use crate::system::adjust::{Adjustment, Cost};
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher};
use crate::system::available::{
    Available, balancing, bid_count, contract_below, has_acted, has_bid, last_bid_was, line, natural_opening, opening_level,
    role,
};
use crate::system::view::{Role, Who};
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::responses::PREEMPTIVE_MAJOR;

/// The node 'strong double: major'
pub const STRONG_DOUBLE_MAJOR: &str = "strong double: major";
/// The node 'strong double: minor'
pub const STRONG_DOUBLE_MINOR: &str = "strong double: minor";
/// The node 'takeout: cue bid'
pub const TAKEOUT_CUE_BID: &str = "takeout: cue bid";

/// The node 'strong double'
pub const STRONG_DOUBLE: &str = "strong double";
/// The node 'strong double: major game'
pub const STRONG_DOUBLE_MAJOR_GAME: &str = "strong double: major game";
/// The node 'jump overcall'
pub const JUMP_OVERCALL: &str = "jump overcall";
/// The node 'overcall'
pub const OVERCALL: &str = "overcall";
/// The node 'takeout double'
pub const TAKEOUT_DOUBLE: &str = "takeout double";

/// The node '1NT overcall', for other blocks to follow
pub const NOTRUMP_OVERCALL: &str = "1NT overcall";
/// The node 'strong double: notrump', for other blocks to follow
pub const STRONG_DOUBLE_NOTRUMP: &str = "strong double: notrump";

/// The plain lines the overcaller may still come in over, and what each
/// does to the minimums (see the module notes): name, line, shift
///
/// Balancing over a single raise is the balancing seat's -3 and -2 more for
/// a presumed fit: they hold eight or more of their suit, so we're short
/// there and long elsewhere, likely with a fit of our own not yet found, and
/// their stopping low leaves partner with values.
pub const PLAIN_LINES: [(&str, &str, i8); 7] = [
    ("over a one-over-one response", "1x P 1y", 2),
    ("over opener's 1NT rebid", "1x P 1y P 1N", 0),
    ("balancing after a 1NT rebid", "1x P 1y P 1N P P", -1),
    ("over 1M-1NT", "1M P 1N", 2),
    ("over a single raise", "1M P 2M", 1),
    ("balancing over a single raise, presuming a fit", "1M P 2M P P", -5),
    ("over a weak jump response", "1m P 3M", -1),
];

/// Their 2NT ask over a weak two (2♥-P-2NT): no defence yet, as over the
/// multi's (TODO: the notrump defence, when there is one)
#[must_use]
pub fn over_their_ask() -> Available {
    line("2x P 2N")
}

/// Over a pre-emptive jump response (1♣-P-2♥): a weak jump, like 1m-P-3M
fn over_a_weak_jump() -> Available {
    last_bid_was(Who::Rho, PREEMPTIVE_MAJOR).and(bid_count(2))
}

/// Our side hasn't acted, over a natural opening
#[must_use]
pub fn silent_over_a_natural_opening() -> Available {
    role(Role::Overcaller).and(!has_acted(Who::Me)).and(!has_acted(Who::Partner)).and(natural_opening(2))
}

/// The overcaller's first call over the opening bid alone: direct or balancing
#[must_use]
pub fn direct() -> Available {
    silent_over_a_natural_opening().and(bid_count(1))
}

/// The overcaller's first call: over a natural opening, whatever the
/// opponents have bid since, while our side is silent and their contract
/// is below 3NT
///
/// The situations price it: the plain lines (see the module notes) are the
/// cheapest places to come in, and any other line costs more.  Generic
/// overcalls never reach game level (agreed 2026-11-13): competing at game
/// will be its own nodes.
#[must_use]
pub fn overcaller() -> Available {
    silent_over_a_natural_opening().and(contract_below("3NT")).and(!over_their_ask())
}

/// The overcaller's HCP, over a one-level suit opening in the direct seat:
/// this block's parameters (the situations and price move them)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// 1NT overcall, balanced with their suit stopped
    pub notrump: Points,
    /// Strong double, any shape; its rebid repeats it
    pub strong_double: Points,
    /// Jump overcall, six or more cards
    pub jump: Points,
    /// Overcall, five or more cards
    pub overcall: Points,
    /// Takeout double
    pub takeout: Points,
}

impl Default for Params {
    /// Leo's: 1NT 15-17, strong double 18+, jump 6-10, overcall 8-16, takeout 12-17
    fn default() -> Self {
        Self {
            notrump: Points::range(15, 17),
            strong_double: Points::from(18),
            jump: Points::range(6, 10),
            overcall: Points::range(8, 16),
            takeout: Points::range(12, 17),
        }
    }
}

/// 1NT: 15-17 balanced with their suit stopped, and our notrump system on
#[must_use]
pub fn notrump_overcall(params: &Params) -> SuitedNode {
    GenericNode::new(NOTRUMP_OVERCALL)
        .stage(Stage::Overcalling)
        .notes(format!(
            "{} HCP, balanced, with the opponents' suit stopped. Stayman and transfers are on.",
            params.notrump
        ))
        .available(direct())
        .for_each_suit(SuitRole::Opponent)
        .bid(1, Strain::Notrump)
        .when(|theirs| all(vec![shape(ShapeClass::Balanced), stopper(theirs)]))
        .strength(params.notrump, Cost::Free)
}

/// X: 18+, any shape, and will bid again
///
/// Always 18+: the situation's discount is for bids near the thresholds, so
/// only the takeout double's minimum goes down.  Its rebid
/// ([`strong_double_rebid`]) repeats the same strength.
#[must_use]
pub fn strong_double(params: &Params) -> FixedNode {
    GenericNode::new(STRONG_DOUBLE)
        .stage(Stage::Overcalling)
        .notes(format!("{} HCP, any shape: doubles first and will bid again.", params.strong_double))
        .available(overcaller())
        .double()
        .when(always())
        .strength_priced(params.strong_double, Cost::Free)
}

/// My only call so far was a double, and partner didn't cue-bid (the
/// placeholders answer that)
fn after_my_double() -> Available {
    role(Role::Overcaller)
        .and(has_acted(Who::Me))
        .and(!has_bid(Who::Me))
        .and(!last_bid_was(Who::Partner, TAKEOUT_CUE_BID))
        // Over a pre-empt, a rebid past 5♥ never comes up.
        .and(contract_below("5H"))
}

/// The strong doubler bids again, cheapest, never in their suit: a 4+ major,
/// else a 5+ minor, else notrump (every other hand, so no stopper needed)
#[must_use]
pub fn strong_double_rebid(params: &Params) -> Vec<GenericNode> {
    let strong = params.strong_double;
    let suit = |name: &str, notes: &str, within: SuitRole, length: u8| -> GenericNode {
        GenericNode::new(name)
            .stage(Stage::Messy)
            .notes(notes)
            .available(after_my_double())
            .for_each_suit(SuitRole::NotOpponent)
            .within(within)
            .bid_cheapest(SUIT)
            .when(move |suit| at_least(suit, length))
            .strength_priced(strong, Cost::Free)
            .discriminate_suits(longest_then_higher())
            .contested()
            .into()
    };
    vec![
        GenericNode::new(STRONG_DOUBLE_MAJOR_GAME)
            .stage(Stage::Messy)
            .notes("The strong double's rebid with game values and a five-card or longer major: game in it.")
            .available(after_my_double())
            .for_each_suit(SuitRole::NotOpponent)
            .within(SuitRole::Major)
            .bid(4, SUIT)
            .when(|suit| all(vec![at_least(suit, 5), game_values()]))
            .strength_priced(strong, Cost::Free)
            .discriminate_suits(longest_then_higher())
            .contested()
            .into(),
        suit(STRONG_DOUBLE_MAJOR, "The strong double's rebid: a four-card or longer major, cheapest.", SuitRole::Major, 4),
        suit(STRONG_DOUBLE_MINOR, "The strong double's rebid: a five-card or longer minor, cheapest.", SuitRole::Minor, 5),
        GenericNode::new(STRONG_DOUBLE_NOTRUMP)
            .stage(Stage::Messy)
            .notes("The strong double's rebid without a four-card major or five-card minor: notrump, cheapest.")
            .available(after_my_double())
            .bid_cheapest(Strain::Notrump)
            .when(always())
            .strength_priced(strong, Cost::Free)
            .contested()
            .into(),
    ]
}

/// 2 of a higher suit, jumping: 6-10 with six or more
#[must_use]
pub fn jump_overcall(params: &Params) -> SuitedNode {
    GenericNode::new(JUMP_OVERCALL)
        .stage(Stage::Overcalling)
        .notes(format!("{} HCP with six or more cards: a jump to 2 of a suit ranking above theirs.", params.jump))
        .available(direct())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::CheapestAt(1))
        .bid(2, SUIT)
        .when(|suit| at_least(suit, 6))
        .strength(params.jump, Cost::Free)
        .preemptive()
        .discriminate_suits(longest_then_higher())
}

/// A suit at the cheapest level: 8-16 with five or more, more a level higher
#[must_use]
pub fn overcall(params: &Params) -> SuitedNode {
    GenericNode::new(OVERCALL)
        .stage(Stage::Overcalling)
        .notes(format!(
            "{} HCP with five or more cards, at the cheapest level: 3 more for each level above one.",
            params.overcall
        ))
        .available(overcaller())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::CheapestAtMost(3))
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 5))
        .strength(params.overcall, Cost::Above(1))
        .discriminate_suits(longest_then_higher())
}

/// X: 12-17 with three or more cards in every suit they haven't bid, or
/// four or more in each when they've bid two
#[must_use]
pub fn takeout_double(params: &Params) -> FixedNode {
    let min = params.takeout.min;
    GenericNode::new(TAKEOUT_DOUBLE)
        .stage(Stage::Overcalling)
        .notes(format!(
            "{} HCP with three or more cards in every unbid suit (four or more in each of two), over 1♥ \
             to 2♦: 3 fewer over 1♣/1♦, 3 more over 2♥ to 3♦, and so on (1♦-X: {}, 1♠-X: {min}, 2♠-X: {}, \
             3♠-X: {}).",
            params.takeout,
            min - 3,
            min + 3,
            min + 6
        ))
        .available(overcaller())
        .double()
        .when_seen(|view, _| takeout_shape(&view.unbid_suits()))
        .strength(params.takeout, Cost::Rank)
}

/// Support for every unbid suit: 3+ in each of three, 4+ in each of two
fn takeout_shape(unbid: &[Suit]) -> Pred {
    let length = if unbid.len() > 2 { 3 } else { 4 };
    all(unbid.iter().map(|suit| at_least(*suit, length)).collect())
}

// Over the multi the overcaller waits: once their major shows (2♦-P-2♥-?,
// or 2♦-P-2♥-P-P-?) the auction reads as a natural weak two
// ([`AuctionView::with_history`]), and these nodes act over it.
//
// [`AuctionView::with_history`]: crate::system::view::AuctionView::with_history

/// Every overcaller node
#[must_use]
pub fn nodes(params: &Params) -> Vec<GenericNode> {
    vec![
        notrump_overcall(params).into(),
        strong_double(params).into(),
        jump_overcall(params).into(),
        overcall(params).into(),
        takeout_double(params).into(),
    ]
    .into_iter()
    .chain(strong_double_rebid(params))
    .collect()
}

/// The overcaller's order
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[NOTRUMP_OVERCALL, STRONG_DOUBLE, JUMP_OVERCALL, OVERCALL, TAKEOUT_DOUBLE])
            .named("overcaller: 1NT, strong double, jump overcall, overcall, takeout double"),
        Discriminator::in_order(&[
            STRONG_DOUBLE_MAJOR_GAME,
            STRONG_DOUBLE_MAJOR,
            STRONG_DOUBLE_MINOR,
            STRONG_DOUBLE_NOTRUMP,
        ])
        .named("strong double: a major game, a major, a minor, notrump"),
    ]
}

/// What the auction does to competitive minimums: the first that applies decides
#[must_use]
pub fn adjustments() -> Vec<Adjustment> {
    let mut adjustments: Vec<Adjustment> =
        PLAIN_LINES.iter().map(|(name, plain, shift)| Adjustment::new(*name, line(plain), *shift)).collect();
    adjustments.push(Adjustment::new("over a pre-emptive jump response", over_a_weak_jump(), -1));
    adjustments.push(Adjustment::new("balancing seat", balancing(), -3));
    // Every natural opening at the 2 or 3 level is pre-emptive (weak twos,
    // three-level pre-empts); the strong 2♣ has no defence yet.
    adjustments.push(Adjustment::new("over a pre-emptive opening", opening_level(2).or(opening_level(3)), -3));
    adjustments.push(Adjustment::new("their auction shows more", !bid_count(1), 2));
    adjustments
}

/// This block's nodes, discriminators and situations, as a package
#[must_use]
pub fn package(params: &Params) -> crate::system::author::Authored {
    let mut package = crate::system::author::Authored::new(nodes(params), discriminators());
    package.adjustments.situations = adjustments();
    package
}
