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
use crate::abstractions::vocabulary::{Points, at_least, exactly};
use crate::constraint::{Pred, all, any, not};
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SUIT_ABOVE, SuitRole, SuitedNode};
use crate::system::available::{Available, opening_was};
use crate::system::goal::Goal;
use crate::system::view::{Role, Stage};
use super::stayman_transfers::four_card_major;
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::openings::{ONE_NOTRUMP, TWO_NOTRUMP};
use crate::blocks::competitive::overcalls::NOTRUMP_OVERCALL;
use crate::blocks::weak_twos::openings::MULTI_STRONG_REBID;
use crate::blocks::constructive::strong_two_clubs::OPENER_NOTRUMP;
use crate::blocks::notrump::stayman_transfers::{TRANSFER, TRANSFER_COMPLETION};
use crate::blocks::notrump::stayman_transfers::STAYMAN_HEARTS;
use crate::blocks::notrump::stayman_transfers::STAYMAN_NO_MAJOR;
use crate::blocks::notrump::stayman_transfers::STAYMAN_SPADES;

/// The node '1NT-2♣-2♦: 2♥'
pub const ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_HEARTS: &str = "1NT-2♣-2♦: 2♥";
/// The node '1NT-2♣-2♦: 2♠'
pub const ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_SPADES: &str = "1NT-2♣-2♦: 2♠";
/// The node 'transfer: 2NT'
pub const TRANSFER_TWO_NT: &str = "transfer: 2NT";
/// The node 'transfer: 3M'
pub const TRANSFER_THREE_M: &str = "transfer: 3M";
/// The node 'transfer 2NT: 3M'
pub const TRANSFER_TWO_NT_THREE_M: &str = "transfer 2NT: 3M";
/// The node 'Stayman'
pub const STAYMAN: &str = "Stayman";
/// The node '2NT Stayman'
pub const TWO_NT_STAYMAN: &str = "2NT Stayman";
/// The node 'multi 2NT Stayman'
pub const MULTI_TWO_NT_STAYMAN: &str = "multi 2NT Stayman";
/// The node '2♣ 2NT Stayman'
pub const TWO_CLUBS_TWO_NT_STAYMAN: &str = "2♣ 2NT Stayman";
/// The node 'Stayman over 1NT overcall'
pub const STAYMAN_OVER_ONE_NT_OVERCALL: &str = "Stayman over 1NT overcall";

/// The node '1NT-2♣-2♥: 3♥'
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_THREE_HEARTS: &str = "1NT-2♣-2♥: 3♥";
/// The node '1NT-2♣-2♥: 2NT'
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT: &str = "1NT-2♣-2♥: 2NT";
/// The node '1NT-2♣-2♥: 2♠'
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES: &str = "1NT-2♣-2♥: 2♠";
/// The node '1NT-2♣-2♥-2NT: 3♠'
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT_THREE_SPADES: &str = "1NT-2♣-2♥-2NT: 3♠";
/// The node '1NT-2♣-2♥-2♠: 2NT'
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES_TWO_NT: &str = "1NT-2♣-2♥-2♠: 2NT";
/// The node '1NT-2♣-2♠: 3♠'
pub const ONE_NT_TWO_CLUBS_TWO_SPADES_THREE_SPADES: &str = "1NT-2♣-2♠: 3♠";
/// The node '1NT-2♣-2♦-2M: 2NT'
pub const ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_M_TWO_NT: &str = "1NT-2♣-2♦-2M: 2NT";
/// The node '1NT-2♣: 2NT'
pub const ONE_NT_TWO_CLUBS_TWO_NT: &str = "1NT-2♣: 2NT";
/// The node 'transfer super accept'
pub const TRANSFER_SUPER_ACCEPT: &str = "transfer super accept";

