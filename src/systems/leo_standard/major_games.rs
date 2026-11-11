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

use super::strength::{
    opener_game, opener_invite, opener_minimum, responder_game_force, responder_invite,
};
use crate::abstractions::knowledge::fit;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, exactly, hcp, shape};
use crate::constraint::{Pred, all, always, any, never, not};
use crate::system::author::{
    Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
    longest_then_higher,
};
use crate::system::available::{Available, last_bid_was, opening_bid, opening_was, role};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use contract_bridge::auction::Call;
use contract_bridge::{Strain, Suit};

/// This player has this role, and partner's latest bid came from one of these nodes
pub(super) fn after(me: Role, nodes: &[&str]) -> Available {
    let last = nodes
        .iter()
        .map(|node| last_bid_was(Who::Partner, node))
        .reduce(Available::or)
        .expect("at least one node");
    role(me).and(last)
}

const GAME: Goal = Goal::MajorGame;

/// The other major
const fn the_other_major(major: Suit) -> Suit {
    match major {
        Suit::Spades => Suit::Hearts,
        _ => Suit::Spades,
    }
}

// ---------------------------------------------------------------------------
// Opener, once partner's bid shows a major fit

/// Partner's bids after which opener may find a fit in partner's last major
///
/// Not after the jump raise: [`jumps`](super::jumps) places that game.
const FIT_SHOWN: [&str; 3] = ["single raise", "major 1-over-1", "2NT: three-card support"];

fn opener_in_the_fit(name: &str, notes: &str, level: u8, strength: fn() -> Pred) -> SuitedNode {
    GenericNode::new(name)
        .notes(notes)
        .available(after(Role::Opener, &FIT_SHOWN))
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid(level, SUIT)
        .when(move |suit| all(vec![strength(), fit(suit)]))
}

/// 2 of partner's major, with a fit: 12-14
#[must_use]
pub fn raise_to_two() -> SuitedNode {
    opener_in_the_fit("raise to two in a fit", "12-14 HCP with a fit in partner's major.", 2, opener_minimum)
}

/// 3 of the major, with a fit: 15-17, inviting
#[must_use]
pub fn opener_invites() -> SuitedNode {
    opener_in_the_fit("opener invites in a fit", "15-17 HCP with a fit: invites game.", 3, opener_invite)
        .invites(GAME)
}

/// 4 of the major, with a fit: 18-21
#[must_use]
pub fn opener_game_in_the_fit() -> SuitedNode {
    opener_in_the_fit("opener bids game in a fit", "18-21 HCP with a fit: game.", 4, opener_game).to_play(GAME)
}

// ---------------------------------------------------------------------------
// Responder, once opener has limited their hand

/// Opener's 2-level rebids after 1M-1NT: all 12-14
const AFTER_FORCING_NOTRUMP: [&str; 3] = ["1M-1NT: balanced minimum", "1M-1NT: second suit", "1M-1NT: rebid the major"];

/// Opener's rebids that limit the hand to 14 or less
const LIMITED: [&str; 7] = [
    "raise to two in a fit",
    "1M-1NT: balanced minimum",
    "1M-1NT: second suit",
    "1M-1NT: rebid the major",
    "1m-1y: 1NT",
    "1m-1y: second suit",
    "1m-1y: rebid the minor",
];

fn responder_in_the_fit(name: &str, notes: &str, level: u8, strength: fn() -> Pred) -> SuitedNode {
    GenericNode::new(name)
        .notes(notes)
        .available(after(Role::Responder, &LIMITED))
        .for_each_suit(SuitRole::Major)
        .bid(level, SUIT)
        .when(move |suit| all(vec![strength(), fit(suit)]))
        .discriminate_suits(longest_then_higher())
}

/// 3 of a major with a fit, after opener limited their hand: 11-12, inviting
#[must_use]
pub fn responder_invites() -> SuitedNode {
    responder_in_the_fit(
        "responder invites in a fit",
        "11-12 HCP with a fit in a major: invites game. Opener accepts with 13+.",
        3,
        responder_invite,
    )
    .invites(GAME)
}

