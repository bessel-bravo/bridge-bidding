//! DONT: overcalls over their bids that show no suit (agreed 2026-12-29,
//! `notes/dont.md`): 1NT, 2NT, a strong 2♣ and its 2♦ and 2NT, and the
//! multi's 2NT.
//!
//! | Call | Shows | TP |
//! |---|---|---|
//! | X | one suit, 6+ | 11+, +3 a level partner's relay goes above two |
//! | a suit, cheapest | 5+ of it and 4+ of a higher suit | 11+, +3 a level above two |
//! | spades, cheapest | 6+ spades | 8-10, +3 a level above two |
//!
//! d* moves every minimum (the overcalling stage).  The advancer relays
//! over X (the cheapest bid: pass or correct), asks for the second suit over
//! a two-suiter (the cheapest bid: pass or correct), asks with 2NT (12+), or
//! bids a 6+ suit of its own to play.

use crate::abstractions::vocabulary::{at_least, points};
use crate::constraint::{Pred, all, always, any, never};
use crate::system::adjust::Cost;
use crate::system::author::{Discriminator, FixedNode, Forcing, GenericNode, PassKind, SUIT, SuitDiscriminator, SuitRole, SuitedNode};
use crate::system::available::{
    Available, after, contract_below, has_acted, last_bid_was, last_call_was, role,
};
use crate::system::view::{Role, Stage, Who};
use contract_bridge::{Strain, Suit};

/// The node 'DONT: double', one suit
pub const DONT_DOUBLE: &str = "DONT: double, one suit";
/// The node 'DONT: two-suiter', the suit bid and a higher one
pub const DONT_TWO_SUITER: &str = "DONT: two-suiter";
/// The node 'DONT: six spades'
pub const DONT_SPADES: &str = "DONT: six spades";
/// The node 'DONT: relay', the advancer's cheapest bid over X
pub const DONT_RELAY: &str = "DONT: relay";
/// The node 'DONT: which second suit', the advancer's cheapest bid over a two-suiter
pub const DONT_PREFERENCE: &str = "DONT: which second suit";
/// The node 'DONT: 2NT ask'
pub const DONT_ASK: &str = "DONT: 2NT ask";
/// The node 'DONT: advancer's own suit'
pub const DONT_ADVANCER_SUIT: &str = "DONT: advancer's own suit";
/// The node 'DONT: pass the suit shown'
pub const DONT_ADVANCER_PASS: &str = "DONT: pass the suit shown";
/// The node 'DONT: pass the relay', holding the relay suit
pub const DONT_PASS_THE_RELAY: &str = "DONT: pass the relay";
/// The node 'DONT: my suit', correcting the relay
pub const DONT_MY_SUIT: &str = "DONT: my suit";
/// The node 'DONT: pass the second suit'
pub const DONT_PASS_THE_SECOND_SUIT: &str = "DONT: pass the second suit";
/// The node 'DONT: my second suit', correcting the preference
pub const DONT_MY_SECOND_SUIT: &str = "DONT: my second suit";
/// The node 'DONT ask: six, minimum'
pub const DONT_SIX_MINIMUM: &str = "DONT ask: six, minimum";
/// The node 'DONT ask: six-card minor, maximum' (3NT)
pub const DONT_SIX_MINOR_MAXIMUM: &str = "DONT ask: six-card minor, maximum";
/// The node 'DONT ask: six-card major, maximum' (4M)
pub const DONT_SIX_MAJOR_MAXIMUM: &str = "DONT ask: six-card major, maximum";
/// The node 'DONT ask: two-suiter, minimum' (3♣)
pub const DONT_TWO_SUITER_MINIMUM: &str = "DONT ask: two-suiter, minimum";
/// The node 'DONT ask: two-suiter, maximum' (the second suit)
pub const DONT_TWO_SUITER_MAXIMUM: &str = "DONT ask: two-suiter, maximum";

/// The overcalls, for the menus that follow them
pub const DONT_OVERCALLS: [&str; 3] = [DONT_DOUBLE, DONT_TWO_SUITER, DONT_SPADES];

/// The ask's minimum and the answers' maximum-minimum line
const ASK_POINTS: u8 = 12;
const MAXIMUM: u8 = 13;

/// The suits ranking above this one
fn higher(suit: Suit) -> Vec<Suit> {
    Suit::ASC.into_iter().filter(|other| *other > suit).collect()
}

/// 4+ in a suit ranking above this one
fn higher_four(suit: Suit) -> Pred {
    let suits = higher(suit);
    if suits.is_empty() { never() } else { any(suits.into_iter().map(|other| at_least(other, 4)).collect()) }
}

