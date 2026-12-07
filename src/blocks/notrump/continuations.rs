//! Responding to Leo's 1NT (15-17) and 2NT (20-21): the ranges and
//! continuations around the Stayman and transfer conventions.
//!
//! Over 1NT, responder invites with 8-9 and bids game with 10+; opener
//! declines with 15 and accepts with 16-17.
//!
//! - Stayman: 8+ with a 4-card major, or 8-9 without one.  Over 2♥: 3♥
//!   invites with hearts, 2NT invites with spades, 2♠ invites with neither;
//!   10+ bids 4♥ with hearts, else 3NT, which opener with spades corrects to
//!   4♠.  Over 2♠: 3♠ invites with spades, 2NT without; 10+ bids 4♠ or 3NT.
//!   Over 2♦: 2NT invites, 3NT with 10+.
//! - Transfers, with 5+: then 2NT invites with five, 3M with six, 3NT is game
//!   with five, 4M with six.  Opener super accepts with 17 and four trumps,
//!   jumping to 3M, and responder with 8+ bids game.
//! - 3NT directly: 10+ without a major to look for.
//!
//! Over 2NT, Stayman (4+) and transfers lead to game: responder bids 4M with
//! a fit, else 3NT.

use crate::system::available::after;
use crate::abstractions::vocabulary::{at_least, exactly, hcp};
use crate::constraint::{Pred, all, any, not};
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SUIT_ABOVE, SuitRole, SuitedNode};
use crate::system::available::{Available, opening_was};
use crate::system::goal::Goal;
use crate::system::view::Role;
use super::stayman_transfers::four_card_major;
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::openings::{ONE_NOTRUMP, TWO_NOTRUMP};
use crate::blocks::competitive::overcalls::NOTRUMP_OVERCALL;
use crate::blocks::weak_twos::openings::MULTI_STRONG_REBID;
use crate::blocks::notrump::stayman_transfers::{TRANSFER, TRANSFER_COMPLETION};

const MAJOR: Goal = Goal::MajorGame;
const NOTRUMP: Goal = Goal::NotrumpGame;

/// 8-9: invites opposite 15-17
fn invite() -> Pred {
    hcp(8..=9)
}

/// 15: declines an invitation
fn decline() -> Pred {
    hcp(..=15)
}

/// What Stayman needs over each notrump: the entries for [`stayman_transfers::after`](super::stayman_transfers::after)
#[must_use]
pub fn stayman() -> Vec<(&'static str, &'static str, Pred)> {
    vec![
        (ONE_NOTRUMP, "Stayman", all(vec![hcp(8..), any(vec![four_card_major(), invite()])])),
        (TWO_NOTRUMP, "2NT Stayman", all(vec![hcp(4..), four_card_major()])),
        // The multi's strong arm, 22-23 balanced (2♦-P-2♥-P-2NT): system on.
        (MULTI_STRONG_REBID, "multi 2NT Stayman", all(vec![hcp(2..), four_card_major()])),
        // System on over a 1NT overcall: the same Stayman, with Leo's
        // continuations still to come (they follow the 1NT opening only).
        (NOTRUMP_OVERCALL, "Stayman over 1NT overcall", all(vec![hcp(8..), any(vec![four_card_major(), invite()])])),
    ]
}

fn over_one(me: Role, nodes: &[&str]) -> Available {
    after(me, nodes).and(opening_was(ONE_NOTRUMP))
}

// ---------------------------------------------------------------------------
// 1NT: 3NT directly

// ---------------------------------------------------------------------------
// 1NT-2♣-2♥

fn after_hearts() -> Available {
    over_one(Role::Responder, &["Stayman: hearts"])
}

/// 3♥: invites with four hearts
#[must_use]
pub fn hearts_raise_invite() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥: 3♥")
        .notes("8-9 HCP with four hearts: invites.")
        .available(after_hearts())
        .bid(3, Strain::Hearts)
        .when(all(vec![invite(), at_least(Suit::Hearts, 4)]))
        .invites(MAJOR)
}

/// 2NT: invites with four spades
#[must_use]
pub fn hearts_spades_invite() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥: 2NT")
        .notes("8-9 HCP with four spades and not four hearts: invites. Opener picks 4♠, 3NT, 3♠ or pass.")
        .available(after_hearts())
        .bid(2, Strain::Notrump)
        .when(all(vec![invite(), at_least(Suit::Spades, 4), not(at_least(Suit::Hearts, 4))]))
        .invites(MAJOR)
        .artificial()
}