/// 4 of a major with a fit, after opener limited their hand: 13+
#[must_use]
pub fn responder_game_in_the_fit() -> SuitedNode {
    responder_in_the_fit("responder bids game in a fit", "13+ HCP with a fit in a major: game.", 4, responder_game_force)
        .to_play(GAME)
}

/// 4 of partner's major after responder's invitation: 13+
#[must_use]
pub fn opener_accepts() -> SuitedNode {
    GenericNode::new("opener accepts the invite")
        .notes("13+ HCP: accepts responder's invitation.")
        .available(after(Role::Opener, &["responder invites in a fit"]))
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(|_| hcp(13..))
        .accepts(GAME)
}

/// 4 of a major with a fit after opener's invitation: 8+
#[must_use]
pub fn responder_accepts() -> SuitedNode {
    GenericNode::new("responder accepts the invite")
        .notes("8+ HCP with a fit: accepts opener's invitation.")
        .available(after(
            Role::Responder,
            &["opener invites in a fit", "1M-1NT: invite", "1m-1y: second suit jump", "1m-1y: jump in the minor"],
        ))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| all(vec![hcp(8..), fit(suit)]))
        .discriminate_suits(vec![SuitDiscriminator::longest()])
        .accepts(GAME)
}

// ---------------------------------------------------------------------------
// Opener's rebid after 1M-1NT

fn after_forcing_notrump() -> Available {
    after(Role::Opener, &["1NT forcing"])
}

/// 2♣: 12-14 balanced, so 5-3-3-2
#[must_use]
pub fn balanced_minimum() -> FixedNode {
    GenericNode::new("1M-1NT: balanced minimum")
        .notes("12-14 HCP balanced: 5-3-3-2. Says nothing about clubs.")
        .available(after_forcing_notrump())
        .bid(2, Strain::Clubs)
        .when(all(vec![opener_minimum(), shape(ShapeClass::Balanced)]))
        .artificial()
}

/// 2 of a second suit, 4+: 12-14, 5-4; with 6-4, only the other major
///
/// Only a [second suit](SuitRole::SecondSuit) partner can return from at
/// the 2 level, and not clubs, which 2♣ uses: so 1♥-1NT-2♦, 1♠-1NT-2♦ and
/// 1♠-1NT-2♥.  Any other 5-4 folds into rebidding the major.
#[must_use]
pub fn second_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("1M-1NT: second suit")
        .notes(
            "12-14 HCP with five in the major and 4+ in the suit bid, when partner can return to the major at the 2 level. \
             With six in the major, only the other major; with seven, rebid the major.",
        )
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::SecondSuit)
        .within(SuitRole::Except(Suit::Clubs))
        .with_suit(SuitRole::Own)
        .bid(2, SUIT)
        .when(|[suit, mine]| {
            let length = if suit == the_other_major(mine) {
                any(vec![exactly(mine, 5), exactly(mine, 6)])
            } else {
                exactly(mine, 5)
            };
            all(vec![opener_minimum(), at_least(suit, 4), length])
        })
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
}

/// 2 of the opened major: 12-14, 6+ or a 5-4 that can't show its second suit
#[must_use]
pub fn rebid_the_major() -> SuitedNode {
    GenericNode::new("1M-1NT: rebid the major")
        .notes("12-14 HCP, unbalanced: six or more, or five with a second suit that can't be shown.")
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::Own)
        .bid(2, SUIT)
        .when(|_| all(vec![opener_minimum(), not(shape(ShapeClass::Balanced))]))
}

/// 3 of the opened major: 15-17, 5-4 or 6+, inviting
///
/// 15-17 with 5-3-3-2 opened 1NT, so every hand here has a second suit or a
/// long major.  New suits at the 3 level are the 5-5 game force instead.
#[must_use]
pub fn invite() -> SuitedNode {
    GenericNode::new("1M-1NT: invite")
        .notes("15-17 HCP, 5-4 or 6+ in the opened major: invites game.")
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|_| opener_invite())
        .invites(GAME)
}