/// Defending their suitless bids, our side silent
fn overcalling() -> Available {
    role(Role::Overcaller)
        .and(!has_acted(Who::Me))
        .and(!has_acted(Who::Partner))
        .and(super::overcalls::over_no_suit_shown())
        .and(contract_below("3NT"))
}

/// X: one 6+ suit, 11+ (spades 11+ too: 8-10 bid them)
#[must_use]
pub fn dont_double() -> FixedNode {
    GenericNode::new(DONT_DOUBLE)
        .stage(Stage::Overcalling)
        .notes("11+ TP with one six-card or longer suit: partner relays to the cheapest suit, and I pass or correct.")
        .available(overcalling())
        .double()
        .when(any(Suit::ASC.into_iter().map(|suit| at_least(suit, 6)).collect()))
        // Not marked forcing: the advancer's relay takes every other hand.
        .strength(11.., Cost::Advance)
}

/// A suit, cheapest: 5+ of it and 4+ of a higher suit
#[must_use]
pub fn dont_two_suiter() -> SuitedNode {
    GenericNode::new(DONT_TWO_SUITER)
        .stage(Stage::Overcalling)
        .notes("11+ TP with five or more of the suit bid and four or more of a higher one, cheapest: 3 more a level above two.")
        .available(overcalling())
        .for_each_suit(SuitRole::Except(Suit::Spades))
        .within(SuitRole::CheapestAtMost(3))
        .bid_cheapest(SUIT)
        .when(|suit| all(vec![at_least(suit, 5), higher_four(suit)]))
        .strength(11.., Cost::Above(2))
}

/// Spades, cheapest: 6+, 8-10
#[must_use]
pub fn dont_spades() -> FixedNode {
    GenericNode::new(DONT_SPADES)
        .stage(Stage::Overcalling)
        .notes("8-10 TP with six or more spades, cheapest: 3 more a level above two. With 11+, double first.")
        // At the 3 level the price leaves no 8-10.
        .available(overcalling().and(contract_below("2S")))
        .bid_cheapest(Strain::Spades)
        .when(at_least(Suit::Spades, 6))
        .strength(8..=10, Cost::Above(2))
}

// The advancer

/// Partner's DONT bid, opener's partner passed
fn advancing(nodes: &[&str]) -> Available {
    let partners = nodes.iter().fold(None, |so_far: Option<Available>, node| {
        let this = last_call_was(Who::Partner, node);
        Some(match so_far {
            Some(earlier) => earlier.or(this),
            None => this,
        })
    });
    // The opponent after partner passed: over X it's partner's double still,
    // over a bid the contract is still ours (2♣ P 2♦ X P ?, say, though
    // three players have acted).
    let undisturbed = crate::system::available::partner_just_doubled().or(!crate::system::available::their_contract());
    role(Role::Advancer).and(!has_acted(Who::Me)).and(undisturbed).and(partners.expect("some nodes"))
}

/// The cheapest bid over X: asks for the suit
#[must_use]
pub fn relay() -> SuitedNode {
    GenericNode::new(DONT_RELAY)
        .stage(Stage::CompetitiveSupport)
        .notes("The cheapest bid over the double: partner passes holding the suit, else bids it.")
        .available(advancing(&[DONT_DOUBLE]))
        .for_each_suit(SuitRole::Cheapest)
        .bid_cheapest(SUIT)
        .when(|_| always())
        .artificial()
}

/// The cheapest bid over a two-suiter: asks for the second suit, with
/// 4+ in every suit it can be, or 3+ in each and at most one of partner's
#[must_use]
pub fn preference() -> SuitedNode {
    GenericNode::new(DONT_PREFERENCE)
        .stage(Stage::CompetitiveSupport)
        .notes("The cheapest bid over the two-suiter, with 4+ in every suit that can be partner's second, or 3+ in each and at most one of partner's first: partner passes or corrects to the second suit.")
        .available(advancing(&[DONT_TWO_SUITER]))
        .for_each_suit(SuitRole::Cheapest)
        .bid_cheapest(SUIT)
        .when_seen(|view, _, _| {
            let Some(first) = view.partner_suits.first().copied() else {
                return never();
            };
            let seconds = higher(first);
            any(vec![
                all(seconds.iter().map(|suit| at_least(*suit, 4)).collect()),
                all(seconds.iter().map(|suit| at_least(*suit, 3)).chain([crate::constraint::not(at_least(first, 2))]).collect()),
            ])
        })
}

/// 2NT: 12+, asking (over X or a two-suiter)
#[must_use]
pub fn ask() -> FixedNode {
    GenericNode::new(DONT_ASK)
        .stage(Stage::CompetitiveSupport)
        .notes(format!("{ASK_POINTS}+ TP: asks partner's suit and strength."))
        .available(advancing(&[DONT_DOUBLE, DONT_TWO_SUITER]).and(contract_below("2NT")))
        .bid(2, Strain::Notrump)
        .when(points(ASK_POINTS..))
        .artificial()
        .forcing(Forcing::OneRound)
}

