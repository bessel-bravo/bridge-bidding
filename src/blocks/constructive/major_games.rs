//! Lines toward a major game: raising a fit, inviting, accepting, and the
//! rebids after 1M-1NT, 1m-1y and 1m-1M-1NT that look for one.  A 5-4 shows
//! its second suit only where partner can return to the first as cheaply as
//! opener could have rebid it ([`SuitRole::SecondSuit`], from
//! [`six_plus_five_four_separable`](crate::system::author::six_plus_five_four_separable));
//! otherwise it folds into rebidding the first suit, with the 6+ hands.  New minor forcing
//! is game forcing, so it spends its room on the strain, not the level.
//!
//! Strength comes from the named ranges in [`strength`](super::strength).  A
//! fit comes from [`fit`]: what partner has shown plus this hand, so a raise
//! needs four cards opposite a one-over-one and two opposite a six-card rebid,
//! without anyone writing the numbers.
//!
//! The checker proves these lines against the major-game goal: passing below
//! game must rule game out, and a hand that can prove game must bid it or
//! force.  Lines that don't yet are left for it to find.

use crate::system::view::Stage;
use crate::blocks::games::MAJOR_GAME;
use super::strength::Bands;
use crate::abstractions::knowledge::{fit, game_values};
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{Points, at_least, exactly, shape};
use crate::constraint::{Pred, all, always, any, never, not};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
};
use crate::system::available::{Available, after, opening_bid, opening_was};
use crate::system::goal::Goal;
use crate::system::view::Role;
use contract_bridge::auction::Call;
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::openings::MINOR_OPENING;
use crate::blocks::constructive::major_responses::{FORCING_NOTRUMP, SINGLE_RAISE};
use crate::blocks::constructive::responses::MINOR_ONE_OVER_ONE;
use crate::blocks::constructive::passed_hand::DRURY_TWO_M;
use crate::blocks::constructive::responses::MAJOR_ONE_OVER_ONE;
use crate::blocks::constructive::invites::INVITE_IN_A_FIT;

/// The node 'raise to two in a fit'
pub const RAISE_TO_TWO_IN_A_FIT: &str = "raise to two in a fit";
/// The node 'NMF: three-card support'
pub const NMF_THREE_CARD_SUPPORT: &str = "NMF: three-card support";
/// The node 'NMF: other major'
pub const NMF_OTHER_MAJOR: &str = "NMF: other major";

/// The node '1M-1NT: rebid the major'
pub const ONE_M_ONE_NT_REBID_THE_MAJOR: &str = "1M-1NT: rebid the major";
/// The node '1M-1NT: five-five game force'
pub const ONE_M_ONE_NT_FIVE_FIVE_GAME_FORCE: &str = "1M-1NT: five-five game force";
/// The node '1M-1NT: notrump invite'
pub const ONE_M_ONE_NT_NOTRUMP_INVITE: &str = "1M-1NT: notrump invite";
/// The node '1M-1NT: 2NT'
pub const ONE_M_ONE_NT_TWO_NT: &str = "1M-1NT: 2NT";
/// The node '1M-1NT: invite with 12': responder's 12 with a major fit over
/// the 12-17 second suit
pub const ONE_M_ONE_NT_TWELVE_INVITE: &str = "1M-1NT: invite with 12";
/// The node '1M-1NT: 3NT': 18+, balanced or five-four with a minor, the
/// other major stopped
pub const ONE_M_ONE_NT_THREE_NT: &str = "1M-1NT: 3NT";
/// The node '2NT: three-card support'
pub const TWO_NT_THREE_CARD_SUPPORT: &str = "2NT: three-card support";
/// The node '2NT: relay'
pub const TWO_NT_RELAY: &str = "2NT: relay";
/// The node 'relay: six-card major'
pub const RELAY_SIX_CARD_MAJOR: &str = "relay: six-card major";
/// The node 'relay: second suit'
pub const RELAY_SECOND_SUIT: &str = "relay: second suit";
/// The node 'relay: 3NT'
pub const RELAY_THREE_NT: &str = "relay: 3NT";
/// The node '1m-1y: 2NT'
pub const ONE_M_ONE_Y_TWO_NT: &str = "1m-1y: 2NT";
/// The node 'new minor forcing'
pub const NEW_MINOR_FORCING: &str = "new minor forcing";
/// The node 'NMF: no major'
pub const NMF_NO_MAJOR: &str = "NMF: no major";

