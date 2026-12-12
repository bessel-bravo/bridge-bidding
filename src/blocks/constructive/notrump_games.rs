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

use crate::system::view::Stage;
use crate::abstractions::knowledge::game_values;
use crate::system::available::after;
use super::strength::Bands;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{Points, at_least, at_least_as_long, exactly, shape, stopper};
use crate::constraint::{Pred, all, always, not};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
};
use crate::system::available::{Available, last_bid_was};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::minor_responses::{INVERTED_MINOR, MINOR_JUMP_RAISE, NOTRUMP_OVER_A_MINOR};
use crate::blocks::constructive::major_games::{MINOR_NOTRUMP_REBID, MINOR_REBID, MINOR_SECOND_SUIT, WALSH_MAJOR};
use crate::blocks::constructive::minor_responses::TWO_NT_OVER_A_MINOR;
use crate::blocks::constructive::responses::MAJOR_ONE_OVER_ONE;

/// 6-10 over opener's two-suited rebid: back to the first suit
pub const TWO_SUITED_PREFERENCE: &str = "two-suiter: preference";
/// 6-10 over opener's two-suited rebid: six of mine, at the 2 level
pub const TWO_SUITED_REBID_SIX: &str = "two-suiter: rebid six";
/// 11-12 over opener's two-suited rebid: 3 of opener's minor
pub const TWO_SUITED_INVITE_IN_A_FIT: &str = "two-suiter: invite in opener's minor";
/// 11-12 over opener's two-suited rebid: 3 of my six-card major
pub const TWO_SUITED_INVITE_SIX: &str = "two-suiter: invite with six";
/// Opener's 15-17 after the 2-level preference: 3 of the first suit
pub const TWO_SUITED_OPENER_INVITES: &str = "two-suiter: opener invites";

/// The node 'responder invites in a fit'
pub const RESPONDER_INVITES_IN_A_FIT: &str = "responder invites in a fit";

/// The node 'inverted: 2NT'
pub const INVERTED_TWO_NT: &str = "inverted: 2NT";
/// The node 'inverted: stopper'
pub const INVERTED_STOPPER: &str = "inverted: stopper";
/// The node 'inverted: 3m'
pub const INVERTED_THREE_M: &str = "inverted: 3m";
/// The node 'inverted: stopper, game forcing'
pub const INVERTED_STOPPER_GAME_FORCING: &str = "inverted: stopper, game forcing";
/// The node 'stopper: 3m'
pub const STOPPER_THREE_M: &str = "stopper: 3m";
/// The node '2NT over a minor: stopper'
pub const TWO_NT_OVER_A_MINOR_STOPPER: &str = "2NT over a minor: stopper";
/// The node '2NT over a minor: 3m'
pub const TWO_NT_OVER_A_MINOR_THREE_M: &str = "2NT over a minor: 3m";
/// The node '1m-1M-1NT: five-card invite'
pub const ONE_M_ONE_M_ONE_NT_FIVE_CARD_INVITE: &str = "1m-1M-1NT: five-card invite";
/// The node '1m-1♥-1NT: 2♠'
pub const ONE_M_ONE_HEARTS_ONE_NT_TWO_SPADES: &str = "1m-1♥-1NT: 2♠";
/// The node '2♠ invite: 2NT'
pub const TWO_SPADES_INVITE_TWO_NT: &str = "2♠ invite: 2NT";
/// The node '1m-1M-1NT: 3m'
pub const ONE_M_ONE_M_ONE_NT_THREE_M: &str = "1m-1M-1NT: 3m";
/// The node '3m invite: no stopper'
pub const THREE_M_INVITE_NO_STOPPER: &str = "3m invite: no stopper";
/// The node 'no stopper: 4m'
pub const NO_STOPPER_FOUR_M: &str = "no stopper: 4m";
/// The node '1m-1y-1NT: 2NT'
pub const ONE_M_ONE_Y_ONE_NT_TWO_NT: &str = "1m-1y-1NT: 2NT";
/// The node 'fourth suit forcing'
pub const FOURTH_SUIT_FORCING: &str = "fourth suit forcing";
/// The node 'FSF: three-card support'
pub const FSF_THREE_CARD_SUPPORT: &str = "FSF: three-card support";
/// The node 'FSF: notrump'
pub const FSF_NOTRUMP: &str = "FSF: notrump";
/// The node 'FSF: rebid the minor'
pub const FSF_REBID_THE_MINOR: &str = "FSF: rebid the minor";
/// The node '1m-1y-rebid: 2NT'
pub const ONE_M_ONE_Y_REBID_TWO_NT: &str = "1m-1y-rebid: 2NT";
/// The node 'minor limit: stopper invite'
pub const MINOR_LIMIT_STOPPER_INVITE: &str = "minor limit: stopper invite";
/// The node 'minor limit: decline'
pub const MINOR_LIMIT_DECLINE: &str = "minor limit: decline";