/// A 6+ suit of my own, cheapest, to play (not the relay call)
#[must_use]
pub fn advancer_suit() -> SuitedNode {
    GenericNode::new(DONT_ADVANCER_SUIT)
        .stage(Stage::CompetitiveSupport)
        .notes("Six or more of my own, cheapest, to play.")
        .available(advancing(&DONT_OVERCALLS))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::NotCheapest)
        .within(SuitRole::CheapestAtMost(3))
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 6))
        .discriminate_suits(vec![SuitDiscriminator::longest(), SuitDiscriminator::cheapest()])
}

/// Pass the two-suiter or the spades, to play
#[must_use]
pub fn advancer_pass() -> FixedNode {
    GenericNode::new(DONT_ADVANCER_PASS)
        .stage(Stage::CompetitiveSupport)
        .notes("Partner's suit will do: pass.")
        .available(advancing(&[DONT_TWO_SUITER, DONT_SPADES]))
        .pass(PassKind::ToPlay)
        .when(always())
}

// The overcaller again

/// After partner's relay: pass holding its suit
#[must_use]
pub fn pass_the_relay() -> SuitedNode {
    GenericNode::new(DONT_PASS_THE_RELAY)
        .stage(Stage::Messy)
        .notes("Six or more of the relay's suit: pass.")
        .available(after(Role::Overcaller, &[DONT_RELAY]))
        .for_each_suit(SuitRole::PartnerLast)
        .pass(PassKind::ToPlay)
        .when(|suit| at_least(suit, 6))
}

/// After partner's relay: my six-card suit, cheapest
#[must_use]
pub fn my_suit() -> SuitedNode {
    GenericNode::new(DONT_MY_SUIT)
        .stage(Stage::Messy)
        .notes("My six-card suit, cheapest.")
        .available(after(Role::Overcaller, &[DONT_RELAY]))
        .for_each_suit(SuitRole::Any)
        .within(SuitRole::CheapestAtMost(3))
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 6))
        .discriminate_suits(vec![SuitDiscriminator::longest(), SuitDiscriminator::cheapest()])
}

/// After partner's preference: pass holding its suit as the second
#[must_use]
pub fn pass_the_second_suit() -> SuitedNode {
    GenericNode::new(DONT_PASS_THE_SECOND_SUIT)
        .stage(Stage::Messy)
        .notes("Four or more of the preference's suit, my second: pass.")
        .available(after(Role::Overcaller, &[DONT_PREFERENCE]))
        .for_each_suit(SuitRole::PartnerLast)
        .pass(PassKind::ToPlay)
        .when(|suit| at_least(suit, 4))
}

/// After partner's preference: my second suit, cheapest
#[must_use]
pub fn my_second_suit() -> SuitedNode {
    GenericNode::new(DONT_MY_SECOND_SUIT)
        .stage(Stage::Messy)
        .notes("My second suit (four or more, above the first), cheapest.")
        .available(after(Role::Overcaller, &[DONT_PREFERENCE]))
        // Diamonds are always the preference itself (over clubs).
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .within(SuitRole::CheapestAtMost(3))
        .bid_cheapest(SUIT)
        .when_seen(|view, suit, _| match view.own_suits.first() {
            Some(first) if suit > *first => at_least(suit, 4),
            _ => never(),
        })
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

/// Answering the ask after X
fn asked_after_double() -> Available {
    after(Role::Overcaller, &[DONT_ASK]).and(last_call_was(Who::Me, DONT_DOUBLE))
}

/// Answering the ask after a two-suiter
fn asked_after_two_suiter() -> Available {
    after(Role::Overcaller, &[DONT_ASK]).and(last_bid_was(Who::Me, DONT_TWO_SUITER))
}

/// Over the ask after X: the six-card suit at 3, minimum
#[must_use]
pub fn six_minimum() -> SuitedNode {
    GenericNode::new(DONT_SIX_MINIMUM)
        .stage(Stage::Messy)
        .notes(format!("Six or more of the suit, up to {} TP.", MAXIMUM - 1))
        .available(asked_after_double())
        .for_each_suit(SuitRole::Any)
        .bid(3, SUIT)
        .when(|suit| all(vec![at_least(suit, 6), points(..MAXIMUM)]))
}

/// Over the ask after X: 3NT, a six-card minor, maximum
#[must_use]
pub fn six_minor_maximum() -> FixedNode {
    GenericNode::new(DONT_SIX_MINOR_MAXIMUM)
        .stage(Stage::Messy)
        .notes(format!("A six-card minor, {MAXIMUM}+ TP."))
        .available(asked_after_double())
        .bid(3, Strain::Notrump)
        .when(all(vec![any(vec![at_least(Suit::Clubs, 6), at_least(Suit::Diamonds, 6)]), points(MAXIMUM..)]))
        .artificial()
}

/// Over the ask after X: 4 of the six-card major, maximum
#[must_use]
pub fn six_major_maximum() -> SuitedNode {
    GenericNode::new(DONT_SIX_MAJOR_MAXIMUM)
        .stage(Stage::Messy)
        .notes(format!("A six-card major, {MAXIMUM}+ TP: game in it."))
        .available(asked_after_double())
        .for_each_suit(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| all(vec![at_least(suit, 6), points(MAXIMUM..)]))
}

/// Over the ask after a two-suiter: 3♣, minimum
#[must_use]
pub fn two_suiter_minimum() -> FixedNode {
    GenericNode::new(DONT_TWO_SUITER_MINIMUM)
        .stage(Stage::Messy)
        .notes(format!("Up to {} TP: partner bids up the line to find the second suit, or 3NT.", MAXIMUM - 1))
        .available(asked_after_two_suiter())
        .bid(3, Strain::Clubs)
        .when(points(..MAXIMUM))
        .artificial()
}

/// Over the ask after a two-suiter: the second suit at 3, maximum
#[must_use]
pub fn two_suiter_maximum() -> SuitedNode {
    GenericNode::new(DONT_TWO_SUITER_MAXIMUM)
        .stage(Stage::Messy)
        .notes(format!("{MAXIMUM}+ TP: the second suit (four or more) at 3."))
        .available(asked_after_two_suiter())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Except(Suit::Clubs))
        .bid(3, SUIT)
        .when_seen(|view, suit, _| match view.own_suits.first() {
            Some(first) if suit > *first => all(vec![at_least(suit, 4), points(MAXIMUM..)]),
            _ => never(),
        })
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
}

