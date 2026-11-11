//! Lines toward 3NT: stopper bids after the inverted minor and 2NT over a
//! minor, responder's invitations after 1m-1y-1NT, and fourth suit forcing.
//!
//! Notrump game wants 25 HCP, both hands balanced, and each major covered:
//! 5+ cards between the hands, or a stopper in either (A, Kx, Qxx, or 4+
//! cards).  A hand can't see partner's stoppers, so the auction shows them:
//!
//! - Over a minor raise, a major at the 2 or 3 level is a stopper in it: the
//!   2 level 12-13 (not forcing past the next bid), the 3 level 14+ and game
//!   forcing.  3NT from partner then shows the other major; without it,
//!   partner escapes to 4 of the minor.
//! - 2NT and 3NT are balanced hands.
//!
//! Minor stoppers come later: hands only record honour stoppers in the majors.

use super::major_games::after;
use super::strength::{responder_game_force, responder_invite};
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, exactly, hcp, shape, stopper};
use crate::constraint::{Pred, all, always, not};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
};
use crate::system::available::{Available, last_bid_was};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use contract_bridge::{Strain, Suit};

const MAJOR: Goal = Goal::MajorGame;
const NOTRUMP: Goal = Goal::NotrumpGame;

fn balanced() -> Pred {
    shape(ShapeClass::Balanced)
}

/// 12-13: a stopper bid that stops short of game
fn opener_low() -> Pred {
    hcp(12..=13)
}

/// 14+: game opposite an 11+ minor raise
fn opener_game_values() -> Pred {
    hcp(14..)
}

/// Neither major stopped
fn no_major_stopper() -> Pred {
    all(vec![not(stopper(Suit::Hearts)), not(stopper(Suit::Spades))])
}

// ---------------------------------------------------------------------------
// After the inverted minor (1m-2m: 11+, 4+ support)

fn after_inverted() -> Available {
    after(Role::Opener, &["inverted minor"])
}

/// 2NT: balanced, 12-13
#[must_use]
pub fn inverted_notrump() -> FixedNode {
    GenericNode::new("inverted: 2NT")
        .notes("12-13 HCP balanced.")
        .available(after_inverted())
        .bid(2, Strain::Notrump)
        .when(all(vec![opener_low(), balanced()]))
}