const MAJOR: Goal = Goal::MajorGame;
const NOTRUMP: Goal = Goal::NotrumpGame;

fn balanced() -> Pred {
    shape(ShapeClass::Balanced)
}


// ---------------------------------------------------------------------------
// After the inverted minor (1m-2m: 11+, 4+ support)

fn after_inverted() -> Available {
    after(Role::Opener, &[INVERTED_MINOR])
}

/// 2NT: balanced, 12-13
#[must_use]
pub fn inverted_notrump(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(INVERTED_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP balanced.", bands.short_of_invitational()))
        .available(after_inverted())
        .bid(2, Strain::Notrump)
        .when(all(vec![bands.short_of_invitational().hands(), balanced()]))
}

/// 2 of a major: a stopper in it, 12-13, not balanced
#[must_use]
pub fn inverted_stopper(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(INVERTED_STOPPER)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP, not balanced, with a stopper in the major bid. With both, hearts.", bands.short_of_invitational()))
        .available(after_inverted())
        .for_each_suit(SuitRole::Major)
        .bid(2, SUIT)
        .when(move |suit| all(vec![bands.short_of_invitational().hands(), not(balanced()), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .artificial()
}

/// 3 of the minor: 12-13 without a major stopper to show
#[must_use]
pub fn inverted_sign_off(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(INVERTED_THREE_M)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP, not balanced, without a major stopper.", bands.short_of_invitational()))
        .available(after_inverted())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(move |_| all(vec![bands.short_of_invitational().hands(), not(balanced())]))
}

/// 3 of a major: a stopper in it, 14+, game forcing
#[must_use]
pub fn inverted_game_stopper(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(INVERTED_STOPPER_GAME_FORCING)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP, not balanced, with a stopper in the major bid: game forcing. With both, hearts.",
            bands.game_opposite_invitational()
        ))
        .available(after_inverted())
        .for_each_suit(SuitRole::Major)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.game_opposite_invitational().hands(), not(balanced()), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
        .artificial()
}

// Responder over the stopper bids

const STOPPERS: [&str; 1] = [INVERTED_STOPPER];

/// 3 of the minor over a 2-level stopper: 11-12, no game
#[must_use]
pub fn stopper_sign_off(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(STOPPER_THREE_M)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP: no game opposite {}.", bands.responder_invite, bands.short_of_invitational()))
        .available(after(Role::Responder, &STOPPERS))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(3, SUIT)
        .when(move |_| bands.responder_invite())
}

// ---------------------------------------------------------------------------
// After 2NT over a minor (11-12 balanced)

fn after_two_notrump() -> Available {
    after(Role::Opener, &[TWO_NT_OVER_A_MINOR])
}

/// 3 of a major: 14+, not balanced, a stopper in it, game forcing
#[must_use]
pub fn two_notrump_stopper(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_NT_OVER_A_MINOR_STOPPER)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP, not balanced, with a stopper in the major bid: game forcing. With both, hearts.",
            bands.game_opposite_invitational()
        ))
        .available(after_two_notrump())
        .for_each_suit(SuitRole::Major)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.game_opposite_invitational().hands(), not(balanced()), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
        .artificial()
}