/// The node '1M-1NT: invite', for other blocks to follow
pub const FORCING_NOTRUMP_INVITE: &str = "1M-1NT: invite";
/// The node '1m-1y: jump in the minor', for other blocks to follow
pub const MINOR_JUMP_REBID: &str = "1m-1y: jump in the minor";
/// The node '1m-1y: second suit jump', for other blocks to follow
pub const MINOR_SECOND_SUIT_JUMP: &str = "1m-1y: second suit jump";
/// The node '1m-1y: 1NT', for other blocks to follow
pub const MINOR_NOTRUMP_REBID: &str = "1m-1y: 1NT";
/// The node '1m-1y: rebid the minor', for other blocks to follow
pub const MINOR_REBID: &str = "1m-1y: rebid the minor";
/// The node '1m-1y: second suit', for other blocks to follow
pub const MINOR_SECOND_SUIT: &str = "1m-1y: second suit";
/// The node '1♣-1♦: raise to 3♦', for other blocks to follow
pub const DIAMOND_RAISE_INVITE: &str = "1♣-1♦: raise to 3♦";
/// The node '1m-1y: reverse', for other blocks to follow
pub const MINOR_REVERSE: &str = "1m-1y: reverse";
/// The node 'Walsh: opener's major', for other blocks to follow
pub const WALSH_MAJOR: &str = "Walsh: opener's major";
/// The node 'Walsh: game-forcing raise', for other blocks to follow
pub const WALSH_RAISE: &str = "Walsh: game-forcing raise";
/// The node '1m-1M: opener splinter', for other blocks to follow
pub const OPENER_SPLINTER: &str = "1m-1M: opener splinter";

const GAME: Goal = Goal::MajorGame;

/// From the first band's minimum to the second's maximum
const fn span(low: Points, high: Points) -> Points {
    Points { min: low.min, max: high.max }
}

/// The other major
const fn the_other_major(major: Suit) -> Suit {
    match major {
        Suit::Spades => Suit::Hearts,
        _ => Suit::Spades,
    }
}

// ---------------------------------------------------------------------------
// Opener, once partner's bid shows a major fit

/// Opener's 2-level rebids after 1M-1NT that aren't the reverse: 12-14,
/// or 12-17 (mostly 12-14) for a second suit
const AFTER_FORCING_NOTRUMP: [&str; 3] = [OTHER_MAJOR, BETTER_MINOR, ONE_M_ONE_NT_REBID_THE_MAJOR];

/// Partner's bids after which opener may find a fit in partner's last major
///
/// Not after the jump raise: [`jumps`](super::jumps) places that game.
const FIT_SHOWN: [&str; 4] = [SINGLE_RAISE, DRURY_TWO_M, MAJOR_ONE_OVER_ONE, TWO_NT_THREE_CARD_SUPPORT];

fn opener_in_the_fit(name: &str, notes: &str, level: u8, strength: Pred) -> SuitedNode {
    GenericNode::new(name)
        .stage(Stage::Continuation)
        .notes(notes)
        .available(after(Role::Opener, &FIT_SHOWN))
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid(level, SUIT)
        .when(move |suit| all(vec![strength.clone(), fit(suit)]))
}

/// 2 of partner's major, with a fit: 12-14
#[must_use]
pub fn raise_to_two(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    opener_in_the_fit(RAISE_TO_TWO_IN_A_FIT, &format!("{} HCP with a fit in partner's major.", bands.minimum()), 2, bands.opener_minimum())
}

// ---------------------------------------------------------------------------
// Responder, once opener has limited their hand

// ---------------------------------------------------------------------------
// Opener's rebid after 1M-1NT

fn after_forcing_notrump() -> Available {
    after(Role::Opener, &[FORCING_NOTRUMP])
}

/// 1♠-1NT-2♥: 12-17 with 4+ hearts; with six spades, only 12-14
pub const OTHER_MAJOR: &str = "1M-1NT: hearts";
/// 1M-1NT-2m: the better minor, 12-17
pub const BETTER_MINOR: &str = "1M-1NT: better minor";
/// 1♥-1NT-2♠: the reverse, 15-17 with five hearts and 4+ spades
pub const REVERSE: &str = "1M-1NT: reverse";
/// 1M-1NT-2m-3m: 9-10 with 5+ of opener's minor
pub const MINOR_RAISE: &str = "1M-1NT-2m: raise the minor";

