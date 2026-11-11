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

use super::major_games::after;
use crate::abstractions::knowledge::fit;
use crate::abstractions::vocabulary::{at_least, exactly, hcp};
use crate::constraint::{Pred, all, always, any, not};
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SUIT_ABOVE, SuitRole, SuitedNode};
use crate::system::available::{Available, last_bid_was, opening_was};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use crate::systems::conventions::notrump::four_card_major;
use contract_bridge::{Strain, Suit};

const MAJOR: Goal = Goal::MajorGame;
const NOTRUMP: Goal = Goal::NotrumpGame;

/// 8-9: invites opposite 15-17
fn invite() -> Pred {
    hcp(8..=9)
}

/// 10+: game opposite 15-17
fn game() -> Pred {
    hcp(10..)
}

/// 16-17: accepts an invitation
fn accept() -> Pred {
    hcp(16..)
}

/// 15: declines an invitation
fn decline() -> Pred {
    hcp(..=15)
}

/// What Stayman needs over each notrump: the entries for [`notrump::after`](crate::systems::conventions::notrump::after)
#[must_use]
pub fn stayman() -> Vec<(&'static str, &'static str, Pred)> {
    vec![
        ("1NT opening", "Stayman", all(vec![hcp(8..), any(vec![four_card_major(), invite()])])),
        ("2NT opening", "2NT Stayman", all(vec![hcp(4..), four_card_major()])),
    ]
}

fn over_one(me: Role, nodes: &[&str]) -> Available {
    after(me, nodes).and(opening_was("1NT opening"))
}

fn over_two(me: Role, nodes: &[&str]) -> Available {
    after(me, nodes).and(opening_was("2NT opening"))
}

// ---------------------------------------------------------------------------
// 1NT: 3NT directly

/// 3NT over 1NT: 10+ without a major to look for
#[must_use]
pub fn notrump_game() -> FixedNode {
    GenericNode::new("1NT: 3NT")
        .notes("10+ HCP without a 4-card major.")
        .available(after(Role::Responder, &["1NT opening"]))
        .bid(3, Strain::Notrump)
        .when(all(vec![game(), not(four_card_major())]))
        .to_play(NOTRUMP)
}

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

/// 4♥: 10+ with hearts
#[must_use]
pub fn hearts_game() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥: 4♥")
        .notes("10+ HCP with four hearts.")
        .available(after_hearts())
        .bid(4, Strain::Hearts)
        .when(all(vec![game(), at_least(Suit::Hearts, 4)]))
        .to_play(MAJOR)
}

/// 3NT: 10+ without hearts, so with spades
#[must_use]
pub fn hearts_notrump_game() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥: 3NT")
        .notes("10+ HCP without four hearts: so four spades. Opener with four spades corrects to 4♠.")
        .available(after_hearts())
        .bid(3, Strain::Notrump)
        .when(all(vec![game(), not(at_least(Suit::Hearts, 4))]))
}

/// Over 3♥: 4♥ with 16-17
#[must_use]
pub fn accept_hearts() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥-3♥: 4♥")
        .notes("16-17 HCP: accepts.")
        .available(over_one(Role::Opener, &["1NT-2♣-2♥: 3♥"]))
        .bid(4, Strain::Hearts)
        .when(accept())
        .accepts(MAJOR)
}

fn after_spades_invite() -> Available {
    over_one(Role::Opener, &["1NT-2♣-2♥: 2NT"])
}

/// Over 2NT (spades): 4♠ with four spades and 16-17
#[must_use]
pub fn accept_spades_in_spades() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥-2NT: 4♠")
        .notes("16-17 HCP with four spades.")
        .available(after_spades_invite())
        .bid(4, Strain::Spades)
        .when(all(vec![accept(), at_least(Suit::Spades, 4)]))
        .accepts(MAJOR)
}

/// Over 2NT (spades): 3NT without four spades, 16-17
#[must_use]
pub fn accept_spades_in_notrump() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥-2NT: 3NT")
        .notes("16-17 HCP without four spades.")
        .available(after_spades_invite())
        .bid(3, Strain::Notrump)
        .when(all(vec![accept(), not(at_least(Suit::Spades, 4))]))
        .accepts(NOTRUMP)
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