/// 2♠: invites with neither major
#[must_use]
pub fn hearts_no_major_invite() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥: 2♠")
        .notes("8-9 HCP with no 4-card major: invites. Opener bids 3NT or 2NT.")
        .available(after_hearts())
        .bid(2, Strain::Spades)
        .when(all(vec![invite(), not(four_card_major())]))
        .invites(NOTRUMP)
        .artificial()
}

fn after_spades_invite() -> Available {
    over_one(Role::Opener, &["1NT-2♣-2♥: 2NT"])
}

/// Over 2NT (spades): 3♠ with four spades and 15, to play
#[must_use]
pub fn decline_in_spades() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥-2NT: 3♠")
        .notes("15 HCP with four spades: declines, in the fit. Without four spades, pass.")
        .available(after_spades_invite())
        .bid(3, Strain::Spades)
        .when(all(vec![decline(), at_least(Suit::Spades, 4)]))
        .declines(MAJOR)
}

/// Over 2♠ (no major): 2NT with 15
#[must_use]
pub fn decline_no_major() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥-2♠: 2NT")
        .notes("15 HCP: declines.")
        .available(over_one(Role::Opener, &["1NT-2♣-2♥: 2♠"]))
        .bid(2, Strain::Notrump)
        .when(decline())
        .declines(NOTRUMP)
}

// ---------------------------------------------------------------------------
// 1NT-2♣-2♠ and 1NT-2♣-2♦

fn after_spades() -> Available {
    over_one(Role::Responder, &["Stayman: spades"])
}

/// 3♠: invites with four spades
#[must_use]
pub fn spades_raise_invite() -> FixedNode {
    GenericNode::new("1NT-2♣-2♠: 3♠")
        .notes("8-9 HCP with four spades: invites.")
        .available(after_spades())
        .bid(3, Strain::Spades)
        .when(all(vec![invite(), at_least(Suit::Spades, 4)]))
        .invites(MAJOR)
}

const NO_FIT_YET: [&str; 2] = ["Stayman: spades", "Stayman: no major"];

/// 2♥ or 2♠ over 2♦: invites with four in the other major
///
/// 2♥ shows spades and 2♠ hearts, so opener, who has neither, bids notrump.
fn diamonds_major_invite(name: &str, strain: Strain, major: Suit) -> FixedNode {
    GenericNode::new(name)
        .notes(format!("8-9 HCP with four {major}: invites. Opener bids 3NT with 16-17, 2NT with 15."))
        .available(over_one(Role::Responder, &["Stayman: no major"]))
        .bid(2, strain)
        .when(all(vec![invite(), at_least(major, 4)]))
        .invites(NOTRUMP)
        .artificial()
}

/// 1NT-2♣-2♦-2♥: invites with spades
#[must_use]
pub fn diamonds_spades_invite() -> FixedNode {
    diamonds_major_invite("1NT-2♣-2♦: 2♥", Strain::Hearts, Suit::Spades)
}

/// 1NT-2♣-2♦-2♠: invites with hearts
#[must_use]
pub fn diamonds_hearts_invite() -> FixedNode {
    diamonds_major_invite("1NT-2♣-2♦: 2♠", Strain::Spades, Suit::Hearts)
}

const DIAMONDS_MAJOR_INVITES: [&str; 2] = ["1NT-2♣-2♦: 2♥", "1NT-2♣-2♦: 2♠"];

/// Over 2♥ or 2♠ after 2♦: 2NT with 15
#[must_use]
pub fn decline_diamonds_major() -> FixedNode {
    GenericNode::new("1NT-2♣-2♦-2M: 2NT")
        .notes("15 HCP: declines.")
        .available(over_one(Role::Opener, &DIAMONDS_MAJOR_INVITES))
        .bid(2, Strain::Notrump)
        .when(decline())
        .declines(NOTRUMP)
}

/// 2NT over 2♠ or 2♦: invites without a fit found
#[must_use]
pub fn stayman_notrump_invite() -> FixedNode {
    GenericNode::new("1NT-2♣: 2NT")
        .notes("8-9 HCP without a fit in opener's major (over 2♦, without a major): invites. Opener bids 3NT with 16-17.")
        .available(over_one(Role::Responder, &NO_FIT_YET))
        .bid(2, Strain::Notrump)
        .when(invite())
        .invites(NOTRUMP)
}

// ---------------------------------------------------------------------------
// Transfers over 1NT