/// 2♥ over 1♠-1NT: 12-17 with 4+ hearts, five spades (six only at 12-14)
///
/// The second suit is always 4+ (agreed 2026-12-10).  Below the reverse
/// range nothing outranks it, so it's 12-17, though mostly 12-14.
#[must_use]
pub fn other_major(bands: &Bands) -> FixedNode {
    let bands = *bands;
    let range = span(bands.opener_min, bands.opener_invite);
    GenericNode::new(OTHER_MAJOR)
        .stage(Stage::Continuation)
        .notes(format!(
            "{range} HCP (mostly {}) with five spades and 4+ hearts; with six spades only {}.",
            bands.minimum(),
            bands.minimum()
        ))
        .available(after_forcing_notrump().and(opening_bid("1S")))
        .bid(2, Strain::Hearts)
        .when(all(vec![
            at_least(Suit::Hearts, 4),
            any(vec![all(vec![range.hands(), exactly(Suit::Spades, 5)]), all(vec![bands.opener_minimum(), exactly(Suit::Spades, 6)])]),
        ]))
}

/// 2 of the better minor: 12-17 with five in the major, whatever the minors
///
/// The longer minor; with equal length, diamonds at four or more, else
/// clubs (as when opening).  So a 5-3-3-2 bids its three-card minor, and
/// 4=5=2=2 after 1♥ bids 2♣ on two (agreed 2026-12-10).  12-17, mostly
/// 12-14: the 15-17 hands here are 5-4 or 5-5 with a minor (and 1♥ with
/// four spades reverses instead).
#[must_use]
pub fn better_minor(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    let range = span(bands.opener_min, bands.opener_invite);
    GenericNode::new(BETTER_MINOR)
        .stage(Stage::Continuation)
        .notes(format!(
            "{range} HCP (mostly {}) with five in the major: the longer minor, with equal length diamonds at 4+, else \
             clubs. May be three cards, or rarely two (4=5=2=2).",
            bands.minimum()
        ))
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::Minor)
        .with_suit(SuitRole::Own)
        .bid(2, SUIT)
        .when(move |[_, mine]| all(vec![range.hands(), exactly(mine, 5)]))
        .discriminate_suits(vec![SuitDiscriminator::longest(), SuitDiscriminator::better_minor()])
}

/// 2♠ over 1♥-1NT: the reverse, 15-17 with five hearts and 4+ spades, inviting
///
/// Not forcing: responder declines as over 1♦-1♥-2♠, by passing or
/// correcting (TODO: corrections, with the continuation work).
#[must_use]
pub fn reverse(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(REVERSE)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with five hearts and 4+ spades: invites game. Not forcing.", bands.opener_invite))
        .available(after_forcing_notrump().and(opening_bid("1H")))
        .bid(2, Strain::Spades)
        .when(all(vec![bands.opener_invite(), exactly(Suit::Hearts, 5), at_least(Suit::Spades, 4)]))
        .invites(GAME)
}

/// 2 of the opened major: 12-14 with 6+
#[must_use]
pub fn rebid_the_major(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_NT_REBID_THE_MAJOR)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with six or more in the major.", bands.minimum()))
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::Own)
        .bid(2, SUIT)
        .when(move |suit| all(vec![bands.opener_minimum(), at_least(suit, 6)]))
}

/// 3 of the opened major: 15-17 with 6+, inviting
///
/// New suits at the 3 level are the 5-5 game force instead.
#[must_use]
pub fn invite(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(FORCING_NOTRUMP_INVITE)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with six or more in the opened major: invites game.", bands.opener_invite))
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.opener_invite(), at_least(suit, 6)]))
        .invites(GAME)
}

/// 3 of opener's minor over 1M-1NT-2m: 9-10 with 5+ of it, inviting 3NT
///
/// Opener accepts with 15+, by 3NT for now (TODO: minor games, and
/// choosing between 3NT and 5m, with the work on both).
#[must_use]
pub fn minor_raise(bands: &Bands) -> SuitedNode {
    let range = Points::range(bands.responder_accept.min + 1, bands.responder_accept.max.unwrap_or(10));
    GenericNode::new(MINOR_RAISE)
        .stage(Stage::Continuation)
        .notes(format!("{range} HCP with 4+ diamonds or 5+ clubs: invites 3NT, which opener bids with 15+."))
        .available(after(Role::Responder, &[BETTER_MINOR]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(3, SUIT)
        // Four diamonds or five clubs (2026-12-29).
        .when(move |suit| all(vec![range.hands(), at_least(suit, if matches!(suit, Suit::Diamonds) { 4 } else { 5 })]))
        .invites(Goal::NotrumpGame)
}

/// A jump in a new suit: 18-21, 5-5, game forcing
#[must_use]
pub fn five_five(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_NT_FIVE_FIVE_GAME_FORCE)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with 5+ in the suit bid as well as the major, as a jump: game forcing.", bands.game()))
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::Unbid)
        .bid_jump(1, SUIT)
        .when(move |suit| all(vec![bands.opener_game(), at_least(suit, 5)]))
        .forcing(Forcing::Game)
}

