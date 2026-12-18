//! Escapes from unacceptable part scores (agreed 2026-12-11).
//!
//! A suit part score is acceptable with 6-0, 5-2 or 4-4 or better in trumps
//! (see [`is_acceptable`](crate::abstractions::fit::is_acceptable)); 4-3 and
//! 5-1 are not.  When partner's natural, non-forcing suit bid would leave us
//! in a contract that can be unacceptable, given what partner has shown and
//! my hand, there are two escapes, the cheaper first:
//!
//! - **Partner's first suit**: return with 2+ cards where that makes 5-2 or
//!   4-4 or better (1♥-1NT-2♦-2♥ with two hearts; 1♣-1♥-2♦-3♣).
//! - **A six-card suit**: one our side has bid (1♦-1♥-2♣-2♥), up to the 3
//!   level, or a new one that isn't the fourth suit: at the 2 level, or a
//!   minor at the 3 level.
//!
//! Escapes are the weak hand's option: every other bid comes first, so an
//! invitation or a raise keeps its place.  `cargo run -- unacceptable` lists
//! the lines that can still stop in an unacceptable contract.

use crate::system::view::Stage;
use crate::abstractions::knowledge::acceptable;
use crate::constraint::{all, never, not};
use crate::abstractions::vocabulary::at_least;
use crate::system::author::{Authored, Discriminator, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode};
use crate::system::available::{
    Available, competitive, contract_below, game_forced, has_bid, last_bid_was_any, our_suits_at_least, last_bid_artificial, last_bid_forcing, partner_bid_last,
};
use crate::system::view::Who;
use contract_bridge::Suit;

/// Return to partner's first suit
pub const ESCAPE_TO_FIRST: &str = "escape: partner's first suit";
/// Bid a six-card suit
pub const ESCAPE_TO_SIX: &str = "escape: a new six-card suit";
/// Bid a new six-card minor at the 3 level
pub const ESCAPE_TO_SIX_MINOR: &str = "escape: a new six-card minor at the 3 level";
/// Bid a six-card suit our side has bid
pub const ESCAPE_TO_SIX_BID: &str = "escape: a six-card suit already bid";

/// Partner's natural, non-forcing part score, below 3NT, after I've bid
/// (so never over an opening), with the opponents silent
fn after_a_part_score() -> Available {
    partner_bid_last()
        .and(has_bid(Who::Me))
        .and(!competitive())
        .and(!last_bid_artificial())
        .and(!last_bid_forcing())
        .and(!game_forced())
        .and(contract_below("3NT"))
}

/// Return to partner's first suit, where partner's last suit can be unacceptable
#[must_use]
pub fn escape_to_first() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(ESCAPE_TO_FIRST)
        .stage(Stage::Continuation)
        .notes("Partner's last suit can be a poor fit (worse than 6-0, 5-2 or 4-4), and partner's first suit is acceptable with my 2+ cards: back to it, at the 3 level at most.")
        .available(after_a_part_score().and(!partner_escaped()))
        .for_each_suit(SuitRole::PartnerFirst)
        .within(SuitRole::CheapestAtMost(3))
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(|[first, last]| all(vec![not(acceptable(last)), at_least(first, 2), acceptable(first)]))
}

/// Bid a new six-card suit, where partner's last suit can be unacceptable,
/// at the 2 level, while our side has bid at most two suits: a fourth suit
/// is forcing, and a new suit at the 3 level is never the weak hand's
#[must_use]
pub fn escape_to_six() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(ESCAPE_TO_SIX)
        .stage(Stage::Continuation)
        .notes("Partner's last suit can be a poor fit (worse than 6-0, 5-2 or 4-4): bid my new six-card suit (not the fourth suit), at the 2 level.")
        .available(after_a_part_score().and(!our_suits_at_least(3)).and(!partner_escaped()))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::CheapestAtMost(2))
        // Not spades: a weak hand with six bids 1♠ first (since Walsh's 1♦
        // became game forcing, 2026-12-18, no weak hand hides them).
        .within(SuitRole::Except(Suit::Spades))
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .when(|[mine, last]| if mine == last { never() } else { all(vec![not(acceptable(last)), at_least(mine, 6)]) })
}

/// Bid a new six-card minor at the 3 level, where partner's last suit can
/// be unacceptable (a new major there is never needed)
#[must_use]
pub fn escape_to_six_minor() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(ESCAPE_TO_SIX_MINOR)
        .stage(Stage::Continuation)
        .notes("Partner's last suit can be a poor fit (worse than 6-0, 5-2 or 4-4): bid my new six-card minor (not the fourth suit) at the 3 level.")
        .available(after_a_part_score().and(!our_suits_at_least(3)).and(!partner_escaped()))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Minor)
        .within(SuitRole::CheapestAt(3))
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .when(|[mine, last]| all(vec![not(acceptable(last)), at_least(mine, 6)]))
}

/// Bid a six-card suit our side has already bid, where partner's last suit
/// can be unacceptable
#[must_use]
pub fn escape_to_six_bid() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(ESCAPE_TO_SIX_BID)
        .stage(Stage::Continuation)
        .notes("Partner's last suit can be a poor fit (worse than 6-0, 5-2 or 4-4): bid my six-card suit already bid by our side, at the 3 level at most.")
        .available(after_a_part_score().and(!partner_escaped()))
        .for_each_suit(SuitRole::Ours)
        .within(SuitRole::CheapestAtMost(3))
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .when(|[mine, last]| if mine == last { never() } else { all(vec![not(acceptable(last)), at_least(mine, 6)]) })
}

/// Partner's last bid was an escape: no escaping back
fn partner_escaped() -> Available {
    last_bid_was_any(Who::Partner, &[ESCAPE_TO_FIRST, ESCAPE_TO_SIX, ESCAPE_TO_SIX_MINOR, ESCAPE_TO_SIX_BID])
}

/// The choices: the cheaper escape, and every other bid before an escape
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    use crate::constraint::always;
    use contract_bridge::auction::Call;
    vec![
        Discriminator::last("any other bid before an escape", &[ESCAPE_TO_FIRST, ESCAPE_TO_SIX, ESCAPE_TO_SIX_MINOR, ESCAPE_TO_SIX_BID]),
        Discriminator::new("escapes: the cheaper", &[ESCAPE_TO_FIRST, ESCAPE_TO_SIX, ESCAPE_TO_SIX_MINOR, ESCAPE_TO_SIX_BID], |x, y| match (x.call, y.call) {
            (Call::Bid(x), Call::Bid(y)) if x < y => always(),
            _ => never(),
        }),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(vec![escape_to_first().into(), escape_to_six().into(), escape_to_six_minor().into(), escape_to_six_bid().into()], discriminators())
}