/// The node '1NT-2♣-2♥: 3♥' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_THREE_HEARTS_OVERCALL: &str = "1NT-2♣-2♥: 3♥ (overcall)";
/// The node '1NT-2♣-2♥: 2NT' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT_OVERCALL: &str = "1NT-2♣-2♥: 2NT (overcall)";
/// The node '1NT-2♣-2♥: 2♠' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES_OVERCALL: &str = "1NT-2♣-2♥: 2♠ (overcall)";
/// The node '1NT-2♣-2♥-2NT: 3♠' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT_THREE_SPADES_OVERCALL: &str = "1NT-2♣-2♥-2NT: 3♠ (overcall)";
/// The node '1NT-2♣-2♥-2♠: 2NT' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES_TWO_NT_OVERCALL: &str = "1NT-2♣-2♥-2♠: 2NT (overcall)";
/// The node '1NT-2♣-2♠: 3♠' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_SPADES_THREE_SPADES_OVERCALL: &str = "1NT-2♣-2♠: 3♠ (overcall)";
/// The node '1NT-2♣: 2NT' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_NT_OVERCALL: &str = "1NT-2♣: 2NT (overcall)";
/// The node '1NT-2♣-2♦: 2♥' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_HEARTS_OVERCALL: &str = "1NT-2♣-2♦: 2♥ (overcall)";
/// The node '1NT-2♣-2♦: 2♠' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_SPADES_OVERCALL: &str = "1NT-2♣-2♦: 2♠ (overcall)";
/// The node '1NT-2♣-2♦-2M: 2NT' over our 1NT overcall
pub const ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_M_TWO_NT_OVERCALL: &str = "1NT-2♣-2♦-2M: 2NT (overcall)";
/// The node 'transfer super accept' over our 1NT overcall
pub const TRANSFER_SUPER_ACCEPT_OVERCALL: &str = "transfer super accept (overcall)";
/// The node 'transfer: 2NT' over our 1NT overcall
pub const TRANSFER_TWO_NT_OVERCALL: &str = "transfer: 2NT (overcall)";
/// The node 'transfer: 3M' over our 1NT overcall
pub const TRANSFER_THREE_M_OVERCALL: &str = "transfer: 3M (overcall)";
/// The node 'transfer 2NT: 3M' over our 1NT overcall
pub const TRANSFER_TWO_NT_THREE_M_OVERCALL: &str = "transfer 2NT: 3M (overcall)";

const MAJOR: Goal = Goal::MajorGame;
const NOTRUMP: Goal = Goal::NotrumpGame;

/// The notrump ranges the continuations answer: this block's parameters
///
/// Every other number follows from them and game at 25: over 1NT, responder
/// invites with what makes 24-25 opposite it, and opener declines with its
/// minimum; Stayman over each notrump starts where game is possible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// The 1NT opening (and overcall)
    pub one_notrump: Points,
    /// The 2NT opening
    pub two_notrump: Points,
    /// The multi's strong arm, rebidding 2NT
    pub strong: Points,
    /// The strong 2♣'s balanced arm, rebidding 2NT over 2♦
    pub strong_two_clubs: Points,
}

impl Default for Params {
    /// Leo's: 15-17, 20-21, 22-23, 24+
    fn default() -> Self {
        Self {
            one_notrump: Points::range(15, 17),
            two_notrump: Points::range(20, 21),
            strong: Points::range(22, 23),
            strong_two_clubs: Points::from(24),
        }
    }
}

/// Combined HCP for game
const GAME: u8 = 25;

impl Params {
    fn one(&self) -> (u8, u8) {
        (self.one_notrump.min, self.one_notrump.max.unwrap_or(self.one_notrump.min))
    }

    /// Inviting over 1NT: 8-9 opposite 15-17
    fn invite(&self) -> Points {
        let (min, max) = self.one();
        Points::range(GAME - max, GAME - min - 1)
    }

    /// Opener declining an invitation: 15, the minimum
    fn decline(&self) -> Points {
        Points::up_to(self.one().0)
    }

    /// Opener accepting: 16-17
    fn accept(&self) -> Points {
        let (min, max) = self.one();
        Points::range(min + 1, max)
    }

    /// The super accept's strength: 17, the maximum
    fn maximum(&self) -> Points {
        Points::from(self.one().1)
    }

    /// Stayman over a notrump of this range: from where game is possible
    fn stayman_from(range: Points) -> Points {
        Points::from(GAME.saturating_sub(range.max.unwrap_or(range.min)))
    }
}