/// The super accept: a jump in partner's major, 17 with four of it
#[must_use]
pub fn super_accept() -> SuitedNode {
    GenericNode::new("transfer super accept")
        .notes("17 HCP with four cards in partner's major: completes the transfer a level higher.")
        .available(over_one(Role::Opener, &[TRANSFER]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid_jump(1, SUIT_ABOVE)
        .when(|suit| {
            let major = if suit == Suit::Diamonds { Suit::Hearts } else { Suit::Spades };
            all(vec![hcp(17..), at_least(major, 4)])
        })
}

fn after_completion() -> Available {
    over_one(Role::Responder, &[TRANSFER_COMPLETION])
}

fn transfer_continuation(name: &str, notes: &str, level: u8, strain: Option<Strain>, when: fn(Suit) -> Pred) -> SuitedNode {
    let node = GenericNode::new(name).notes(notes).available(after_completion()).for_each_suit(SuitRole::PartnerLast);
    match strain {
        Some(strain) => node.bid(level, strain),
        None => node.bid(level, SUIT),
    }
    .when(when)
}

/// 2NT: five cards, 8-9, inviting
#[must_use]
pub fn transfer_notrump_invite() -> SuitedNode {
    transfer_continuation(
        "transfer: 2NT",
        "8-9 HCP with five cards: invites. Opener picks 4M, 3NT, 3M or pass.",
        2,
        Some(Strain::Notrump),
        |suit| all(vec![invite(), exactly(suit, 5)]),
    )
    .invites(MAJOR)
}

/// 3M: six cards, 8-9, inviting
#[must_use]
pub fn transfer_raise_invite() -> SuitedNode {
    transfer_continuation("transfer: 3M", "8-9 HCP with six or more: invites.", 3, None, |suit| {
        all(vec![invite(), at_least(suit, 6)])
    })
    .invites(MAJOR)
}

/// Over 2NT, 3M, or 3NT: 4M with a fit and enough
fn opener_after_transfer(name: &str, notes: &str, nodes: &[&str], level: u8, strain: Option<Strain>, when: fn(Suit) -> Pred) -> SuitedNode {
    let node = GenericNode::new(name)
        .notes(notes)
        .available(over_one(Role::Opener, nodes))
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major);
    match strain {
        Some(strain) => node.bid(level, strain),
        None => node.bid(level, SUIT),
    }
    .when(when)
}

/// Over the transfer's 2NT: 3M with three and 15
#[must_use]
pub fn transfer_invite_decline() -> SuitedNode {
    opener_after_transfer("transfer 2NT: 3M", "15 HCP with three: declines, in the fit. With two, pass.", &["transfer: 2NT"], 3, None, |suit| {
        all(vec![decline(), at_least(suit, 3)])
    })
    .declines(MAJOR)
}

// ---------------------------------------------------------------------------
// 2NT: everything is game

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        hearts_raise_invite().into(),
        hearts_spades_invite().into(),
        hearts_no_major_invite().into(),
        decline_in_spades().into(),
        decline_no_major().into(),
        spades_raise_invite().into(),
        stayman_notrump_invite().into(),
        diamonds_spades_invite().into(),
        diamonds_hearts_invite().into(),
        decline_diamonds_major().into(),
        super_accept().into(),
        transfer_notrump_invite().into(),
        transfer_raise_invite().into(),
        transfer_invite_decline().into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        // 5+ in a major transfers, even with a 4-card major too.
        Discriminator::prefer("a five-card major transfers", &[TRANSFER], &["Stayman", "2NT Stayman", "multi 2NT Stayman", "Stayman over 1NT overcall", "1NT: 3NT", "2NT: 3NT"]),
        Discriminator::prefer("super accept before completing", &["transfer super accept"], &[TRANSFER_COMPLETION]),
        Discriminator::prefer("1NT-2♣-2♦: with both majors, spades", &["1NT-2♣-2♦: 2♥"], &["1NT-2♣-2♦: 2♠"]),
        Discriminator::prefer("1NT-2♣-2♦: a major before 2NT", &DIAMONDS_MAJOR_INVITES, &["1NT-2♣: 2NT"]),
        Discriminator::prefer("1NT-2♣-2♠: the fit before notrump", &["1NT-2♣-2♠: 3♠", "1NT-2♣-2♠: 4♠"], &["1NT-2♣: 2NT", "1NT-2♣: 3NT"]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(), discriminators())
}
