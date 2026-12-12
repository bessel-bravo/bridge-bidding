//! Responding to notrump: Stayman and transfers.
//!
//! These are suit ideas rather than point ranges, so they apply after
//! whichever notrump bids a system names (1NT and 2NT openings, say, but not
//! every notrump), at whatever level that notrump was: everything is bid at
//! the cheapest level.
//!
//! - Stayman: clubs asks for a 4-card major.  Opener bids diamonds with none,
//!   hearts with hearts, spades with spades but not hearts.
//! - Transfers: the suit below a 5+ card major shows that major (with 5-5,
//!   spades).  Opener bids the suit above, completing the transfer.
//!
//! TODO: super accepts.

use crate::abstractions::vocabulary::at_least;
use crate::constraint::{Pred, all, always, any, not};
use crate::system::author::{
    Authored, FixedNode, Forcing, GenericNode, SUIT_ABOVE, SUIT_BELOW, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::available::{Available, last_bid_was};
use crate::system::view::{Stage, Who};
use contract_bridge::{Strain, Suit};

/// The node 'Stayman: no major'
pub const STAYMAN_NO_MAJOR: &str = "Stayman: no major";
/// The node 'Stayman: hearts'
pub const STAYMAN_HEARTS: &str = "Stayman: hearts";
/// The node 'Stayman: spades'
pub const STAYMAN_SPADES: &str = "Stayman: spades";

/// The node 'transfer', for other blocks to follow
pub const TRANSFER: &str = "transfer";
/// The node 'transfer completion', for other blocks to follow
pub const TRANSFER_COMPLETION: &str = "transfer completion";
/// The node 'Stayman: no major' over our 1NT overcall: messy
pub const STAYMAN_NO_MAJOR_OVERCALL: &str = "Stayman: no major (overcall)";
/// The node 'Stayman: hearts' over our 1NT overcall: messy
pub const STAYMAN_HEARTS_OVERCALL: &str = "Stayman: hearts (overcall)";
/// The node 'Stayman: spades' over our 1NT overcall: messy
pub const STAYMAN_SPADES_OVERCALL: &str = "Stayman: spades (overcall)";
/// The node 'transfer' over our 1NT overcall: competitive support
pub const TRANSFER_OVERCALL: &str = "transfer (overcall)";
/// The node 'transfer' over our own notrump rebid (2♣-2♦-2NT, the multi's 2NT): continuation
pub const TRANSFER_REBID: &str = "transfer (rebid)";
/// The node 'transfer completion' over our 1NT overcall: messy
pub const TRANSFER_COMPLETION_OVERCALL: &str = "transfer completion (overcall)";

/// Partner's latest bid came from one of these notrump nodes
fn over(notrumps: &[&str]) -> Available {
    Available::Any(notrumps.iter().map(|node| last_bid_was(Who::Partner, node)).collect())
}

/// A 4-card or longer major
#[must_use]
pub fn four_card_major() -> Pred {
    any(vec![at_least(Suit::Hearts, 4), at_least(Suit::Spades, 4)])
}

/// Stayman over one notrump: the cheapest clubs, asking opener for a 4-card major
///
/// What responder needs is the system's: [`four_card_major`], say, with a
/// range for each notrump.  Each notrump's Stayman is its own node, named by
/// `name`; opener's replies follow any of them.
#[must_use]
pub fn stayman(name: &str, notrump: &str, when: Pred) -> FixedNode {
    GenericNode::new(name)
        .notes("Clubs at the cheapest level asks opener for a 4-card major.")
        .available(over(&[notrump]))
        .bid_cheapest(Strain::Clubs)
        .when(when)
        .forcing(Forcing::OneRound)
        .artificial()
}

fn stayman_reply(stayman: &[&str], name: &str, strain: Strain, when: Pred) -> FixedNode {
    GenericNode::new(name)
        .available(over(stayman))
        .bid_cheapest(strain)
        .when(when)
}

/// Opener's replies to any of these Stayman nodes
#[must_use]
pub fn stayman_replies(stayman: &[&str]) -> Vec<FixedNode> {
    vec![
        stayman_reply(stayman, STAYMAN_NO_MAJOR, Strain::Diamonds, not(four_card_major()))
            .notes("No 4-card major.")
            .artificial(),
        stayman_reply(stayman, STAYMAN_HEARTS, Strain::Hearts, at_least(Suit::Hearts, 4)).notes("4+ hearts."),
        stayman_reply(
            stayman,
            STAYMAN_SPADES,
            Strain::Spades,
            all(vec![at_least(Suit::Spades, 4), not(at_least(Suit::Hearts, 4))]),
        )
        .notes("4+ spades, and not 4 hearts."),
    ]
}

/// A transfer: the cheapest bid in the suit below a 5+ card major
#[must_use]
pub fn transfer(notrumps: &[&str]) -> SuitedNode {
    GenericNode::new(TRANSFER)
        .notes("5+ cards in a major: bid the suit below it, at the cheapest level.")
        .available(over(notrumps))
        .for_each_suit(SuitRole::Major)
        .bid_cheapest(SUIT_BELOW)
        .when(|suit| at_least(suit, 5))
        .discriminate_suits(longest_then_higher())
        .forcing(Forcing::OneRound)
        .artificial()
}

/// Completing a transfer: the cheapest bid in the suit above partner's
#[must_use]
pub fn complete_transfer() -> SuitedNode {
    GenericNode::new(TRANSFER_COMPLETION)
        .notes("Bid the suit above partner's transfer.")
        .available(last_bid_was(Who::Partner, TRANSFER))
        .for_each_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT_ABOVE)
        .when(|_| always())
}

/// Stayman and transfers after notrump openings, with opener's answers
///
/// Each entry names a notrump node, its Stayman node, and what Stayman needs
/// there.  Transfers are the same over every notrump.
#[must_use]
pub fn after(notrumps: &[(&str, &str, Pred, Stage)]) -> Authored {
    let openings: Vec<&str> = notrumps.iter().map(|(notrump, _, _, _)| *notrump).collect();
    let staymans: Vec<&str> = notrumps.iter().map(|(_, name, _, _)| *name).collect();
    let mut nodes: Vec<GenericNode> = notrumps
        .iter()
        .map(|(notrump, name, when, stage)| stayman(name, notrump, when.clone()).stage(*stage).into())
        .collect();
    // Over an opening, a rebid (system on), and our 1NT overcall.
    nodes.extend(GenericNode::from(transfer(&openings)).per_stage(&[
        (Stage::Responding, TRANSFER),
        (Stage::Continuation, TRANSFER_REBID),
        (Stage::CompetitiveSupport, TRANSFER_OVERCALL),
    ]));
    nodes.extend(
        GenericNode::from(complete_transfer())
            .per_stage(&[(Stage::Continuation, TRANSFER_COMPLETION), (Stage::Messy, TRANSFER_COMPLETION_OVERCALL)]),
    );
    let overcall = [STAYMAN_NO_MAJOR_OVERCALL, STAYMAN_HEARTS_OVERCALL, STAYMAN_SPADES_OVERCALL];
    for (reply, overcall) in stayman_replies(&staymans).into_iter().zip(overcall) {
        let reply = GenericNode::from(reply);
        let name = reply.name.clone();
        nodes.extend(reply.per_stage(&[(Stage::Continuation, &name), (Stage::Messy, overcall)]));
    }
    Authored::new(nodes, Vec::new())
}