/// What Stayman needs over each notrump: the entries for [`stayman_transfers::after`](super::stayman_transfers::after)
#[must_use]
pub fn stayman(params: &Params) -> Vec<(&'static str, &'static str, Pred, Stage)> {
    let invite = params.invite();
    let one = all(vec![Points::from(invite.min).hands(), any(vec![four_card_major(), invite.hands()])]);
    vec![
        (ONE_NOTRUMP, STAYMAN, one.clone(), Stage::Responding),
        (TWO_NOTRUMP, TWO_NT_STAYMAN, all(vec![Params::stayman_from(params.two_notrump).hands(), four_card_major()]), Stage::Responding),
        // The multi's strong arm, 22-23 balanced (2♦-P-2♥-P-2NT): system on.
        (MULTI_STRONG_REBID, MULTI_TWO_NT_STAYMAN, all(vec![Params::stayman_from(params.strong).hands(), four_card_major()]), Stage::Continuation),
        // 2♣-2♦-2NT, 24+ balanced: system on, as over a 2NT opening.
        (OPENER_NOTRUMP, TWO_CLUBS_TWO_NT_STAYMAN, all(vec![Params::stayman_from(params.strong_two_clubs).hands(), four_card_major()]), Stage::Continuation),
        // System on over a 1NT overcall: the same Stayman, with Leo's
        // continuations still to come (they follow the 1NT opening only).
        (NOTRUMP_OVERCALL, STAYMAN_OVER_ONE_NT_OVERCALL, one, Stage::CompetitiveSupport),
    ]
}

///
/// System on over our 1NT overcall too (agreed 2026-12-10): there opener is
/// the overcaller and responder the advancer.  TODO: the overcall's range
/// moves with the situation (weaker balancing), which these continuations
/// don't read yet.
fn over_one(me: Role, nodes: &[&str]) -> Available {
    let overcall = match me {
        Role::Opener => Role::Overcaller,
        Role::Responder => Role::Advancer,
        other => other,
    };
    after(me, nodes).and(opening_was(ONE_NOTRUMP)).or(after(overcall, nodes))
}

// ---------------------------------------------------------------------------
// 1NT: 3NT directly

// ---------------------------------------------------------------------------
// 1NT-2♣-2♥

fn after_hearts() -> Available {
    over_one(Role::Responder, &[STAYMAN_HEARTS])
}

/// 3♥: invites with four hearts
#[must_use]
pub fn hearts_raise_invite(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_HEARTS_THREE_HEARTS)
        .notes(format!("{} HCP with four hearts: invites.", params.invite()))
        .available(after_hearts())
        .bid(3, Strain::Hearts)
        .when(all(vec![params.invite().hands(), at_least(Suit::Hearts, 4)]))
        .invites(MAJOR)
}

/// 2NT: invites with four spades
#[must_use]
pub fn hearts_spades_invite(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT)
        .notes(format!("{} HCP with four spades and not four hearts: invites. Opener picks 4♠, 3NT, 3♠ or pass.", params.invite()))
        .available(after_hearts())
        .bid(2, Strain::Notrump)
        .when(all(vec![params.invite().hands(), at_least(Suit::Spades, 4), not(at_least(Suit::Hearts, 4))]))
        .invites(MAJOR)
        .artificial()
}

/// 2♠: invites with neither major
#[must_use]
pub fn hearts_no_major_invite(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES)
        .notes(format!("{} HCP with no 4-card major: invites. Opener bids 3NT or 2NT.", params.invite()))
        .available(after_hearts())
        .bid(2, Strain::Spades)
        .when(all(vec![params.invite().hands(), not(four_card_major())]))
        .invites(NOTRUMP)
        .artificial()
}

fn after_spades_invite() -> Available {
    over_one(Role::Opener, &[ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT])
}

/// Over 2NT (spades): 3♠ with four spades and 15, to play
#[must_use]
pub fn decline_in_spades(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT_THREE_SPADES)
        .notes(format!("{} HCP with four spades: declines, in the fit. Without four spades, pass.", params.one().0))
        .available(after_spades_invite())
        .bid(3, Strain::Spades)
        .when(all(vec![params.decline().hands(), at_least(Suit::Spades, 4)]))
        .declines(MAJOR)
}

/// Over 2♠ (no major): 2NT with 15
#[must_use]
pub fn decline_no_major(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES_TWO_NT)
        .notes(format!("{} HCP: declines.", params.one().0))
        .available(over_one(Role::Opener, &[ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES]))
        .bid(2, Strain::Notrump)
        .when(params.decline().hands())
        .declines(NOTRUMP)
}

// ---------------------------------------------------------------------------
// 1NT-2♣-2♠ and 1NT-2♣-2♦

fn after_spades() -> Available {
    over_one(Role::Responder, &[STAYMAN_SPADES])
}

/// 3♠: invites with four spades
#[must_use]
pub fn spades_raise_invite(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_SPADES_THREE_SPADES)
        .notes(format!("{} HCP with four spades: invites.", params.invite()))
        .available(after_spades())
        .bid(3, Strain::Spades)
        .when(all(vec![params.invite().hands(), at_least(Suit::Spades, 4)]))
        .invites(MAJOR)
}