/// A jump in a new suit: 18-21, 5-5, game forcing
#[must_use]
pub fn five_five() -> SuitedNode {
    GenericNode::new("1M-1NT: five-five game force")
        .notes("18-21 HCP with 5+ in the suit bid as well as the major, as a jump: game forcing.")
        .available(after_forcing_notrump())
        .for_each_suit(SuitRole::Unbid)
        .bid_jump(1, SUIT)
        .when(|suit| all(vec![opener_game(), at_least(suit, 5)]))
        .forcing(Forcing::Game)
}

/// Over the 5-5 game force: game in a major with a fit, the longer first
#[must_use]
pub fn five_five_game() -> SuitedNode {
    GenericNode::new("five-five: game in a fit")
        .notes("A fit in either major: game in it.")
        .available(after(Role::Responder, &["1M-1NT: five-five game force"]))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        .discriminate_suits(longest_then_higher())
        .to_play(GAME)
}

/// Over the 5-5 game force, without a major fit: 3NT
#[must_use]
pub fn five_five_notrump() -> FixedNode {
    GenericNode::new("five-five: 3NT")
        .notes("No fit in either major.")
        .available(after(Role::Responder, &["1M-1NT: five-five game force"]))
        .bid(3, Strain::Notrump)
        .when(always())
}

/// 2NT over opener's 2-level rebid: 11-12 without a major fit, inviting
#[must_use]
pub fn notrump_invite() -> FixedNode {
    GenericNode::new("1M-1NT: notrump invite")
        .notes("11-12 HCP without a major fit: opener passes with 12, bids 3NT with 13+.")
        .available(after(Role::Responder, &AFTER_FORCING_NOTRUMP))
        .bid(2, Strain::Notrump)
        .when(all(vec![responder_invite(), not(fit(Suit::Spades)), not(fit(Suit::Hearts))]))
}

/// 3NT over the notrump invitation: 13+
#[must_use]
pub fn accepts_notrump_invite() -> FixedNode {
    GenericNode::new("1M-1NT: accept the notrump invite")
        .notes("13-14 HCP: accepts.")
        .available(after(Role::Opener, &["1M-1NT: notrump invite"]))
        .bid(3, Strain::Notrump)
        .when(hcp(13..))
}

/// 2NT: 18-21, any shape, game forcing
#[must_use]
pub fn strong_notrump_rebid() -> FixedNode {
    GenericNode::new("1M-1NT: 2NT")
        .notes("18-21 HCP, any shape, game forcing. Responder bids 3♣, or 3M with 11-12 and 3+ support.")
        .available(after_forcing_notrump())
        .bid(2, Strain::Notrump)
        .when(opener_game())
        .forcing(Forcing::Game)
        .artificial()
}

// After 1M-1NT-2NT

fn after_strong_notrump() -> Available {
    after(Role::Responder, &["1M-1NT: 2NT"])
}

/// 3 of opener's major, 3+: 11-12, game forcing
#[must_use]
pub fn strong_notrump_support() -> SuitedNode {
    GenericNode::new("2NT: three-card support")
        .notes("11-12 HCP with 3+ cards in opener's major. Game is proven, so it forces.")
        .available(after_strong_notrump())
        .for_each_suit(SuitRole::Partner)
        .within(SuitRole::Major)
        .bid(3, SUIT)
        .when(|suit| all(vec![responder_invite(), fit(suit)]))
        .forcing(Forcing::Game)
}

/// 3♣: anything else, asking opener to describe
#[must_use]
pub fn strong_notrump_relay() -> FixedNode {
    GenericNode::new("2NT: relay")
        .notes("Every other hand: asks opener for a six-card major, or the second suit.")
        .available(after_strong_notrump())
        .bid(3, Strain::Clubs)
        .when(always())
        .forcing(Forcing::OneRound)
        .artificial()
}