// Our defence: the standard menus once they show a suit (the shared first
// answers, open to our 1NT), plus the takeout double

/// The node 'over DONT: takeout double'
pub const DONT_TAKEOUT_DOUBLE: &str = "over DONT: takeout double";

/// X over their DONT suit: 3+ in every other suit, priced as the negative
/// double: 8+ up to 2♦, 11+ from 2♥ (agreed 2026-12-29)
#[must_use]
pub fn takeout_double() -> FixedNode {
    // Our 1NT, then their suit (every overcall of it is DONT).
    let shown = crate::system::available::opening_was(crate::blocks::constructive::openings::ONE_NOTRUMP)
        .and(crate::system::available::bid_count(2))
        .and(crate::system::available::their_contract());
    GenericNode::new(DONT_TAKEOUT_DOUBLE)
        .stage(Stage::CompetitiveSupport)
        .notes("Over their DONT suit, three or more in every other suit, 8+ TP up to 2♦ and 11+ from 2♥: partner answers as a negative double.")
        .available(role(Role::Responder).and(!has_acted(Who::Me)).and(shown))
        .double()
        .when_seen(|view, _| all(view.unbid_suits().into_iter().map(|suit| at_least(suit, 3)).collect()))
        // As the negative double (2026-12-29): 8+ up to 2♦, 11+ from 2♥.
        .strength_priced(8.., Cost::Rank)
        .contested()
}

/// Every DONT node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        dont_double().into(),
        dont_two_suiter().into(),
        dont_spades().into(),
        relay().into(),
        preference().into(),
        ask().into(),
        advancer_suit().into(),
        advancer_pass().into(),
        pass_the_relay().into(),
        my_suit().into(),
        pass_the_second_suit().into(),
        my_second_suit().into(),
        six_minimum().into(),
        six_minor_maximum().into(),
        six_major_maximum().into(),
        two_suiter_minimum().into(),
        two_suiter_maximum().into(),
        takeout_double().into(),
    ]
}

/// The order: a two-suiter before X; the ask, then my own suit, then the
/// relay or preference; passing the relay's suit before correcting
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::in_order(&[DONT_TWO_SUITER, DONT_SPADES, DONT_DOUBLE]).named("DONT: a two-suiter, six spades, then X"),
        Discriminator::in_order(&[DONT_ASK, DONT_ADVANCER_SUIT, DONT_RELAY, DONT_PREFERENCE, DONT_ADVANCER_PASS])
            .named("DONT advancer: the ask, my suit, the relay or preference, pass"),
        Discriminator::in_order(&[DONT_PASS_THE_RELAY, DONT_MY_SUIT]).named("DONT: pass the relay's suit, else mine"),
        Discriminator::in_order(&[DONT_PASS_THE_SECOND_SUIT, DONT_MY_SECOND_SUIT])
            .named("DONT: pass the second suit, else mine"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(), discriminators())
}