/// 3 of the minor: 12-13 unbalanced, to play
#[must_use]
pub fn two_notrump_sign_off(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_NT_OVER_A_MINOR_THREE_M)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP, not balanced: to play.", bands.short_of_invitational()))
        .available(after_two_notrump())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(move |_| all(vec![bands.short_of_invitational().hands(), not(balanced())]))
}

// ---------------------------------------------------------------------------
// Responder after 1m-1y-1NT (12-14 balanced)

fn after_minor_notrump() -> Available {
    after(Role::Responder, &[MINOR_NOTRUMP_REBID])
}

/// After a major 1-over-1 and opener's 1NT
fn after_major_then_notrump() -> Available {
    after_minor_notrump().and(last_bid_was(Who::Me, MAJOR_ONE_OVER_ONE))
}

/// 2 of my major: five of them, 11-12, inviting
#[must_use]
pub fn five_card_invite(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_M_ONE_NT_FIVE_CARD_INVITE)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with exactly five in my major: opener picks game or passes.", bands.responder_invite))
        .available(after_major_then_notrump())
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid(2, SUIT)
        .when(move |suit| all(vec![bands.responder_invite(), exactly(suit, 5)]))
        .invites(MAJOR)
}

/// 2♠ after 1m-1♥-1NT: 4-4 in the majors, 11-12, inviting
#[must_use]
pub fn four_four_invite(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_HEARTS_ONE_NT_TWO_SPADES)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with four hearts and four spades: inviting, and offering spades.", bands.responder_invite))
        .available(after_major_then_notrump())
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Except(Suit::Spades))
        .bid(2, Strain::Spades)
        .when(move |hearts| all(vec![bands.responder_invite(), exactly(hearts, 4), exactly(Suit::Spades, 4)]))
        .invites(MAJOR)
}

fn after_four_four() -> Available {
    after(Role::Opener, &[ONE_M_ONE_HEARTS_ONE_NT_TWO_SPADES])
}

/// Over 2♠: 2NT with 12 and no four spades, to play
#[must_use]
pub fn four_four_decline(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(TWO_SPADES_INVITE_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP without four spades: to play. With four spades and {}, pass.", bands.opener_min, bands.opener_min))
        .available(after_four_four())
        .bid(2, Strain::Notrump)
        .when(all(vec![Points { min: 0, max: bands.opener_min.max }.hands(), not(at_least(Suit::Spades, 4))]))
}

/// 3 of opener's minor: 5+ cards in it, 11-12, inviting
#[must_use]
pub fn minor_invite(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_M_ONE_NT_THREE_M)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with 5+ cards in opener's minor: opener bids 3NT with the missing major stopped.", bands.responder_invite))
        .available(after_major_then_notrump())
        .for_each_suit(SuitRole::OpeningSuit)
        .within(SuitRole::Minor)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.responder_invite(), at_least(suit, 5)]))
        .invites(NOTRUMP)
}

/// Over 3m: 3 of the missing major, 13-14 without a stopper in it
#[must_use]
pub fn minor_invite_no_stopper(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(THREE_M_INVITE_NO_STOPPER)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP without a stopper in the major bid, which nobody has bid.", bands.opener_low))
        .available(after(Role::Opener, &[ONE_M_ONE_M_ONE_NT_THREE_M]))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.accepting().hands(), not(stopper(suit))]))
        .forcing(Forcing::OneRound)
        .artificial()
}