fn after_relay() -> Available {
    after(Role::Opener, &["2NT: relay"])
}

/// 3 of the opened major over the relay, 6+
#[must_use]
pub fn relay_six_cards() -> SuitedNode {
    GenericNode::new("relay: six-card major")
        .notes("6+ cards in the opened major.")
        .available(after_relay())
        .for_each_suit(SuitRole::Own)
        .bid(3, SUIT)
        .when(|suit| at_least(suit, 6))
}

/// The longest other suit over the relay, as cheaply as possible
#[must_use]
pub fn relay_second_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("relay: second suit")
        .notes("The longest suit other than the opened major, at the lowest level.")
        .available(after_relay())
        // Not clubs: the relay was 3♣, so they'd be shown at 4, past 3NT.
        .for_each_suit(SuitRole::Except(Suit::Clubs))
        .with_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(|_| always())
        .discriminate_suits(vec![SuitDiscriminator::longest(), SuitDiscriminator::cheapest()])
}

// ---------------------------------------------------------------------------
// Opener's rebid after a one-over-one over a minor, without a fit

/// Opener's rebid after a one-over-one without a raise: over a minor, or 1♥-1♠
///
/// The "1m-1y" nodes serve 1♥-1♠ too: 1NT, 2NT, a second suit (a minor),
/// and rebidding hearts at 2 or 3.
fn after_minor_one_over_one() -> Available {
    after(Role::Opener, &["major 1-over-1", "minor 1-over-1"]).and(opening_was("minor opening").or(opening_bid("1H")))
}

/// 1NT: 12-14 balanced, even with four spades
#[must_use]
pub fn minor_notrump_rebid() -> FixedNode {
    GenericNode::new("1m-1y: 1NT")
        .notes("12-14 HCP balanced, without a fit. Shown before a four-card spade suit.")
        .available(after_minor_one_over_one())
        .bid(1, Strain::Notrump)
        .when(all(vec![opener_minimum(), shape(ShapeClass::Balanced)]))
}

/// 2NT: 18-21, game forcing
#[must_use]
pub fn minor_two_notrump_rebid() -> FixedNode {
    GenericNode::new("1m-1y: 2NT")
        .notes("18-21 HCP without a fit, any shape: game forcing.")
        .available(after_minor_one_over_one())
        .bid(2, Strain::Notrump)
        .when(opener_game())
        .forcing(Forcing::Game)
        .artificial()
}

/// A second suit, 4+, as cheaply as possible: 12-14
///
/// Only a [second suit](SuitRole::SecondSuit): 1♦-1M-2♣, 1m-1♥-1♠, and
/// anything over 1♣-1♦.  Any other 5-4 folds into rebidding the minor.
#[must_use]
pub fn minor_second_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("1m-1y: second suit")
        .notes("12-14 HCP with 4+ in the suit bid, when partner can return to my minor no higher than I could rebid it.")
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::SecondSuit)
        .within(SuitRole::Unbid)
        .with_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(|[suit, mine]| all(vec![opener_minimum(), at_least(suit, 4), not(at_least(mine, 6))]))
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
}

/// A jump in a second suit, a major at the 2 level: 15-17
///
/// A jump to 3 in a new suit would be a 5-5 game force, so only majors jump.
#[must_use]
pub fn minor_second_suit_jump() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("1m-1y: second suit jump")
        .notes("15-17 HCP with 4+ in the major bid, as a jump.")
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::SecondSuit)
        .within(SuitRole::Unbid)
        .within(SuitRole::Major)
        .with_suit(SuitRole::Own)
        .bid_jump(1, SUIT)
        .when(|[suit, mine]| all(vec![opener_invite(), at_least(suit, 4), not(at_least(mine, 6))]))
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
}

/// 2 of the minor: 12-14 unbalanced, 6+ or a 5-4 that can't show its second suit
#[must_use]
pub fn minor_rebid() -> SuitedNode {
    GenericNode::new("1m-1y: rebid the minor")
        .notes("12-14 HCP, unbalanced, without a second suit to show.")
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::Own)
        .bid_cheapest(SUIT)
        .when(|_| all(vec![opener_minimum(), not(shape(ShapeClass::Balanced))]))
}