/// Over 2♠ (no major): 3NT with 16-17
#[must_use]
pub fn accept_no_major() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥-2♠: 3NT")
        .notes("16-17 HCP: accepts.")
        .available(over_one(Role::Opener, &["1NT-2♣-2♥: 2♠"]))
        .bid(3, Strain::Notrump)
        .when(accept())
        .accepts(NOTRUMP)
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

/// Over 3NT after 2♥: 4♠ with spades too, since 3NT shows them
#[must_use]
pub fn correct_to_spades() -> FixedNode {
    GenericNode::new("1NT-2♣-2♥-3NT: 4♠")
        .notes("Four spades as well: responder's 3NT shows four.")
        .available(over_one(Role::Opener, &["1NT-2♣-2♥: 3NT"]))
        .bid(4, Strain::Spades)
        .when(at_least(Suit::Spades, 4))
        .to_play(MAJOR)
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

/// 4♠: 10+ with spades
#[must_use]
pub fn spades_game() -> FixedNode {
    GenericNode::new("1NT-2♣-2♠: 4♠")
        .notes("10+ HCP with four spades.")
        .available(after_spades())
        .bid(4, Strain::Spades)
        .when(all(vec![game(), at_least(Suit::Spades, 4)]))
        .to_play(MAJOR)
}

/// Over 3♠: 4♠ with 16-17
#[must_use]
pub fn accept_spades() -> FixedNode {
    GenericNode::new("1NT-2♣-2♠-3♠: 4♠")
        .notes("16-17 HCP: accepts.")
        .available(over_one(Role::Opener, &["1NT-2♣-2♠: 3♠"]))
        .bid(4, Strain::Spades)
        .when(accept())
        .accepts(MAJOR)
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

/// Over 2♥ or 2♠ after 2♦: 3NT with 16-17
#[must_use]
pub fn accept_diamonds_major() -> FixedNode {
    GenericNode::new("1NT-2♣-2♦-2M: 3NT")
        .notes("16-17 HCP: accepts.")
        .available(over_one(Role::Opener, &DIAMONDS_MAJOR_INVITES))
        .bid(3, Strain::Notrump)
        .when(accept())
        .accepts(NOTRUMP)
}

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

/// 3NT over 2♠ or 2♦: 10+ without a fit found
#[must_use]
pub fn stayman_notrump_game() -> FixedNode {
    GenericNode::new("1NT-2♣: 3NT")
        .notes("10+ HCP without a fit in opener's major.")
        .available(over_one(Role::Responder, &NO_FIT_YET))
        .bid(3, Strain::Notrump)
        .when(game())
        .to_play(NOTRUMP)
}

/// Over 2NT: 3NT with 16-17
#[must_use]
pub fn accept_notrump() -> FixedNode {
    GenericNode::new("1NT-2♣-2NT: 3NT")
        .notes("16-17 HCP: accepts.")
        .available(over_one(Role::Opener, &["1NT-2♣: 2NT"]))
        .bid(3, Strain::Notrump)
        .when(accept())
        .accepts(NOTRUMP)
}

// ---------------------------------------------------------------------------
// Transfers over 1NT

/// The super accept: a jump in partner's major, 17 with four of it
#[must_use]
pub fn super_accept() -> SuitedNode {
    GenericNode::new("transfer super accept")
        .notes("17 HCP with four cards in partner's major: completes the transfer a level higher.")
        .available(over_one(Role::Opener, &["transfer"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid_jump(1, SUIT_ABOVE)
        .when(|suit| {
            let major = if suit == Suit::Diamonds { Suit::Hearts } else { Suit::Spades };
            all(vec![hcp(17..), at_least(major, 4)])
        })
}

/// Over the super accept: game with 8+
#[must_use]
pub fn super_accept_game() -> SuitedNode {
    GenericNode::new("super accept: game")
        .notes("8+ HCP: game, where otherwise responder would invite.")
        .available(over_one(Role::Responder, &["transfer super accept"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when(|_| hcp(8..))
        .to_play(MAJOR)
}

fn after_completion() -> Available {
    over_one(Role::Responder, &["transfer completion"])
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

/// 3NT: five cards, 10+
#[must_use]
pub fn transfer_notrump_game() -> SuitedNode {
    transfer_continuation(
        "transfer: 3NT",
        "10+ HCP with five cards: opener picks 4M with three, or passes.",
        3,
        Some(Strain::Notrump),
        |suit| all(vec![game(), exactly(suit, 5)]),
    )
}

/// 4M: six cards, 10+
#[must_use]
pub fn transfer_game() -> SuitedNode {
    transfer_continuation("transfer: 4M", "10+ HCP with six or more.", 4, None, |suit| {
        all(vec![game(), at_least(suit, 6)])
    })
    .to_play(MAJOR)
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

/// Over the transfer's 2NT: 4M with three and 16-17
#[must_use]
pub fn transfer_invite_game() -> SuitedNode {
    opener_after_transfer("transfer 2NT: 4M", "16-17 HCP with three.", &["transfer: 2NT"], 4, None, |suit| {
        all(vec![accept(), at_least(suit, 3)])
    })
    .accepts(MAJOR)
}

/// Over the transfer's 2NT: 3NT with two and 16-17
#[must_use]
pub fn transfer_invite_notrump() -> SuitedNode {
    opener_after_transfer("transfer 2NT: 3NT", "16-17 HCP with two.", &["transfer: 2NT"], 3, Some(Strain::Notrump), |suit| {
        all(vec![accept(), not(at_least(suit, 3))])
    })
    .accepts(NOTRUMP)
}

/// Over the transfer's 2NT: 3M with three and 15
#[must_use]
pub fn transfer_invite_decline() -> SuitedNode {
    opener_after_transfer("transfer 2NT: 3M", "15 HCP with three: declines, in the fit. With two, pass.", &["transfer: 2NT"], 3, None, |suit| {
        all(vec![decline(), at_least(suit, 3)])
    })
    .declines(MAJOR)
}

/// Over the transfer's 3M: 4M with 16-17
#[must_use]
pub fn transfer_raise_accept() -> SuitedNode {
    opener_after_transfer("transfer 3M: 4M", "16-17 HCP: accepts.", &["transfer: 3M"], 4, None, |_| accept()).accepts(MAJOR)
}

/// Over the transfer's 3NT: 4M with three
#[must_use]
pub fn transfer_notrump_correct() -> SuitedNode {
    opener_after_transfer("transfer 3NT: 4M", "Three cards in partner's major: the fit.", &["transfer: 3NT"], 4, None, |suit| {
        at_least(suit, 3)
    })
    .to_play(MAJOR)
}

// ---------------------------------------------------------------------------
// 2NT: everything is game

const TWO_NOTRUMP_ANSWERS: [&str; 3] = ["Stayman: hearts", "Stayman: spades", "Stayman: no major"];

/// Over 2NT-3♣ and a reply: 4M with a fit
#[must_use]
pub fn two_notrump_stayman_game() -> SuitedNode {
    GenericNode::new("2NT Stayman: game in the fit")
        .notes("A fit in opener's major: game.")
        .available(over_two(Role::Responder, &TWO_NOTRUMP_ANSWERS))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        .to_play(MAJOR)
}

/// Over 2NT-3♣ and a reply: 3NT without a fit
#[must_use]
pub fn two_notrump_stayman_notrump() -> FixedNode {
    GenericNode::new("2NT Stayman: 3NT")
        .notes("No fit: 3NT. After 3♥, it shows spades, so opener with spades corrects.")
        .available(over_two(Role::Responder, &TWO_NOTRUMP_ANSWERS))
        .bid(3, Strain::Notrump)
        .when(always())
}

/// Over 2NT-3♣-3♥-3NT: 4♠ with spades too
#[must_use]
pub fn two_notrump_correct_to_spades() -> FixedNode {
    GenericNode::new("2NT Stayman: 4♠")
        .notes("Four spades as well: responder's 3NT shows four.")
        .available(over_two(Role::Opener, &["2NT Stayman: 3NT"]).and(last_bid_was(Who::Me, "Stayman: hearts")))
        .bid(4, Strain::Spades)
        .when(at_least(Suit::Spades, 4))
        .to_play(MAJOR)
}

/// Over a 2NT transfer completion: 4M with six, 4+
#[must_use]
pub fn two_notrump_transfer_game() -> SuitedNode {
    GenericNode::new("2NT transfer: 4M")
        .notes("4+ HCP with six or more: game.")
        .available(over_two(Role::Responder, &["transfer completion"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when(|suit| all(vec![hcp(4..), at_least(suit, 6)]))
        .to_play(MAJOR)
}

/// Over a 2NT transfer completion: 3NT with five, 4+
#[must_use]
pub fn two_notrump_transfer_notrump() -> SuitedNode {
    GenericNode::new("2NT transfer: 3NT")
        .notes("4+ HCP with five: opener picks 4M with three, or passes.")
        .available(over_two(Role::Responder, &["transfer completion"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(3, Strain::Notrump)
        .when(|suit| all(vec![hcp(4..), exactly(suit, 5)]))
}

/// Over 2NT-transfer-3NT: 4M with three
#[must_use]
pub fn two_notrump_transfer_correct() -> SuitedNode {
    GenericNode::new("2NT transfer 3NT: 4M")
        .notes("Three cards in partner's major: the fit.")
        .available(over_two(Role::Opener, &["2NT transfer: 3NT"]))
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| at_least(suit, 3))
        .to_play(MAJOR)
}

/// 3NT over 2NT: 4+ without a major to look for
#[must_use]
pub fn two_notrump_game() -> FixedNode {
    GenericNode::new("2NT: 3NT")
        .notes("4+ HCP without a 4-card major.")
        .available(after(Role::Responder, &["2NT opening"]))
        .bid(3, Strain::Notrump)
        .when(all(vec![hcp(4..), not(four_card_major())]))
        .to_play(NOTRUMP)
}

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        notrump_game().into(),
        hearts_raise_invite().into(),
        hearts_spades_invite().into(),
        hearts_no_major_invite().into(),
        hearts_game().into(),
        hearts_notrump_game().into(),
        accept_hearts().into(),
        accept_spades_in_spades().into(),
        accept_spades_in_notrump().into(),
        decline_in_spades().into(),
        accept_no_major().into(),
        decline_no_major().into(),
        correct_to_spades().into(),
        spades_raise_invite().into(),
        spades_game().into(),
        accept_spades().into(),
        stayman_notrump_invite().into(),
        stayman_notrump_game().into(),
        accept_notrump().into(),
        diamonds_spades_invite().into(),
        diamonds_hearts_invite().into(),
        accept_diamonds_major().into(),
        decline_diamonds_major().into(),
        super_accept().into(),
        super_accept_game().into(),
        transfer_notrump_invite().into(),
        transfer_raise_invite().into(),
        transfer_notrump_game().into(),
        transfer_game().into(),
        transfer_invite_game().into(),
        transfer_invite_notrump().into(),
        transfer_invite_decline().into(),
        transfer_raise_accept().into(),
        transfer_notrump_correct().into(),
        two_notrump_stayman_game().into(),
        two_notrump_stayman_notrump().into(),
        two_notrump_correct_to_spades().into(),
        two_notrump_transfer_game().into(),
        two_notrump_transfer_notrump().into(),
        two_notrump_transfer_correct().into(),
        two_notrump_game().into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        // 5+ in a major transfers, even with a 4-card major too.
        Discriminator::prefer("a five-card major transfers", &["transfer"], &["Stayman", "2NT Stayman", "1NT: 3NT", "2NT: 3NT"]),
        Discriminator::prefer("super accept before completing", &["transfer super accept"], &["transfer completion"]),
        Discriminator::prefer("2NT Stayman: the fit before 3NT", &["2NT Stayman: game in the fit"], &["2NT Stayman: 3NT"]),
        Discriminator::prefer("1NT-2♣-2♦: with both majors, spades", &["1NT-2♣-2♦: 2♥"], &["1NT-2♣-2♦: 2♠"]),
        Discriminator::prefer("1NT-2♣-2♦: a major before 2NT", &DIAMONDS_MAJOR_INVITES, &["1NT-2♣: 2NT"]),
        Discriminator::prefer("1NT-2♣-2♠: the fit before notrump", &["1NT-2♣-2♠: 3♠", "1NT-2♣-2♠: 4♠"], &["1NT-2♣: 2NT", "1NT-2♣: 3NT"]),
    ]
}