/// Over "no stopper", without one either: 4 of the minor
#[must_use]
pub fn no_stopper_escape() -> SuitedNode {
    GenericNode::new(NO_STOPPER_FOUR_M)
        .stage(Stage::Continuation)
        .notes("No stopper in that major either: back to the minor.")
        .available(after(Role::Responder, &[THREE_M_INVITE_NO_STOPPER]))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid(4, SUIT)
        .when(|_| always())
}

/// 2NT: 11-12, inviting: the catch-all
///
/// Whatever 11-12 hasn't a more descriptive invitation (five in my major, 4-4
/// majors, five of opener's minor) bids 2NT, balanced or not.
#[must_use]
pub fn notrump_invite(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_Y_ONE_NT_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP without a more descriptive invitation: opener bids 3NT with {}.", bands.responder_invite, bands.opener_low))
        .available(after_minor_notrump())
        .bid(2, Strain::Notrump)
        .when(bands.responder_invite())
        .invites(NOTRUMP)
}

// ---------------------------------------------------------------------------
// Responder after opener's other minimum rebids over a minor 1-over-1

const MINIMUM_REBIDS: [&str; 3] = [MINOR_SECOND_SUIT, MINOR_REBID, WALSH_MAJOR];

/// The fourth suit, after 1m-1M and opener's second suit: 13+, game forcing
///
/// Like new minor forcing, it settles game and asks opener to describe:
/// support for my major, a stopper in the fourth suit, or neither.
#[must_use]
pub fn fourth_suit_forcing(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(FOURTH_SUIT_FORCING)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP, after opener showed a second suit: game forcing, says nothing about the suit.", bands.responder_game_force))
        .available(after(Role::Responder, &[MINOR_SECOND_SUIT]).and(last_bid_was(Who::Me, MAJOR_ONE_OVER_ONE)))
        .for_each_suit(SuitRole::Unbid)
        .bid_cheapest(SUIT)
        .when(move |_| bands.responder_game_force())
        .forcing(Forcing::Game)
        .artificial()
}

fn after_fourth_suit() -> Available {
    after(Role::Opener, &[FOURTH_SUIT_FORCING])
}

/// Over the fourth suit: three of partner's major, cheapest
#[must_use]
pub fn fourth_suit_support() -> SuitedNode {
    GenericNode::new(FSF_THREE_CARD_SUPPORT)
        .stage(Stage::Continuation)
        .notes("Three cards in partner's major.")
        .available(after_fourth_suit())
        .for_each_suit(SuitRole::PartnerFirst)
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 3))
}

/// Over the fourth suit: 2NT, a semi-balanced minimum without support
///
/// A minimum (2026-12-12), and semi-balanced as before 2026-12-12: a
/// second suit needs only four again, so after a one-level second suit
/// (12-14) the minor rebid is the minimum with a singleton.
#[must_use]
pub fn fourth_suit_notrump(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(FSF_NOTRUMP)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP, semi-balanced (no singleton or void), without three of partner's major: a minimum.",
            bands.minimum()
        ))
        .available(after_fourth_suit())
        // 2NT only: over a 3-level fourth suit, 3NT is the generic game.
        .bid(2, Strain::Notrump)
        .when(all(Suit::ASC.iter().map(|&suit| at_least(suit, 2)).chain([bands.opener_minimum()]).collect()))
        .artificial()
}

/// Over the fourth suit: neither, so rebid the opening minor
#[must_use]
pub fn fourth_suit_minor() -> SuitedNode {
    GenericNode::new(FSF_REBID_THE_MINOR)
        .stage(Stage::Continuation)
        .notes("Neither support nor a stopper.")
        .available(after_fourth_suit())
        .for_each_suit(SuitRole::OpeningSuit)
        .bid_cheapest(SUIT)
        .when(|_| always())
}