/// 2NT over opener's 2-level rebid: 11-12 without a major fit, inviting
#[must_use]
pub fn notrump_invite(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_NT_NOTRUMP_INVITE)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP without a major fit: opener passes with {}, bids 3NT with {}.",
            bands.responder_invite,
            bands.opener_min,
            bands.accepting()
        ))
        .available(after(Role::Responder, &AFTER_FORCING_NOTRUMP))
        .bid(2, Strain::Notrump)
        .when(all(vec![bands.responder_invite(), not(fit(Suit::Spades)), not(fit(Suit::Hearts))]))
        .invites(Goal::NotrumpGame)
}

/// 2NT: 18-21, any shape, game forcing
///
/// TODO: 18-19 with a six-card major (agreed 2026-12-10: think about it).
#[must_use]
pub fn strong_notrump_rebid(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_NT_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP, any shape, game forcing. Responder bids 3♣, or 3M with {} and 3+ support.",
            bands.game(),
            bands.responder_invite
        ))
        .available(after_forcing_notrump())
        .bid(2, Strain::Notrump)
        .when(bands.opener_game())
        .forcing(Forcing::Game)
        .artificial()
}

/// The opened major
fn opened_major(view: &crate::system::view::AuctionView<'_>) -> Option<Suit> {
    view.own_suits.iter().copied().find(|suit| matches!(suit, Suit::Hearts | Suit::Spades))
}

/// 3NT: 18+, balanced or five-four with a minor, the other major stopped
/// (agreed 2026-12-29, `notes/3nt.md`); without the stopper, 2NT
#[must_use]
pub fn strong_notrump_game(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_NT_THREE_NT)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP, balanced or five-four with a minor, the other major stopped: to play. Responder can bid 4M with three.",
            bands.game()
        ))
        .available(after_forcing_notrump())
        .bid(3, Strain::Notrump)
        .when_seen(move |view, _| {
            let Some(major) = opened_major(view) else { return never() };
            let other = the_other_major(major);
            let minor = any(vec![at_least(Suit::Clubs, 4), at_least(Suit::Diamonds, 4)]);
            all(vec![
                bands.opener_game(),
                any(vec![shape(ShapeClass::Balanced), minor]),
                not(at_least(major, 6)),
                not(at_least(other, 4)),
                crate::abstractions::vocabulary::stopper(other),
            ])
        })
        .to_play(Goal::NotrumpGame)
}

/// 3M with 12 and a major fit over opener's 12-17 second suit (agreed
/// 2026-12-29): 24 is proven, but opener's minimum makes it a bad game, and
/// the invitation costs nothing
#[must_use]
pub fn twelve_invite() -> SuitedNode {
    GenericNode::new(ONE_M_ONE_NT_TWELVE_INVITE)
        .stage(Stage::Continuation)
        .notes("12 TP with a fit in a major opener has shown, over the 12-17 second suit: 3 of it, inviting rather than bidding game.")
        .available(after(Role::Responder, &[OTHER_MAJOR, BETTER_MINOR]))
        .for_each_suit(SuitRole::Partner)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| all(vec![Points::range(12, 12).hands(), fit(suit)]))
        .discriminate_suits(crate::blocks::games::game_suits())
        .invites(Goal::MajorGame)
}

// After 1M-1NT-2NT

fn after_strong_notrump() -> Available {
    after(Role::Responder, &[ONE_M_ONE_NT_TWO_NT])
}

/// 3 of opener's major, 3+: 11-12, game forcing
#[must_use]
pub fn strong_notrump_support(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_NT_THREE_CARD_SUPPORT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with 3+ cards in opener's major. Game is proven, so it forces.", bands.responder_invite))
        .available(after_strong_notrump())
        .for_each_suit(SuitRole::Partner)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.responder_invite(), fit(suit)]))
        .forcing(Forcing::Game)
}