/// 3 of the minor: 15-17, without a second suit to show
#[must_use]
pub fn minor_jump_rebid() -> SuitedNode {
    GenericNode::new("1m-1y: jump in the minor")
        .notes("15-17 HCP without a second suit to show.")
        .available(after_minor_one_over_one())
        .for_each_suit(SuitRole::Own)
        .bid_jump(1, SUIT)
        .when(|_| opener_invite())
}

// Responder over the game-forcing 2NT: the standard game, nothing finer yet

/// Over 1m-1y-2NT: game in a major with a fit
#[must_use]
pub fn minor_two_notrump_game() -> SuitedNode {
    GenericNode::new("1m-1y-2NT: game in a fit")
        .notes("A fit in a major: game in it.")
        .available(after(Role::Responder, &["1m-1y: 2NT"]))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        .discriminate_suits(vec![SuitDiscriminator::longest()])
        .to_play(GAME)
}

/// Over 1m-1y-2NT, without a known fit: 3NT
#[must_use]
pub fn minor_two_notrump_notrump() -> FixedNode {
    GenericNode::new("1m-1y-2NT: 3NT")
        .notes("No known fit.")
        .available(after(Role::Responder, &["1m-1y: 2NT"]))
        .bid(3, Strain::Notrump)
        .when(always())
}

// After 1m-1M-1NT

fn after_minor_notrump() -> Available {
    after(Role::Responder, &["1m-1y: 1NT"])
}