/// 2NT over opener's minimum rebid: 11-12 without a known fit, inviting
#[must_use]
pub fn minimum_rebid_invite(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_Y_REBID_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP without a known fit: opener bids 3NT with {}.", bands.responder_invite, bands.opener_low))
        .available(after(Role::Responder, &MINIMUM_REBIDS))
        .bid(2, Strain::Notrump)
        .when(bands.responder_invite())
        .invites(NOTRUMP)
}

// ---------------------------------------------------------------------------
// After opener's two-suited rebid (12-17: 1♥-1♠-2♦, 1♦-1♠-2♣; 2026-12-12):
// responder 6-10 bids at the 2 level, 11-12 invites at the 3 level; after a
// 2-level preference opener invites with 15-17.

fn after_two_suiter() -> Available {
    after(Role::Responder, &[MINOR_SECOND_SUIT])
}

fn responder_weak(bands: &Bands) -> Pred {
    crate::constraint::any(vec![bands.responder_low(), bands.responder_accept()])
}

/// 6-10: back to opener's first suit, at the 2 level, with as many cards in
/// it as in the second
#[must_use]
pub fn preference(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    GenericNode::new(TWO_SUITED_PREFERENCE)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP with at least as many of opener's first suit as the second: back to the first, at the 2 level.",
            Points { min: bands.responder_low.min, max: bands.responder_accept.max }
        ))
        .available(after_two_suiter())
        .for_each_suit(SuitRole::PartnerFirst)
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(move |[first, second]| all(vec![responder_weak(&bands), at_least(first, 2), at_least_as_long(first, second)]))
}

/// 6-10 with six of my suit: rebid it at the 2 level
#[must_use]
pub fn rebid_six(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_SUITED_REBID_SIX)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP with six or more of my suit: rebid it at the 2 level.",
            Points { min: bands.responder_low.min, max: bands.responder_accept.max }
        ))
        .available(after_two_suiter())
        .for_each_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(move |suit| all(vec![responder_weak(&bands), at_least(suit, 6)]))
}

/// 11-12 with a fit in one of opener's minors: 3 of it, inviting
#[must_use]
pub fn invite_in_opener_suit(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_SUITED_INVITE_IN_A_FIT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with a fit in opener's minor: 3 of it, inviting.", bands.responder_invite))
        .available(after_two_suiter())
        .for_each_suit(SuitRole::Partner)
        .within(SuitRole::Minor)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.responder_invite(), crate::abstractions::knowledge::fit(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
        .invites(NOTRUMP)
}

/// 11-12 with six of my major: 3 of it, inviting
#[must_use]
pub fn invite_with_six(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_SUITED_INVITE_SIX)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with six or more of my major: 3 of it, inviting.", bands.responder_invite))
        .available(after_two_suiter())
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.responder_invite(), at_least(suit, 6)]))
        .invites(MAJOR)
}

/// After responder's 2-level preference: 15-17 raises it to 3, inviting
#[must_use]
pub fn opener_invites_after_preference(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_SUITED_OPENER_INVITES)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP after partner's 2-level preference: 3 of my first suit, inviting.", bands.opener_invite))
        .available(after(Role::Opener, &[TWO_SUITED_PREFERENCE]))
        .for_each_suit(SuitRole::PartnerLast)
        // Back to clubs only after a one-level second suit (1♣-1♦-1M), 12-14.
        .within(SuitRole::Except(Suit::Clubs))
        .bid(3, SUIT)
        .when(move |_| bands.opener_invite())
        .invites(Goal::AnyGame)
}

// ---------------------------------------------------------------------------
// Opener's 16-17 invitation after 1m-1NT and 1m-3m (6-10): a major stopper