/// 3♣: anything else, asking opener to describe
#[must_use]
pub fn strong_notrump_relay() -> FixedNode {
    GenericNode::new(TWO_NT_RELAY)
        .stage(Stage::Continuation)
        .notes("Every other hand: asks opener for a six-card major, or the second suit.")
        .available(after_strong_notrump())
        .bid(3, Strain::Clubs)
        .when(always())
        .forcing(Forcing::OneRound)
        .artificial()
}

fn after_relay() -> Available {
    after(Role::Opener, &[TWO_NT_RELAY])
}

/// 3 of the opened major over the relay, 6+
#[must_use]
pub fn relay_six_cards() -> SuitedNode {
    GenericNode::new(RELAY_SIX_CARD_MAJOR)
        .stage(Stage::Continuation)
        .notes("6+ cards in the opened major.")
        .available(after_relay())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|suit| at_least(suit, 6))
}

/// The longest other suit over the relay, 4+, as cheaply as possible
#[must_use]
pub fn relay_second_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(RELAY_SECOND_SUIT)
        .stage(Stage::Continuation)
        .notes("A four-card or longer suit other than the opened major (not clubs), at the lowest level.")
        .available(after_relay())
        // Not clubs: the relay was 3♣, so they'd be shown at 4, past 3NT.
        .for_each_suit(SuitRole::Except(Suit::Clubs))
        .with_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        // Diamonds deny the other major's stopper (2026-12-29): with it,
        // 3NT straight away.
        .when(|[suit, own]| {
            if matches!(suit, Suit::Diamonds) {
                all(vec![at_least(suit, 4), not(crate::abstractions::vocabulary::stopper(the_other_major(own)))])
            } else {
                at_least(suit, 4)
            }
        })
        // Never five: a five-five would have jumped, not bid 2NT.  Never
        // both: diamonds deny the other major's stopper, which four of it is.
}

/// 3NT over the relay: no six-card major and no second suit to show
#[must_use]
pub fn relay_notrump() -> FixedNode {
    GenericNode::new(RELAY_THREE_NT)
        .stage(Stage::Continuation)
        .notes("Balanced, or clubs as the second suit, without the other major's stopper (with it, 3NT a round earlier): responder passes with it, else the game states.")
        .available(after_relay())
        .bid(3, Strain::Notrump)
        .when(always())
        // Balanced, or 5-5 with clubs: accepted as it is; a proven major
        // fit bids the major game first.
        .book_game()
}

// ---------------------------------------------------------------------------
// Opener's rebid after a one-over-one over a minor, without a fit

/// Opener's rebid after a one-over-one without a raise: over a minor, or 1♥-1♠
///
/// The "1m-1y" nodes serve 1♥-1♠ too: 1NT, 2NT, a second suit (a minor),
/// and rebidding hearts at 2 or 3.
fn after_minor_one_over_one() -> Available {
    after(Role::Opener, &[MAJOR_ONE_OVER_ONE, MINOR_ONE_OVER_ONE]).and(opening_was(MINOR_OPENING).or(opening_bid("1H")))
}

/// 1NT: 12-14 balanced, even with four spades
#[must_use]
pub fn minor_notrump_rebid(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(MINOR_NOTRUMP_REBID)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP balanced, without a fit. Shown before a four-card spade suit.", bands.minimum()))
        .available(after_minor_one_over_one())
        .bid(1, Strain::Notrump)
        .when(all(vec![bands.opener_minimum(), shape(ShapeClass::Balanced)]))
}

/// 2NT: 18-21, game forcing
#[must_use]
pub fn minor_two_notrump_rebid(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(ONE_M_ONE_Y_TWO_NT)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP without a fit, any shape: game forcing.", bands.game()))
        .available(after_minor_one_over_one())
        .bid(2, Strain::Notrump)
        .when(bands.opener_game())
        .forcing(Forcing::Game)
        .artificial()
}

/// A second suit, 4+, as cheaply as possible: 12-14 at the 1 level, 12-17
/// at the 2 level
///
/// Only a [second suit](SuitRole::SecondSuit): 1♦-1M-2♣, 1m-1♥-1♠, and
/// anything over 1♣-1♦.  A higher suit at the 2 level is a reverse.  At the
/// 1 level 15-17 jumps in the major; at the 2 level there's no jump below
/// the 5-5 game force, so 15-17 joins 12-14 (agreed 2026-12-10: 1♦-1♠-2♣
/// with 3=1=5=4, say).  TODO: 15-17 hands that can't invite here.
#[must_use]
pub fn minor_second_suit(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    GenericNode::new(MINOR_SECOND_SUIT)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP ({} at the 2 level) with 4+ in the suit bid, when partner can return to my suit no higher than I \
             could rebid it.",
            bands.minimum(),
            span(bands.opener_min, bands.opener_invite)
        ))
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::SecondSuit)
        .within(SuitRole::Unbid)
        .with_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(move |[suit, mine]| {
            let strength = if suit < mine { span(bands.opener_min, bands.opener_invite).hands() } else { bands.opener_minimum() };
            all(vec![strength, at_least(suit, 4), not(at_least(mine, 6))])
        })
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
}

