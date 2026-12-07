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

use crate::abstractions::knowledge::game_values;
use crate::system::available::after;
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
use crate::blocks::constructive::minor_responses::{INVERTED_MINOR, MINOR_JUMP_RAISE, NOTRUMP_OVER_A_MINOR};
use crate::blocks::constructive::major_games::{MINOR_NOTRUMP_REBID, MINOR_REBID, MINOR_SECOND_SUIT};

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

// ---------------------------------------------------------------------------
// After the inverted minor (1m-2m: 11+, 4+ support)

fn after_inverted() -> Available {
    after(Role::Opener, &[INVERTED_MINOR])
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

// Responder over the stopper bids

const STOPPERS: [&str; 1] = ["inverted: stopper"];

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

// ---------------------------------------------------------------------------
// After 2NT over a minor (11-12 balanced)

fn after_two_notrump() -> Available {
    after(Role::Opener, &["2NT over a minor"])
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

// ---------------------------------------------------------------------------
// Responder after 1m-1y-1NT (12-14 balanced)

fn after_minor_notrump() -> Available {
    after(Role::Responder, &[MINOR_NOTRUMP_REBID])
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

/// 2NT: 11-12, inviting: the catch-all
///
/// Whatever 11-12 hasn't a more descriptive invitation (five in my major, 4-4
/// majors, five of opener's minor) bids 2NT, balanced or not.
#[must_use]
pub fn notrump_invite() -> FixedNode {
    GenericNode::new("1m-1y-1NT: 2NT")
        .notes("11-12 HCP without a more descriptive invitation: opener bids 3NT with 13-14.")
        .available(after_minor_notrump())
        .bid(2, Strain::Notrump)
        .when(responder_invite())
        .invites(NOTRUMP)
}

// ---------------------------------------------------------------------------
// Responder after opener's other minimum rebids over a minor 1-over-1

const MINIMUM_REBIDS: [&str; 2] = [MINOR_SECOND_SUIT, MINOR_REBID];

/// The fourth suit, after 1m-1M and opener's second suit: 13+, game forcing
///
/// Like new minor forcing, it settles game and asks opener to describe:
/// support for my major, a stopper in the fourth suit, or neither.
#[must_use]
pub fn fourth_suit_forcing() -> SuitedNode {
    GenericNode::new("fourth suit forcing")
        .notes("13+ HCP, after opener showed a second suit: game forcing, says nothing about the suit.")
        .available(after(Role::Responder, &[MINOR_SECOND_SUIT]).and(last_bid_was(Who::Me, "major 1-over-1")))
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
pub fn fourth_suit_notrump() -> FixedNode {
    GenericNode::new("FSF: notrump")
        .notes("12-14 HCP, semi-balanced: no singleton or void (balanced would have rebid 1NT).")
        .available(after_fourth_suit())
        // 2NT only: over a 3-level fourth suit, 3NT is the generic game.
        .bid(2, Strain::Notrump)
        .when(all(Suit::ASC.iter().map(|&suit| at_least(suit, 2)).chain([hcp(12..=14)]).collect()))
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

// Escaping opener's second suit: 6-10 with a singleton or void in it, so 5
// or fewer cards proven between the hands (opener has 4+).  Correct to my
// major with six, else to opener's first suit with two, else pass.

/// Escape to my major: six of them
#[must_use]
pub fn escape_to_my_major() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("second suit: escape to my major")
        .notes("6-10 HCP, a singleton or void in opener's second suit, and six in my major.")
        .available(after(Role::Responder, &[MINOR_SECOND_SUIT]))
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
        .available(after(Role::Responder, &[MINOR_SECOND_SUIT]))
        .for_each_suit(SuitRole::PartnerFirst)
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(|[first, theirs]| all(vec![hcp(..=10), at_least(first, 2), not(at_least(theirs, 2))]))
        .escapes(MAJOR)
}

// ---------------------------------------------------------------------------
// Opener's 16-17 invitation after 1m-1NT and 1m-3m (6-10): a major stopper

/// The cheapest major opener stops: 16-17, inviting 3NT
#[must_use]
pub fn limit_stopper_invite() -> SuitedNode {
    GenericNode::new("minor limit: stopper invite")
        .notes("16-17 HCP with a stopper in the major bid, hearts first: invites 3NT. Without one, pass.")
        .available(after(Role::Opener, &[NOTRUMP_OVER_A_MINOR, MINOR_JUMP_RAISE]))
        .for_each_suit(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(|suit| all(vec![hcp(16..=17), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .artificial()
        .invites(NOTRUMP)
}

/// Declining the stopper invitation: back to opener's minor
#[must_use]
pub fn limit_stopper_decline() -> SuitedNode {
    GenericNode::new("minor limit: decline")
        .notes("Without game values: back to opener's minor, cheapest.")
        .available(after(Role::Responder, &["minor limit: stopper invite"]))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid_cheapest(SUIT)
        .when(|_| not(game_values()))
        .declines(NOTRUMP)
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
        stopper_sign_off().into(),
        two_notrump_stopper().into(),
        two_notrump_sign_off().into(),
        five_card_invite().into(),
        four_four_invite().into(),
        four_four_decline().into(),
        minor_invite().into(),
        minor_invite_no_stopper().into(),
        no_stopper_escape().into(),
        notrump_invite().into(),
        fourth_suit_forcing().into(),
        fourth_suit_support().into(),
        fourth_suit_notrump().into(),
        fourth_suit_minor().into(),
        minimum_rebid_invite().into(),
        escape_to_my_major().into(),
        limit_stopper_invite().into(),
        limit_stopper_decline().into(),
        escape_to_partners_first().into(),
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
        // 11-12 after 1m-1y-1NT: a six-card fit, five cards, 4-4 majors, balanced, then the minor.
        Discriminator::in_order(&[
            "responder invites in a fit",
            "1m-1M-1NT: five-card invite",
            "1m-1♥-1NT: 2♠",
            "1m-1M-1NT: 3m",
            "1m-1y-1NT: 2NT",
        ])
        .named("1m-1y-1NT invitations: the major, then the minor, then the 2NT catch-all"),
        Discriminator::in_order(&["FSF: three-card support", "FSF: notrump", "FSF: rebid the minor"])
            .named("FSF: support, then a stopper, then the minor"),
        Discriminator::prefer(
            "escape: my six-card major before opener's first suit",
            &["second suit: escape to my major"],
            &["second suit: escape to opener's first suit"],
        ),
        Discriminator::prefer("11-12 over a minimum rebid: the fit first", &["responder invites in a fit"], &["1m-1y-rebid: 2NT"]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(), discriminators())
}