const NO_FIT_YET: [&str; 2] = [STAYMAN_SPADES, STAYMAN_NO_MAJOR];

/// 2♥ or 2♠ over 2♦: invites with four in the other major
///
/// 2♥ shows spades and 2♠ hearts, so opener, who has neither, bids notrump.
fn diamonds_major_invite(params: &Params, name: &str, strain: Strain, major: Suit) -> FixedNode {
    GenericNode::new(name)
        .notes(format!(
            "{} HCP with four {major}: invites. Opener bids 3NT with {}, 2NT with {}.",
            params.invite(),
            params.accept(),
            params.one().0
        ))
        .available(over_one(Role::Responder, &[STAYMAN_NO_MAJOR]))
        .bid(2, strain)
        .when(all(vec![params.invite().hands(), at_least(major, 4)]))
        .invites(NOTRUMP)
        .artificial()
}

/// 1NT-2♣-2♦-2♥: invites with spades
#[must_use]
pub fn diamonds_spades_invite(params: &Params) -> FixedNode {
    diamonds_major_invite(params, ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_HEARTS, Strain::Hearts, Suit::Spades)
}

/// 1NT-2♣-2♦-2♠: invites with hearts
#[must_use]
pub fn diamonds_hearts_invite(params: &Params) -> FixedNode {
    diamonds_major_invite(params, ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_SPADES, Strain::Spades, Suit::Hearts)
}

const DIAMONDS_MAJOR_INVITES: [&str; 2] = [ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_HEARTS, ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_SPADES];

/// Over 2♥ or 2♠ after 2♦: 2NT with 15
#[must_use]
pub fn decline_diamonds_major(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_M_TWO_NT)
        .notes(format!("{} HCP: declines.", params.one().0))
        .available(over_one(Role::Opener, &DIAMONDS_MAJOR_INVITES))
        .bid(2, Strain::Notrump)
        .when(params.decline().hands())
        .declines(NOTRUMP)
}

/// 2NT over 2♠ or 2♦: invites without a fit found
#[must_use]
pub fn stayman_notrump_invite(params: &Params) -> FixedNode {
    GenericNode::new(ONE_NT_TWO_CLUBS_TWO_NT)
        .notes(format!(
            "{} HCP without a fit in opener's major (over 2♦, without a major): invites. Opener bids 3NT with {}.",
            params.invite(),
            params.accept()
        ))
        .available(over_one(Role::Responder, &NO_FIT_YET))
        .bid(2, Strain::Notrump)
        .when(params.invite().hands())
        .invites(NOTRUMP)
}

// ---------------------------------------------------------------------------
// Transfers over 1NT