/// A jump in a second suit, a major at the 2 level: 15-17
///
/// A jump to 3 in a new suit would be a 5-5 game force, so only majors jump.
#[must_use]
pub fn minor_second_suit_jump(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    GenericNode::new(MINOR_SECOND_SUIT_JUMP)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with 4+ in the major bid, as a jump.", bands.opener_invite))
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::SecondSuit)
        .within(SuitRole::Unbid)
        .within(SuitRole::Major)
        .with_suit(SuitRole::Own)
        .bid_jump(1, SUIT)
        .when(move |[suit, mine]| all(vec![bands.opener_invite(), at_least(suit, 4), not(at_least(mine, 6))]))
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
        .invites(GAME)
}

/// The reverse: a new suit at the 2 level ranking above mine, 15-17, five
/// of mine (not six) and 4+ of it, inviting
///
/// 1♣-1M-2♦, 1♦-1♠-2♥, 1♣-1♠-2♥ (agreed 2026-12-10).  Not forcing:
/// responder declines by passing or correcting (TODO: corrections, with
/// the continuation work).
#[must_use]
pub fn minor_reverse(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    GenericNode::new(MINOR_REVERSE)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP with five of my suit and 4+ of a higher one, at the 2 level: invites game. Not forcing.",
            bands.opener_invite
        ))
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::AboveOpening)
        .within(SuitRole::CheapestAt(2))
        .with_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(move |[suit, mine]| all(vec![bands.opener_invite(), at_least(suit, 4), exactly(mine, 5)]))
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
        .invites(GAME)
}

/// A splinter by opener: 18-19, 4+ of responder's major, a singleton or
/// void in the suit bid, as a double jump (1♦-1♥-3♠, 1♦-1♥-4♣), game forcing
#[must_use]
pub fn opener_splinter(bands: &Bands) -> SuitedNode<[Suit; 2]> {
    let bands = *bands;
    GenericNode::new(OPENER_SPLINTER)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP with 4+ of partner's major and a singleton or void in the suit bid, as a double jump: game forcing.",
            bands.opener_game_force
        ))
        .available(after(Role::Opener, &[MAJOR_ONE_OVER_ONE]).and(opening_was(MINOR_OPENING)))
        .for_each_suit(SuitRole::Unbid)
        .with_suit(SuitRole::PartnerLast)
        .bid_jump(2, SUIT)
        .when(move |[short, major]| all(vec![bands.opener_game_force(), at_least(major, 4), not(at_least(short, 2))]))
        .artificial()
        .forcing(Forcing::Game)
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// 1♣-1♦-3♦: 15-17 with 4+ diamonds, inviting
///
/// The fit, confirmed: 3♣ needs six clubs (2026-12-10), so 15 with 3=1=4=5
/// raises instead.
#[must_use]
pub fn diamond_raise_invite(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(DIAMOND_RAISE_INVITE)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with 4+ diamonds: invites.", bands.opener_invite))
        .available(after(Role::Opener, &[MINOR_ONE_OVER_ONE]).and(opening_bid("1C")))
        .bid(3, Strain::Diamonds)
        .when(all(vec![bands.opener_invite(), at_least(Suit::Diamonds, 4)]))
        .invites(Goal::NotrumpGame)
}

/// 2 of the minor: 12-14 unbalanced, without a second suit to show
///
/// Mostly six or more; a 5-4 only where the four can't be shown (a higher
/// suit would be a reverse): 1♣-1M-2♣ with five clubs and four diamonds,
/// and 1♦-1♠ or 1♣-1♠ with four hearts (2=4=5=2, 1=4=5=3, 2=4=2=5,
/// 1=4=3=5).  These mix 5-4 with 6+ (agreed 2026-12-10).
#[must_use]
pub fn minor_rebid(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(MINOR_REBID)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP, unbalanced, without a second suit to show: six, or five with a higher four.", bands.minimum()))
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(move |_| all(vec![bands.opener_minimum(), not(shape(ShapeClass::Balanced))]))
}