/// The cheapest major opener stops: 16-17, inviting 3NT
#[must_use]
pub fn limit_stopper_invite(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(MINOR_LIMIT_STOPPER_INVITE)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP with a stopper in the major bid, hearts first: invites 3NT. Without one, pass.",
            bands.minor_limit_invite
        ))
        .available(after(Role::Opener, &[NOTRUMP_OVER_A_MINOR, MINOR_JUMP_RAISE]))
        .for_each_suit(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(move |suit| all(vec![bands.minor_limit_invite.hands(), stopper(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .artificial()
        .invites(NOTRUMP)
}

/// Declining the stopper invitation: back to opener's minor
#[must_use]
pub fn limit_stopper_decline() -> SuitedNode {
    GenericNode::new(MINOR_LIMIT_DECLINE)
        .stage(Stage::Continuation)
        .notes("Without game values: back to opener's minor, cheapest.")
        .available(after(Role::Responder, &[MINOR_LIMIT_STOPPER_INVITE]))
        .for_each_suit(SuitRole::PartnerFirst)
        .bid_cheapest(SUIT)
        .when(|_| not(game_values()))
        .declines(NOTRUMP)
}

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    let bands = *bands;
    vec![
        inverted_notrump(&bands).into(),
        inverted_stopper(&bands).into(),
        inverted_sign_off(&bands).into(),
        inverted_game_stopper(&bands).into(),
        stopper_sign_off(&bands).into(),
        two_notrump_stopper(&bands).into(),
        two_notrump_sign_off(&bands).into(),
        five_card_invite(&bands).into(),
        four_four_invite(&bands).into(),
        four_four_decline(&bands).into(),
        minor_invite(&bands).into(),
        minor_invite_no_stopper(&bands).into(),
        no_stopper_escape().into(),
        notrump_invite(&bands).into(),
        fourth_suit_forcing(&bands).into(),
        fourth_suit_support().into(),
        fourth_suit_notrump(&bands).into(),
        fourth_suit_minor().into(),
        preference(&bands).into(),
        rebid_six(&bands).into(),
        invite_in_opener_suit(&bands).into(),
        invite_with_six(&bands).into(),
        opener_invites_after_preference(&bands).into(),
        minimum_rebid_invite(&bands).into(),
        limit_stopper_invite(&bands).into(),
        limit_stopper_decline().into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[
            "inverted: 3NT",
            INVERTED_TWO_NT,
            INVERTED_STOPPER_GAME_FORCING,
            INVERTED_STOPPER,
            "inverted: 4m",
            INVERTED_THREE_M,
        ])
        .named("inverted: notrump, then stoppers, then the minor"),
        // 11-12 after 1m-1y-1NT: a six-card fit, five cards, 4-4 majors, balanced, then the minor.
        Discriminator::in_order(&[
            RESPONDER_INVITES_IN_A_FIT,
            ONE_M_ONE_M_ONE_NT_FIVE_CARD_INVITE,
            ONE_M_ONE_HEARTS_ONE_NT_TWO_SPADES,
            ONE_M_ONE_M_ONE_NT_THREE_M,
            ONE_M_ONE_Y_ONE_NT_TWO_NT,
        ])
        .named("1m-1y-1NT invitations: the major, then the minor, then the 2NT catch-all"),
        Discriminator::in_order(&[FSF_THREE_CARD_SUPPORT, FSF_NOTRUMP, FSF_REBID_THE_MINOR])
            .named("FSF: support, then a semi-balanced minimum, then the minor"),
        Discriminator::prefer("11-12 over a minimum rebid: the fit first", &[RESPONDER_INVITES_IN_A_FIT], &[ONE_M_ONE_Y_REBID_TWO_NT]),
        Discriminator::in_order(&[
            RESPONDER_INVITES_IN_A_FIT,
            TWO_SUITED_INVITE_SIX,
            TWO_SUITED_INVITE_IN_A_FIT,
            ONE_M_ONE_Y_REBID_TWO_NT,
        ])
        .named("11-12 over the two-suiter: a major fit, six of mine, opener's minor, then 2NT"),
        Discriminator::prefer("6-10 over the two-suiter: six of mine before a preference", &[TWO_SUITED_REBID_SIX], &[TWO_SUITED_PREFERENCE]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), discriminators())
}