/// 2 of a major: a stopper in it, 12-13, not balanced
#[must_use]
pub fn inverted_stopper() -> SuitedNode {
    GenericNode::new("inverted: stopper")
        .notes("12-13 HCP, not balanced, with a stopper in the major bid. With both, hearts.")
        .available(after_inverted())
        .for_each_suit(SuitRole::Major)
        .bid(2, SUIT)
        .when(|suit| all(vec![opener_low(), not(balanced()), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .artificial()
}

/// 3 of the minor: 12-13 without a major stopper to show
#[must_use]
pub fn inverted_sign_off() -> SuitedNode {
    GenericNode::new("inverted: 3m")
        .notes("12-13 HCP, not balanced, without a major stopper.")
        .available(after_inverted())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|_| all(vec![opener_low(), not(balanced())]))
}

/// 3 of a major: a stopper in it, 14+, game forcing
#[must_use]
pub fn inverted_game_stopper() -> SuitedNode {
    GenericNode::new("inverted: stopper, game forcing")
        .notes("14+ HCP, not balanced, with a stopper in the major bid: game forcing. With both, hearts.")
        .available(after_inverted())
        .for_each_suit(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| all(vec![opener_game_values(), not(balanced()), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
        .artificial()
}

/// 3NT: balanced, 14+
#[must_use]
pub fn inverted_notrump_game() -> FixedNode {
    GenericNode::new("inverted: 3NT")
        .notes("14+ HCP balanced.")
        .available(after_inverted())
        .bid(3, Strain::Notrump)
        .when(all(vec![opener_game_values(), balanced()]))
        .to_play(NOTRUMP)
}

/// 4 of the minor: 14+ without a major stopper, so notrump is out
#[must_use]
pub fn inverted_no_stopper_game() -> SuitedNode {
    GenericNode::new("inverted: 4m")
        .notes("14+ HCP, not balanced, without a major stopper: 3NT is out. Minor games are to come.")
        .available(after_inverted())
        .for_each_suit(SuitRole::Own)
        .bid(4, SUIT)
        .when(|_| all(vec![opener_game_values(), no_major_stopper()]))
        .forcing(Forcing::Game)
}

// Responder over the stopper bids

const STOPPERS: [&str; 1] = ["inverted: stopper"];
const GAME_STOPPERS: [&str; 2] = ["inverted: stopper, game forcing", "2NT over a minor: stopper"];

/// 3NT over a stopper: the other major stopped too; 13+ over the 2 level
#[must_use]
pub fn stopper_notrump() -> SuitedNode {
    GenericNode::new("stopper: 3NT")
        .notes("A stopper in the other major. Over a 2-level stopper, 13+ HCP.")
        .available(after(Role::Responder, &STOPPERS))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(3, Strain::Notrump)
        .when(|suit| all(vec![responder_game_force(), stopper(suit)]))
        .to_play(NOTRUMP)
}

/// 3NT over a game-forcing stopper: the other major stopped too
#[must_use]
pub fn game_stopper_notrump() -> SuitedNode {
    GenericNode::new("game stopper: 3NT")
        .notes("A stopper in the other major.")
        .available(after(Role::Responder, &GAME_STOPPERS))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(3, Strain::Notrump)
        .when(stopper)
        .to_play(NOTRUMP)
}

/// 3 of the minor over a 2-level stopper: 11-12, no game
#[must_use]
pub fn stopper_sign_off() -> SuitedNode {
    GenericNode::new("stopper: 3m")
        .notes("11-12 HCP: no game opposite 12-13.")
        .available(after(Role::Responder, &STOPPERS))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(3, SUIT)
        .when(|_| responder_invite())
}

/// 4 of the minor: no stopper in the other major, so notrump is out
#[must_use]
pub fn stopper_escape() -> SuitedNode {
    GenericNode::new("stopper: 4m")
        .notes("No stopper in the other major: escape to the minor. Minor games are to come.")
        .available(after(Role::Responder, &["inverted: stopper", "inverted: stopper, game forcing", "2NT over a minor: stopper"]))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(4, SUIT)
        .when(|_| always())
}

/// 3NT over 3m, which denies a major stopper: 13+ with both majors stopped
#[must_use]
pub fn inverted_responder_game() -> FixedNode {
    GenericNode::new("inverted: responder's 3NT")
        .notes("13+ HCP with both majors stopped.")
        .available(after(Role::Responder, &["inverted: 3m"]))
        .bid(3, Strain::Notrump)
        .when(all(vec![responder_game_force(), stopper(Suit::Hearts), stopper(Suit::Spades)]))
        .to_play(NOTRUMP)
}

/// 3NT over 2NT: 13+, whatever the stoppers, since both hands are balanced or near it
#[must_use]
pub fn inverted_notrump_raise() -> FixedNode {
    GenericNode::new("inverted: 2NT-3NT")
        .notes("13+ HCP opposite a balanced 12-13.")
        .available(after(Role::Responder, &["inverted: 2NT"]))
        .bid(3, Strain::Notrump)
        .when(responder_game_force())
        .to_play(NOTRUMP)
}

// ---------------------------------------------------------------------------
// After 2NT over a minor (11-12 balanced)

fn after_two_notrump() -> Available {
    after(Role::Opener, &["2NT over a minor"])
}

/// 3NT: 13+ balanced, on points alone
#[must_use]
pub fn two_notrump_game() -> FixedNode {
    GenericNode::new("2NT over a minor: 3NT")
        .notes("13+ HCP balanced: balanced opposite balanced, so points alone.")
        .available(after_two_notrump())
        .bid(3, Strain::Notrump)
        .when(all(vec![hcp(13..), balanced()]))
        .accepts(NOTRUMP)
}

/// 3 of a major: 14+, not balanced, a stopper in it, game forcing
#[must_use]
pub fn two_notrump_stopper() -> SuitedNode {
    GenericNode::new("2NT over a minor: stopper")
        .notes("14+ HCP, not balanced, with a stopper in the major bid: game forcing. With both, hearts.")
        .available(after_two_notrump())
        .for_each_suit(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| all(vec![opener_game_values(), not(balanced()), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
        .artificial()
}

/// 3 of the minor: 12-13 unbalanced, to play
#[must_use]
pub fn two_notrump_sign_off() -> SuitedNode {
    GenericNode::new("2NT over a minor: 3m")
        .notes("12-13 HCP, not balanced: to play.")
        .available(after_two_notrump())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|_| all(vec![opener_low(), not(balanced())]))
}

/// 4 of the minor: 14+ unbalanced without a major stopper
#[must_use]
pub fn two_notrump_no_stopper() -> SuitedNode {
    GenericNode::new("2NT over a minor: 4m")
        .notes("14+ HCP, not balanced, without a major stopper. Minor games are to come.")
        .available(after_two_notrump())
        .for_each_suit(SuitRole::Own)
        .bid(4, SUIT)
        .when(|_| all(vec![opener_game_values(), not(balanced()), no_major_stopper()]))
        .forcing(Forcing::Game)
}

// ---------------------------------------------------------------------------
// Responder after 1m-1y-1NT (12-14 balanced)

fn after_minor_notrump() -> Available {
    after(Role::Responder, &["1m-1y: 1NT"])
}

/// After a major 1-over-1 and opener's 1NT
fn after_major_then_notrump() -> Available {
    after_minor_notrump().and(last_bid_was(Who::Me, "major 1-over-1"))
}

/// 2 of my major: five of them, 11-12, inviting
#[must_use]
pub fn five_card_invite() -> SuitedNode {
    GenericNode::new("1m-1M-1NT: five-card invite")
        .notes("11-12 HCP with exactly five in my major: opener picks game or passes.")
        .available(after_major_then_notrump())
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid(2, SUIT)
        .when(|suit| all(vec![responder_invite(), exactly(suit, 5)]))
        .invites(MAJOR)
}

/// Over the five-card invite: 4M with three, 3NT without, 13-14
#[must_use]
pub fn five_card_invite_game() -> SuitedNode {
    GenericNode::new("five-card invite: game in the fit")
        .notes("13-14 HCP with three cards in partner's major.")
        .available(after(Role::Opener, &["1m-1M-1NT: five-card invite"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when(|suit| all(vec![hcp(13..), at_least(suit, 3)]))
        .accepts(MAJOR)
}

/// Over the five-card invite without three-card support: 3NT, 13-14
#[must_use]
pub fn five_card_invite_notrump() -> FixedNode {
    GenericNode::new("five-card invite: 3NT")
        .notes("13-14 HCP without three cards in partner's major.")
        .available(after(Role::Opener, &["1m-1M-1NT: five-card invite"]))
        .bid(3, Strain::Notrump)
        .when(hcp(13..))
        .accepts(NOTRUMP)
}

/// 2♠ after 1m-1♥-1NT: 4-4 in the majors, 11-12, inviting
#[must_use]
pub fn four_four_invite() -> SuitedNode {
    GenericNode::new("1m-1♥-1NT: 2♠")
        .notes("11-12 HCP with four hearts and four spades: inviting, and offering spades.")
        .available(after_major_then_notrump())
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Except(Suit::Spades))
        .bid(2, Strain::Spades)
        .when(|hearts| all(vec![responder_invite(), exactly(hearts, 4), exactly(Suit::Spades, 4)]))
        .invites(MAJOR)
}

fn after_four_four() -> Available {
    after(Role::Opener, &["1m-1♥-1NT: 2♠"])
}

/// Over 2♠: 4♠ with four spades, 13-14
#[must_use]
pub fn four_four_game() -> FixedNode {
    GenericNode::new("2♠ invite: 4♠")
        .notes("13-14 HCP with four spades.")
        .available(after_four_four())
        .bid(4, Strain::Spades)
        .when(all(vec![hcp(13..), at_least(Suit::Spades, 4)]))
        .accepts(MAJOR)
}

/// Over 2♠: 3NT without four spades, 13-14
#[must_use]
pub fn four_four_notrump() -> FixedNode {
    GenericNode::new("2♠ invite: 3NT")
        .notes("13-14 HCP without four spades.")
        .available(after_four_four())
        .bid(3, Strain::Notrump)
        .when(all(vec![hcp(13..), not(at_least(Suit::Spades, 4))]))
        .accepts(NOTRUMP)
}

/// Over 2♠: 2NT with 12 and no four spades, to play
#[must_use]
pub fn four_four_decline() -> FixedNode {
    GenericNode::new("2♠ invite: 2NT")
        .notes("12 HCP without four spades: to play. With four spades and 12, pass.")
        .available(after_four_four())
        .bid(2, Strain::Notrump)
        .when(all(vec![hcp(..=12), not(at_least(Suit::Spades, 4))]))
}

/// 3 of opener's minor: 5+ cards in it, 11-12, inviting
#[must_use]
pub fn minor_invite() -> SuitedNode {
    GenericNode::new("1m-1M-1NT: 3m")
        .notes("11-12 HCP with 5+ cards in opener's minor: opener bids 3NT with the missing major stopped.")
        .available(after_major_then_notrump())
        .for_each_suit(SuitRole::OpeningSuit)
        .within(SuitRole::Minor)
        .bid(3, SUIT)
        .when(|suit| all(vec![responder_invite(), at_least(suit, 5)]))
        .invites(NOTRUMP)
}

/// Over 3m: 3NT, 13-14 with the missing major stopped
#[must_use]
pub fn minor_invite_notrump() -> SuitedNode {
    GenericNode::new("3m invite: 3NT")
        .notes("13-14 HCP with a stopper in the major nobody has bid.")
        .available(after(Role::Opener, &["1m-1M-1NT: 3m"]))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(3, Strain::Notrump)
        .when(|suit| all(vec![hcp(13..), stopper(suit)]))
        .accepts(NOTRUMP)
}

/// Over 3m: 3 of the missing major, 13-14 without a stopper in it
#[must_use]
pub fn minor_invite_no_stopper() -> SuitedNode {
    GenericNode::new("3m invite: no stopper")
        .notes("13-14 HCP without a stopper in the major bid, which nobody has bid.")
        .available(after(Role::Opener, &["1m-1M-1NT: 3m"]))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| all(vec![hcp(13..), not(stopper(suit))]))
        .forcing(Forcing::OneRound)
        .artificial()
}

/// Over "no stopper": 3NT with that major stopped, else 4 of the minor
#[must_use]
pub fn no_stopper_notrump() -> SuitedNode {
    GenericNode::new("no stopper: 3NT")
        .notes("A stopper in the major partner can't stop.")
        .available(after(Role::Responder, &["3m invite: no stopper"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(3, Strain::Notrump)
        .when(stopper)
        .to_play(NOTRUMP)
}

/// Over "no stopper", without one either: 4 of the minor
#[must_use]
pub fn no_stopper_escape() -> SuitedNode {
    GenericNode::new("no stopper: 4m")
        .notes("No stopper in that major either: back to the minor.")
        .available(after(Role::Responder, &["3m invite: no stopper"]))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(4, SUIT)
        .when(|_| always())
}

/// 2NT: 11-12 balanced, inviting on points alone
#[must_use]
pub fn notrump_invite() -> FixedNode {
    GenericNode::new("1m-1y-1NT: 2NT")
        .notes("11-12 HCP balanced: balanced opposite balanced, so opener judges on points.")
        .available(after_minor_notrump())
        .bid(2, Strain::Notrump)
        .when(all(vec![responder_invite(), balanced()]))
        .invites(NOTRUMP)
}

/// Over 2NT: 3NT with 13-14
#[must_use]
pub fn notrump_invite_accepted() -> FixedNode {
    GenericNode::new("1m-1y-1NT-2NT: 3NT")
        .notes("13-14 HCP.")
        .available(after(Role::Opener, &["1m-1y-1NT: 2NT"]))
        .bid(3, Strain::Notrump)
        .when(hcp(13..))
        .accepts(NOTRUMP)
}

/// 3NT: 13+, when new minor forcing has nothing to find
#[must_use]
pub fn notrump_game() -> FixedNode {
    GenericNode::new("1m-1y-1NT: 3NT")
        .notes("13+ HCP without five in my major or four in the other: game.")
        .available(after_minor_notrump())
        .bid(3, Strain::Notrump)
        .when(responder_game_force())
        .to_play(NOTRUMP)
}

// ---------------------------------------------------------------------------
// Responder after opener's other minimum rebids over a minor 1-over-1

const MINIMUM_REBIDS: [&str; 2] = ["1m-1y: second suit", "1m-1y: rebid the minor"];

/// The fourth suit, after 1m-1M and opener's second suit: 13+, game forcing
///
/// Like new minor forcing, it settles game and asks opener to describe:
/// support for my major, a stopper in the fourth suit, or neither.
#[must_use]
pub fn fourth_suit_forcing() -> SuitedNode {
    GenericNode::new("fourth suit forcing")
        .notes("13+ HCP, after opener showed a second suit: game forcing, says nothing about the suit.")
        .available(after(Role::Responder, &["1m-1y: second suit"]).and(last_bid_was(Who::Me, "major 1-over-1")))
        .for_each_suit(SuitRole::Unbid)
        .bid_cheapest(SUIT)
        .when(|_| responder_game_force())
        .forcing(Forcing::Game)
        .artificial()
}

fn after_fourth_suit() -> Available {
    after(Role::Opener, &["fourth suit forcing"])
}

/// Over the fourth suit: three of partner's major, cheapest
#[must_use]
pub fn fourth_suit_support() -> SuitedNode {
    GenericNode::new("FSF: three-card support")
        .notes("Three cards in partner's major.")
        .available(after_fourth_suit())
        .for_each_suit(SuitRole::PartnerFirst)
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 3))
}

/// Over the fourth suit: notrump with it stopped
#[must_use]
pub fn fourth_suit_notrump() -> SuitedNode {
    GenericNode::new("FSF: notrump")
        .notes("A stopper in the fourth suit.")
        .available(after_fourth_suit())
        .for_each_suit(SuitRole::PartnerLast)
        .bid_cheapest(Strain::Notrump)
        .when(stopper)
}

/// Over the fourth suit: neither, so rebid the opening minor
#[must_use]
pub fn fourth_suit_minor() -> SuitedNode {
    GenericNode::new("FSF: rebid the minor")
        .notes("Neither support nor a stopper.")
        .available(after_fourth_suit())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid_cheapest(SUIT)
        .when(|_| always())
}

const FOURTH_SUIT_ANSWERS: [&str; 3] = ["FSF: three-card support", "FSF: notrump", "FSF: rebid the minor"];

/// After any answer to the fourth suit: game in a major fit
#[must_use]
pub fn fourth_suit_game() -> SuitedNode {
    GenericNode::new("FSF: game in the fit")
        .notes("A fit in a major: game.")
        .available(after(Role::Responder, &FOURTH_SUIT_ANSWERS))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(crate::abstractions::knowledge::fit)
        .to_play(MAJOR)
}

/// After any answer to the fourth suit, without a fit: 3NT
#[must_use]
pub fn fourth_suit_notrump_game() -> FixedNode {
    GenericNode::new("FSF: 3NT")
        .notes("No major fit: 3NT, the game-forcing fallback.")
        .available(after(Role::Responder, &FOURTH_SUIT_ANSWERS))
        .bid(3, Strain::Notrump)
        .when(always())
}

/// 3NT over opener's minimum rebid: 13+ with nothing else to say
#[must_use]
pub fn minimum_rebid_game() -> FixedNode {
    GenericNode::new("1m-1y-rebid: 3NT")
        .notes("13+ HCP without a known fit, when the fourth suit isn't available.")
        .available(after(Role::Responder, &MINIMUM_REBIDS))
        .bid(3, Strain::Notrump)
        .when(responder_game_force())
        .to_play(NOTRUMP)
}

/// 2NT over opener's minimum rebid: 11-12 without a known fit, inviting
#[must_use]
pub fn minimum_rebid_invite() -> FixedNode {
    GenericNode::new("1m-1y-rebid: 2NT")
        .notes("11-12 HCP without a known fit: opener bids 3NT with 13-14.")
        .available(after(Role::Responder, &MINIMUM_REBIDS))
        .bid(2, Strain::Notrump)
        .when(responder_invite())
        .invites(NOTRUMP)
}

/// Over the 2NT invite: 3NT with 13-14
#[must_use]
pub fn minimum_rebid_accept() -> FixedNode {
    GenericNode::new("1m-1y-rebid-2NT: 3NT")
        .notes("13-14 HCP.")
        .available(after(Role::Opener, &["1m-1y-rebid: 2NT"]))
        .bid(3, Strain::Notrump)
        .when(hcp(13..))
        .accepts(NOTRUMP)
}

// Escaping opener's second suit: 6-10 with a singleton or void in it, so 5
// or fewer cards proven between the hands (opener has 4+).  Correct to my
// major with six, else to opener's first suit with two, else pass.

/// Escape to my major: six of them
#[must_use]
pub fn escape_to_my_major() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("second suit: escape to my major")
        .notes("6-10 HCP, a singleton or void in opener's second suit, and six in my major.")
        .available(after(Role::Responder, &["1m-1y: second suit"]))
        .for_each_suit(SuitRole::Own)
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(|[mine, theirs]| all(vec![hcp(..=10), at_least(mine, 6), not(at_least(theirs, 2))]))
        .escapes(MAJOR)
}

/// Escape to opener's first suit: two of them
#[must_use]
pub fn escape_to_partners_first() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("second suit: escape to opener's first suit")
        .notes("6-10 HCP, a singleton or void in opener's second suit, and two in opener's first.")
        .available(after(Role::Responder, &["1m-1y: second suit"]))
        .for_each_suit(SuitRole::PartnerFirst)
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(|[first, theirs]| all(vec![hcp(..=10), at_least(first, 2), not(at_least(theirs, 2))]))
        .escapes(MAJOR)
}

/// 3NT over opener's 15-17 jump rebids: 8+ without a fit
#[must_use]
pub fn jump_rebid_notrump() -> FixedNode {
    GenericNode::new("jump rebid: 3NT")
        .notes("8+ HCP without a major fit: accepts in notrump.")
        .available(after(Role::Responder, &["1m-1y: second suit jump", "1m-1y: jump in the minor"]))
        .bid(3, Strain::Notrump)
        .when(hcp(8..))
        .accepts(NOTRUMP)
}

/// 3NT over 1NT over a minor (6-10): 18+
#[must_use]
pub fn minor_notrump_response_game() -> FixedNode {
    GenericNode::new("1m-1NT: 3NT")
        .notes("18+ HCP: 24+ opposite 6-10.")
        .available(after(Role::Opener, &["1NT over a minor"]))
        .bid(3, Strain::Notrump)
        .when(hcp(18..))
        .to_play(NOTRUMP)
}

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        inverted_notrump().into(),
        inverted_stopper().into(),
        inverted_sign_off().into(),
        inverted_game_stopper().into(),
        inverted_notrump_game().into(),
        inverted_no_stopper_game().into(),
        stopper_notrump().into(),
        game_stopper_notrump().into(),
        stopper_sign_off().into(),
        stopper_escape().into(),
        inverted_responder_game().into(),
        inverted_notrump_raise().into(),
        two_notrump_game().into(),
        two_notrump_stopper().into(),
        two_notrump_sign_off().into(),
        two_notrump_no_stopper().into(),
        five_card_invite().into(),
        five_card_invite_game().into(),
        five_card_invite_notrump().into(),
        four_four_invite().into(),
        four_four_game().into(),
        four_four_notrump().into(),
        four_four_decline().into(),
        minor_invite().into(),
        minor_invite_notrump().into(),
        minor_invite_no_stopper().into(),
        no_stopper_notrump().into(),
        no_stopper_escape().into(),
        notrump_invite().into(),
        notrump_invite_accepted().into(),
        notrump_game().into(),
        fourth_suit_forcing().into(),
        fourth_suit_support().into(),
        fourth_suit_notrump().into(),
        fourth_suit_minor().into(),
        fourth_suit_game().into(),
        fourth_suit_notrump_game().into(),
        minimum_rebid_game().into(),
        minimum_rebid_invite().into(),
        minimum_rebid_accept().into(),
        jump_rebid_notrump().into(),
        escape_to_my_major().into(),
        escape_to_partners_first().into(),
        minor_notrump_response_game().into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[
            "inverted: 3NT",
            "inverted: 2NT",
            "inverted: stopper, game forcing",
            "inverted: stopper",
            "inverted: 4m",
            "inverted: 3m",
        ])
        .named("inverted: notrump, then stoppers, then the minor"),
        Discriminator::prefer("stopper: 3NT before the escape", &["stopper: 3NT", "game stopper: 3NT"], &["stopper: 4m"]),
        Discriminator::prefer("stopper: sign off with 11-12", &["stopper: 3m"], &["stopper: 4m"]),
        Discriminator::prefer("five-card invite: the fit before 3NT", &["five-card invite: game in the fit"], &["five-card invite: 3NT"]),
        Discriminator::prefer("no stopper: 3NT before the escape", &["no stopper: 3NT"], &["no stopper: 4m"]),
        // 13+ after 1m-1y-1NT: a known fit, then new minor forcing, then 3NT.
        Discriminator::prefer(
            "1m-1y-1NT: a fit or new minor forcing before 3NT",
            &["responder bids game in a fit", "new minor forcing"],
            &["1m-1y-1NT: 3NT"],
        ),
        // 11-12 after 1m-1y-1NT: a six-card fit, five cards, 4-4 majors, balanced, then the minor.
        Discriminator::in_order(&[
            "responder invites in a fit",
            "1m-1M-1NT: five-card invite",
            "1m-1♥-1NT: 2♠",
            "1m-1y-1NT: 2NT",
            "1m-1M-1NT: 3m",
        ])
        .named("1m-1y-1NT invitations: the major first, then notrump"),
        Discriminator::in_order(&["FSF: three-card support", "FSF: notrump", "FSF: rebid the minor"])
            .named("FSF: support, then a stopper, then the minor"),
        Discriminator::prefer("FSF: the fit before 3NT", &["FSF: game in the fit"], &["FSF: 3NT"]),
        Discriminator::in_order(&["responder bids game in a fit", "fourth suit forcing", "1m-1y-rebid: 3NT"])
            .named("13+ over a minimum rebid: a fit, then the fourth suit, then 3NT"),
        Discriminator::prefer(
            "escape: my six-card major before opener's first suit",
            &["second suit: escape to my major"],
            &["second suit: escape to opener's first suit"],
        ),
        Discriminator::prefer("jump rebid: the fit before 3NT", &["responder accepts the invite"], &["jump rebid: 3NT"]),
        Discriminator::prefer("11-12 over a minimum rebid: the fit first", &["responder invites in a fit"], &["1m-1y-rebid: 2NT"]),
    ]
}