/// The super accept: a jump in partner's major, 17 with four of it
#[must_use]
pub fn super_accept(params: &Params) -> SuitedNode {
    let maximum = params.maximum();
    GenericNode::new(TRANSFER_SUPER_ACCEPT)
        .notes(format!("{} HCP with four cards in partner's major: completes the transfer a level higher.", params.one().1))
        .available(over_one(Role::Opener, &[TRANSFER]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid_jump(1, SUIT_ABOVE)
        .when(move |suit| {
            let major = if suit == Suit::Diamonds { Suit::Hearts } else { Suit::Spades };
            all(vec![maximum.hands(), at_least(major, 4)])
        })
}

fn after_completion() -> Available {
    over_one(Role::Responder, &[TRANSFER_COMPLETION])
}

fn transfer_continuation(
    name: &str,
    notes: &str,
    level: u8,
    strain: Option<Strain>,
    when: impl Fn(Suit) -> Pred + Send + Sync + 'static,
) -> SuitedNode {
    let node = GenericNode::new(name).notes(notes).available(after_completion()).for_each_suit(SuitRole::PartnerLast);
    match strain {
        Some(strain) => node.bid(level, strain),
        None => node.bid(level, SUIT),
    }
    .when(when)
}

/// 2NT: five cards, 8-9, inviting
#[must_use]
pub fn transfer_notrump_invite(params: &Params) -> SuitedNode {
    let invite = params.invite();
    transfer_continuation(
        TRANSFER_TWO_NT,
        &format!("{invite} HCP with five cards: invites. Opener picks 4M, 3NT, 3M or pass."),
        2,
        Some(Strain::Notrump),
        move |suit| all(vec![invite.hands(), exactly(suit, 5)]),
    )
    .invites(MAJOR)
}

/// 3M: six cards, 8-9, inviting
#[must_use]
pub fn transfer_raise_invite(params: &Params) -> SuitedNode {
    let invite = params.invite();
    transfer_continuation(TRANSFER_THREE_M, &format!("{invite} HCP with six or more: invites."), 3, None, move |suit| {
        all(vec![invite.hands(), at_least(suit, 6)])
    })
    .invites(MAJOR)
}

/// Over 2NT, 3M, or 3NT: 4M with a fit and enough
fn opener_after_transfer(
    name: &str,
    notes: &str,
    nodes: &[&str],
    level: u8,
    strain: Option<Strain>,
    when: impl Fn(Suit) -> Pred + Send + Sync + 'static,
) -> SuitedNode {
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
pub fn transfer_invite_decline(params: &Params) -> SuitedNode {
    let decline = params.decline();
    let notes = format!("{} HCP with three: declines, in the fit. With two, pass.", params.one().0);
    opener_after_transfer(TRANSFER_TWO_NT_THREE_M, &notes, &[TRANSFER_TWO_NT], 3, None, move |suit| {
        all(vec![decline.hands(), at_least(suit, 3)])
    })
    .declines(MAJOR)
}

// ---------------------------------------------------------------------------
// 2NT: everything is game

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes(params: &Params) -> Vec<GenericNode> {
    [
        system_on(hearts_raise_invite(params), ONE_NT_TWO_CLUBS_TWO_HEARTS_THREE_HEARTS_OVERCALL),
        system_on(hearts_spades_invite(params), ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT_OVERCALL),
        system_on(hearts_no_major_invite(params), ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES_OVERCALL),
        system_on(decline_in_spades(params), ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_NT_THREE_SPADES_OVERCALL),
        system_on(decline_no_major(params), ONE_NT_TWO_CLUBS_TWO_HEARTS_TWO_SPADES_TWO_NT_OVERCALL),
        system_on(spades_raise_invite(params), ONE_NT_TWO_CLUBS_TWO_SPADES_THREE_SPADES_OVERCALL),
        system_on(stayman_notrump_invite(params), ONE_NT_TWO_CLUBS_TWO_NT_OVERCALL),
        system_on(diamonds_spades_invite(params), ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_HEARTS_OVERCALL),
        system_on(diamonds_hearts_invite(params), ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_SPADES_OVERCALL),
        system_on(decline_diamonds_major(params), ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_M_TWO_NT_OVERCALL),
        system_on(super_accept(params), TRANSFER_SUPER_ACCEPT_OVERCALL),
        system_on(transfer_notrump_invite(params), TRANSFER_TWO_NT_OVERCALL),
        system_on(transfer_raise_invite(params), TRANSFER_THREE_M_OVERCALL),
        system_on(transfer_invite_decline(params), TRANSFER_TWO_NT_THREE_M_OVERCALL),
    ]
    .concat()
}

/// A continuation over 1NT (and its system-on cousins), and the same menu
/// over our 1NT overcall, where three players have bid: messy
fn system_on(node: impl Into<GenericNode>, overcall: &str) -> Vec<GenericNode> {
    let node: GenericNode = node.into();
    let name = node.name.clone();
    node.per_stage(&[(Stage::Continuation, &name), (Stage::Messy, overcall)])
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        // 5+ in a major transfers, even with a 4-card major too.
        Discriminator::prefer("a five-card major transfers", &[TRANSFER], &[STAYMAN, TWO_NT_STAYMAN, MULTI_TWO_NT_STAYMAN, TWO_CLUBS_TWO_NT_STAYMAN, STAYMAN_OVER_ONE_NT_OVERCALL, "1NT: 3NT", "2NT: 3NT"]),
        Discriminator::prefer("super accept before completing", &[TRANSFER_SUPER_ACCEPT], &[TRANSFER_COMPLETION]),
        Discriminator::prefer("1NT-2♣-2♦: with both majors, spades", &[ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_HEARTS], &[ONE_NT_TWO_CLUBS_TWO_DIAMONDS_TWO_SPADES]),
        Discriminator::prefer("1NT-2♣-2♦: a major before 2NT", &DIAMONDS_MAJOR_INVITES, &[ONE_NT_TWO_CLUBS_TWO_NT]),
        Discriminator::prefer("1NT-2♣-2♠: the fit before notrump", &[ONE_NT_TWO_CLUBS_TWO_SPADES_THREE_SPADES, "1NT-2♣-2♠: 4♠"], &[ONE_NT_TWO_CLUBS_TWO_NT, "1NT-2♣: 3NT"]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(params: &Params) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(params), discriminators())
}