/// The new minor, game forcing: 13+, with 4 of the other major or 5 of mine
///
/// Game is settled, so the auction has room to choose the strain: opener
/// shows a major at the 2 level, and responder picks 4M or 3NT.
#[must_use]
pub fn new_minor_forcing() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("new minor forcing")
        .notes("13+ HCP with 4 cards in the other major, or 5 in mine: game forcing, asks for a fit.")
        .available(after_minor_notrump())
        .for_each_suit(SuitRole::Minor)
        .within(SuitRole::Unbid)
        .with_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(|[_, mine]| {
            all(vec![responder_game_force(), any(vec![exactly(mine, 5), at_least(the_other_major(mine), 4)])])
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
        .notes(format!(
            "{length}+ cards in {} major.",
            if partners { "partner's" } else { "the other" }
        ))
        .available(after(Role::Opener, &["new minor forcing"]))
        .for_each_suit(role)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(move |suit| at_least(suit, length))
}

/// The NMF answers: three of partner's major or four of the other
#[must_use]
pub fn nmf_answers() -> Vec<SuitedNode> {
    vec![nmf_answer("NMF: three-card support", true), nmf_answer("NMF: other major", false)]
}

/// 2NT over NMF: neither major works
#[must_use]
pub fn nmf_no_major() -> FixedNode {
    GenericNode::new("NMF: no major")
        .notes("Neither three cards in partner's major nor four in the other.")
        .available(after(Role::Opener, &["new minor forcing"]))
        .bid(2, Strain::Notrump)
        .when(always())
}

const NMF_ANSWERS: [&str; 2] = ["NMF: three-card support", "NMF: other major"];

/// 4 of a major with a fit, after any answer: even 2NT can prove one
#[must_use]
pub fn nmf_game_in_the_fit() -> SuitedNode {
    GenericNode::new("NMF: game in the fit")
        .notes("A fit in a major, from what opener showed: game.")
        .available(after(Role::Responder, &["NMF: three-card support", "NMF: other major", "NMF: no major"]))
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        .to_play(GAME)
}

/// 3NT: the major opener showed doesn't fit, or opener showed none
#[must_use]
pub fn nmf_notrump_game() -> FixedNode {
    GenericNode::new("NMF: notrump game")
        .notes("No fit in what opener showed: 3NT. Opener may still correct to the other major.")
        .available(after(Role::Responder, &["NMF: three-card support", "NMF: other major", "NMF: no major"]))
        .bid(3, Strain::Notrump)
        .when(always())
}

/// Over 3NT, 4♠: opener showed hearts, the lower major, and also holds spades
///
/// Opener only ever shows the lower major with both, so the correction is
/// always to spades; 3NT says hearts don't fit, so spades must.
#[must_use]
pub fn nmf_correct_to_spades() -> FixedNode {
    GenericNode::new("NMF: spades after all")
        .notes("Opener showed hearts and holds spades; 3NT says spades fit.")
        .available(after(Role::Opener, &["NMF: notrump game"]))
        .bid(4, Strain::Spades)
        .when(fit(Suit::Spades))
        .to_play(GAME)
}

// ---------------------------------------------------------------------------

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = vec![
        raise_to_two().into(),
        opener_invites().into(),
        opener_game_in_the_fit().into(),
        responder_invites().into(),
        responder_game_in_the_fit().into(),
        opener_accepts().into(),
        responder_accepts().into(),
        balanced_minimum().into(),
        second_suit().into(),
        rebid_the_major().into(),
        invite().into(),
        five_five().into(),
        five_five_game().into(),
        five_five_notrump().into(),
        notrump_invite().into(),
        accepts_notrump_invite().into(),
        strong_notrump_rebid().into(),
        strong_notrump_support().into(),
        strong_notrump_relay().into(),
        relay_six_cards().into(),
        relay_second_suit().into(),
        minor_notrump_rebid().into(),
        minor_two_notrump_rebid().into(),
        minor_second_suit().into(),
        minor_second_suit_jump().into(),
        minor_rebid().into(),
        minor_jump_rebid().into(),
        minor_two_notrump_game().into(),
        minor_two_notrump_notrump().into(),
        new_minor_forcing().into(),
        nmf_no_major().into(),
        nmf_game_in_the_fit().into(),
        nmf_notrump_game().into(),
        nmf_correct_to_spades().into(),
    ];
    nodes.extend(nmf_answers().into_iter().map(GenericNode::from));
    nodes
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::prefer("a second suit before rebidding the major", &["1M-1NT: second suit"], &["1M-1NT: rebid the major"]),
        Discriminator::prefer("five-five before 2NT", &["1M-1NT: five-five game force"], &["1M-1NT: 2NT"]),
        Discriminator::prefer("a fit before notrump over five-five", &["five-five: game in a fit"], &["five-five: 3NT"]),
        Discriminator::prefer("a fit before notrump over 2NT", &["1m-1y-2NT: game in a fit"], &["1m-1y-2NT: 3NT"]),
        Discriminator::prefer("support before the relay", &["2NT: three-card support"], &["2NT: relay"]),
        Discriminator::prefer("six cards before a second suit", &["relay: six-card major"], &["relay: second suit"]),
        Discriminator::in_order(&[
            "raise to two in a fit",
            "opener invites in a fit",
            "opener bids game in a fit",
            "1m-1y: 1NT",
            "1m-1y: 2NT",
            "1m-1y: second suit",
            "1m-1y: second suit jump",
            "1m-1y: rebid the minor",
            "1m-1y: jump in the minor",
        ])
        .named("1m-1y: a fit, then notrump, then a second suit, then the minor"),
        // Not in Leo's notes: six cards make the fit certain, so they raise it.
        Discriminator::prefer(
            "a known fit before new minor forcing",
            &["responder invites in a fit", "responder bids game in a fit"],
            &["new minor forcing"],
        ),
        Discriminator::new("the lower major that works", &NMF_ANSWERS, |x, y| match (x.call, y.call) {
            (Call::Bid(x), Call::Bid(y)) if x < y => always(),
            _ => never(),
        }),
        Discriminator::prefer("a major before notrump", &NMF_ANSWERS, &["NMF: no major"]),
        Discriminator::prefer("the fit before notrump", &["NMF: game in the fit"], &["NMF: notrump game"]),
    ]
}