/// 3 of the minor: 15-17 with six or more
#[must_use]
pub fn minor_jump_rebid(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(MINOR_JUMP_REBID)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP with six or more.", bands.opener_invite))
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::Own)
        .bid_jump(1, SUIT)
        .when(move |suit| all(vec![bands.opener_invite(), at_least(suit, 6)]))
        .invites(Goal::NotrumpGame)
}

// ---------------------------------------------------------------------------
// Walsh: 1♣-1♦ may hide a four-card major (see `responses::walsh`)

/// 1♣-1♦-1M: 12-14 with four or more in a major, up the line: before a
/// second suit or rebidding clubs, but not before 1NT when balanced
///
/// Responder's 1♦ may hold a four-card major with game values, and bids it
/// next if opener doesn't (2026-12-18: balanced hands rebid 1NT).
/// 15-17 still jumps ([`minor_second_suit_jump`]).
#[must_use]
pub fn walsh_major(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(WALSH_MAJOR)
        .stage(Stage::Continuation)
        .notes(format!(
            "{} HCP with 4+ in the major, up the line, unless balanced (1NT): responder's game-forcing 1♦ may hide a four-card major.",
            bands.minimum()
        ))
        .available(after(Role::Opener, &[MINOR_ONE_OVER_ONE]).and(opening_bid("1C")))
        .for_each_suit(SuitRole::Major)
        .bid(1, SUIT)
        .when(move |suit| all(vec![bands.opener_minimum(), at_least(suit, 4)]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// 1♣-1♦-1M-2M: a fit and game values, game forcing
///
/// Returning to the major after Walsh's 1♦ is game forcing (the user's rule):
/// responder had four of it and four or more diamonds, and now has game.
/// Weaker hands in the fit pass 1M, or invite with 3M (11-12).  Opener then
/// bids game in the fit (the generic major game).
#[must_use]
pub fn walsh_raise() -> SuitedNode {
    GenericNode::new(WALSH_RAISE)
        .stage(Stage::Continuation)
        .notes("A fit in opener's major and game values, after Walsh's 1♦: game forcing, room to look for slam.")
        .available(after(Role::Responder, &[WALSH_MAJOR]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(2, SUIT)
        .when(|suit| all(vec![fit(suit), game_values()]))
        .forcing(Forcing::Game)
}

// Responder over the game-forcing 2NT: the standard game, nothing finer yet

// After 1m-1M-1NT

/// The new minor, game forcing: game values, with 4 of the other major or 5 of mine
///
/// After 1m-1M-1NT (13+), or at the 3 level after 1m-1M-2NT (any hand: 18-21
/// opposite makes game).  Game is settled, so the auction has room to choose
/// the strain: opener shows a major at the cheapest level, and responder
/// picks 4M or 3NT.
#[must_use]
pub fn new_minor_forcing() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(NEW_MINOR_FORCING)
        .stage(Stage::Continuation)
        .notes("Game values with 4 cards in the other major, or 5 in mine: game forcing, asks for a fit.")
        .available(after(Role::Responder, &[MINOR_NOTRUMP_REBID, ONE_M_ONE_Y_TWO_NT]))
        .for_each_suit(SuitRole::Minor)
        .within(SuitRole::Unbid)
        .with_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(|[_, mine]| {
            all(vec![game_values(), any(vec![exactly(mine, 5), at_least(the_other_major(mine), 4)])])
        })
        // After 1♥-1♠-1NT both minors are new: the cheaper.
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
        .artificial()
}

// Opener's answers to new minor forcing: the lower major that works, or 2NT

fn nmf_answer(name: &str, partners: bool) -> SuitedNode {
    let (role, length) = if partners { (SuitRole::Partner, 3) } else { (SuitRole::Unbid, 4) };
    GenericNode::new(name)
        .stage(Stage::Continuation)
        .notes(format!(
            "{length}+ cards in {} major.",
            if partners { "partner's" } else { "the other" }
        ))
        .available(after(Role::Opener, &[NEW_MINOR_FORCING]))
        .for_each_suit(role)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(move |suit| at_least(suit, length))
}

/// The NMF answers: three of partner's major or four of the other
#[must_use]
pub fn nmf_answers() -> Vec<SuitedNode> {
    vec![nmf_answer(NMF_THREE_CARD_SUPPORT, true), nmf_answer(NMF_OTHER_MAJOR, false)]
}

/// 2NT over NMF: neither major works
#[must_use]
pub fn nmf_no_major() -> FixedNode {
    GenericNode::new(NMF_NO_MAJOR)
        .stage(Stage::Continuation)
        .notes("Neither three cards in partner's major nor four in the other.")
        .available(after(Role::Opener, &[NEW_MINOR_FORCING]))
        .bid(2, Strain::Notrump)
        .when(always())
}

const NMF_ANSWERS: [&str; 2] = [NMF_THREE_CARD_SUPPORT, NMF_OTHER_MAJOR];

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    let bands = *bands;
    let mut nodes: Vec<GenericNode> = vec![
        raise_to_two(&bands).into(),
        other_major(&bands).into(),
        better_minor(&bands).into(),
        reverse(&bands).into(),
        rebid_the_major(&bands).into(),
        invite(&bands).into(),
        minor_raise(&bands).into(),
        five_five(&bands).into(),
        notrump_invite(&bands).into(),
        strong_notrump_rebid(&bands).into(),
        strong_notrump_game(&bands).into(),
        twelve_invite().into(),
        strong_notrump_support(&bands).into(),
        strong_notrump_relay().into(),
        relay_six_cards().into(),
        relay_second_suit().into(),
        relay_notrump().into(),
        minor_notrump_rebid(&bands).into(),
        minor_two_notrump_rebid(&bands).into(),
        minor_second_suit(&bands).into(),
        minor_second_suit_jump(&bands).into(),
        minor_reverse(&bands).into(),
        opener_splinter(&bands).into(),
        diamond_raise_invite(&bands).into(),
        minor_rebid(&bands).into(),
        minor_jump_rebid(&bands).into(),
        new_minor_forcing().into(),
        nmf_no_major().into(),
        walsh_major(&bands).into(),
        walsh_raise().into(),
    ];
    nodes.extend(nmf_answers().into_iter().map(GenericNode::from));
    nodes
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::prefer("hearts before rebidding six spades", &[OTHER_MAJOR], &[ONE_M_ONE_NT_REBID_THE_MAJOR]),
        Discriminator::prefer("hearts or the reverse before the better minor", &[OTHER_MAJOR, REVERSE], &[BETTER_MINOR]),
        Discriminator::in_order(&[ONE_M_ONE_NT_FIVE_FIVE_GAME_FORCE, ONE_M_ONE_NT_THREE_NT, ONE_M_ONE_NT_TWO_NT])
            .named("18+: five-five, then 3NT with the stopper, then 2NT"),
        Discriminator::prefer("support before the relay", &[TWO_NT_THREE_CARD_SUPPORT], &[TWO_NT_RELAY]),
        Discriminator::in_order(&[RELAY_SIX_CARD_MAJOR, RELAY_SECOND_SUIT, RELAY_THREE_NT])
            .named("relay: six cards, then a second suit, then 3NT"),
        Discriminator::prefer("a proven major game before the relay's book 3NT", &[MAJOR_GAME], &[RELAY_THREE_NT]),
        Discriminator::in_order(&[
            OPENER_SPLINTER,
            RAISE_TO_TWO_IN_A_FIT,
            INVITE_IN_A_FIT,
            "opener bids game in a fit",
            MINOR_NOTRUMP_REBID,
            ONE_M_ONE_Y_TWO_NT,
            MINOR_REVERSE,
            MINOR_SECOND_SUIT,
            MINOR_SECOND_SUIT_JUMP,
            DIAMOND_RAISE_INVITE,
            MINOR_REBID,
            MINOR_JUMP_REBID,
        ])
        .named("1m-1y: a fit, then notrump, then a second suit, then the minor"),
        Discriminator::new("the lower major that works", &NMF_ANSWERS, |x, y| match (x.call, y.call) {
            (Call::Bid(x), Call::Bid(y)) if x < y => always(),
            _ => never(),
        }),
        Discriminator::prefer("a major before notrump", &NMF_ANSWERS, &[NMF_NO_MAJOR]),
        // Balanced rebids 1NT over Walsh's 1♦, four-card major or not
        // (agreed 2026-12-18): responder's 1♦ with a major is game forcing
        // and bids it next.
        Discriminator::prefer("Walsh: 1NT when balanced", &[MINOR_NOTRUMP_REBID], &[WALSH_MAJOR]),
        Discriminator::prefer("Walsh: opener's four-card major first", &[WALSH_MAJOR], &[MINOR_SECOND_SUIT, MINOR_REBID]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), discriminators())
}
