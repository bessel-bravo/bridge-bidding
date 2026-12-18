//! Responses to any one-level suit opening: new suits and pre-empts, and the
//! discriminators that make responder look for a major fit first.
//!
//! Each node is available to responder's first bid after partner opened one
//! of a suit (a major or minor opening).  The 1-over-1 is split by whether the
//! suit is a major, because the preferences treat the two differently.

use crate::system::view::Stage;
use crate::system::author::{
    BidProperty, Discriminator, FixedNode, Forcing, GenericNode, MAJORS, SUIT, SuitDiscriminator, SuitRole,
    SuitedNode, confirms_fit, longest_then_better_minor, longest_then_higher, proposes_fit,
};
use crate::system::available::{Available, has_bid, opening_bid, opening_was, passed_hand, role};
use super::openings::has_opening_length;
use super::strength::Bands;
use crate::system::view::{Role, Who};
use crate::abstractions::vocabulary::{at_least, exactly};
use crate::constraint::{all, any, never};
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::openings::{MAJOR_OPENING, MINOR_OPENING};
use crate::blocks::constructive::major_responses::{FORCING_NOTRUMP, JACOBY, JUMP_RAISE, SINGLE_RAISE, SPLINTER};
use crate::blocks::constructive::minor_responses::{INVERTED_MINOR, MINOR_JUMP_RAISE, NOTRUMP_OVER_A_MINOR};
use crate::blocks::constructive::passed_hand::PASSED_HAND_TWO_NT;
use crate::blocks::constructive::minor_responses::TWO_NT_OVER_A_MINOR;
use crate::blocks::constructive::passed_hand::DRURY_THREE_M;
use crate::blocks::constructive::passed_hand::DRURY_TWO_CLUBS;
use crate::blocks::constructive::passed_hand::DRURY_TWO_DIAMONDS;
use crate::blocks::constructive::passed_hand::DRURY_TWO_M;

/// The node 'major 1-over-1'
pub const MAJOR_ONE_OVER_ONE: &str = "major 1-over-1";

/// The node 'invitational jump'
pub const INVITATIONAL_JUMP: &str = "invitational jump";

/// The node 'pre-emptive major', for other blocks to follow
pub const PREEMPTIVE_MAJOR: &str = "pre-emptive major";
/// The node '2-over-1', for other blocks to follow
pub const TWO_OVER_ONE_RESPONSE: &str = "2-over-1";
/// The node '2♦ over 1♣', for other blocks to follow
pub const TWO_DIAMONDS_OVER_CLUBS: &str = "2♦ over 1♣";

/// Responder's first bid, after partner opened one of a suit
#[must_use]
pub fn first_response_to_one_of_a_suit() -> Available {
    role(Role::Responder)
        .and(opening_was(MAJOR_OPENING).or(opening_was(MINOR_OPENING)))
        .and(!has_bid(Who::Me))
}

/// With equal length: the lower-ranking suit with exactly four, the higher with five or more
///
/// Runs after "longest suit", so it only sees suits of equal length: up the
/// line with 4-4, down the line with 5-5.
#[must_use]
pub fn four_up_five_down() -> SuitDiscriminator {
    SuitDiscriminator::new("4-4: lower first; 5-5: higher first", |x, y| {
        if x < y { exactly(x, 4) } else { at_least(x, 5) }
    })
}

fn one_over_one(bands: Bands, name: &str, notes: &str, suits: SuitRole) -> SuitedNode {
    let response = bands.response();
    GenericNode::new(name)
        .stage(Stage::Responding)
        .notes(format!("{response} HCP {notes}"))
        .available(first_response_to_one_of_a_suit())
        .for_each_suit(SuitRole::AboveOpening)
        .within(suits)
        .bid(1, SUIT)
        .when(move |suit| all(vec![response.hands(), at_least(suit, 4)]))
        .forcing(Forcing::OneRound)
}

/// 1 of a major ranking above the opening suit: 6+, 4+ cards
#[must_use]
pub fn major_one_over_one(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    one_over_one(
        bands,
        MAJOR_ONE_OVER_ONE,
        "and 4+ cards in a major ranking above the opening suit, bid at the 1 level. \
         The longest major first; with 4-4, hearts; with 5-5, spades.",
        SuitRole::Major,
    )
    .discriminate_suits(vec![SuitDiscriminator::longest(), four_up_five_down()])
}

/// 1 of a minor ranking above the opening suit, which is only 1♦ over 1♣: 6+, 4+ cards
#[must_use]
pub fn minor_one_over_one(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    one_over_one(
        bands,
        MINOR_ONE_OVER_ONE,
        "and 4+ cards in a minor ranking above the opening suit, bid at the 1 level: only 1♦ over 1♣.",
        SuitRole::Minor,
    )
}

/// 2 of a new suit ranking below the opening suit: 13+, opening length
#[must_use]
pub fn two_over_one(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(TWO_OVER_ONE_RESPONSE)
        .stage(Stage::Responding)
        .notes(format!(
            "{} HCP and opening length in a suit ranking below the opening suit, bid at the 2 level.",
            bands.responder_game_force
        ))
        // Game forcing, so never by a passed hand
        .available(first_response_to_one_of_a_suit().and(!passed_hand(Who::Me)))
        .for_each_suit(SuitRole::BelowOpening)
        .bid(2, SUIT)
        .when(move |suit| all(vec![bands.responder_game_force.hands(), has_opening_length(suit)]))
        // Longest suit, then the better minor as when opening (so 2♦ holds
        // four and 2♣ three), then higher-ranking.  An alternative is the
        // opening preference: a major before a minor, then higher-ranking
        // before longer.  They only differ on 6-5 hands with a long minor and
        // five hearts, which are already wow hands and need their own treatment.
        .discriminate_suits(longest_then_better_minor())
        .forcing(Forcing::Game)
}

/// 2♦ over 1♣: the 2-over-1 when nothing ranks below the opening suit
#[must_use]
pub fn two_diamonds_over_one_club(bands: &Bands) -> FixedNode {
    let bands = *bands;
    GenericNode::new(TWO_DIAMONDS_OVER_CLUBS)
        .stage(Stage::Responding)
        .notes(format!(
            "{} HCP and opening length in diamonds. Plays the part of a 2-over-1, which 1♣ has no room for.",
            bands.responder_game_force
        ))
        .available(first_response_to_one_of_a_suit().and(opening_bid("1C")).and(!passed_hand(Who::Me)))
        .bid(2, Strain::Diamonds)
        // Four diamonds: nothing else to choose between here.
        .when(all(vec![bands.responder_game_force.hands(), at_least(Suit::Diamonds, 4)]))
        .forcing(Forcing::Game)
}

/// A jump to 2 of a major ranking above the opening suit: 5-7, 6+ cards
#[must_use]
pub fn preemptive_major(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(PREEMPTIVE_MAJOR)
        .stage(Stage::Responding)
        .notes(format!(
            "{} HCP and 6+ cards in a major ranking above the opening suit, as a jump to the 2 level. \
             Over 1♣, 2♦ is taken by the 2♦ over 1♣ response, so only majors pre-empt.",
            bands.preemptive_major
        ))
        .available(first_response_to_one_of_a_suit())
        .for_each_suit(SuitRole::AboveOpening)
        .within(SuitRole::Major)
        .bid(2, SUIT)
        .when(move |suit| all(vec![bands.preemptive_major.hands(), at_least(suit, 6)]))
        .discriminate_suits(longest_then_higher())
        .preemptive()
}

/// A jump to 3 in a lower suit: 11-12 with 6+ cards
///
/// 1♥-3♦/3♣, 1♠-3♥/3♦/3♣ and 1♦-3♣.  An alternative would be to show these
/// hands with 2NT; to be refined.
#[must_use]
pub fn invitational_jump(bands: &Bands) -> SuitedNode {
    let bands = *bands;
    GenericNode::new(INVITATIONAL_JUMP)
        .stage(Stage::Responding)
        .notes(format!(
            "{} HCP and 6+ cards in a suit ranking below the opening suit, as a jump to 3. With 6-6, the lower.",
            bands.responder_invite
        ))
        .available(first_response_to_one_of_a_suit())
        .for_each_suit(SuitRole::BelowOpening)
        .bid(3, SUIT)
        .when(move |suit| all(vec![bands.responder_invite.hands(), at_least(suit, 6)]))
        .discriminate_suits(vec![SuitDiscriminator::longest(), SuitDiscriminator::lower_ranking()])
        .invites(crate::system::goal::Goal::NotrumpGame)
}

/// Every response node shared by major and minor openings
#[must_use]
pub fn nodes(bands: &Bands) -> Vec<GenericNode> {
    let bands = *bands;
    vec![
        major_one_over_one(&bands).into(),
        minor_one_over_one(&bands).into(),
        two_over_one(&bands).into(),
        two_diamonds_over_one_club(&bands).into(),
        preemptive_major(&bands).into(),
        invitational_jump(&bands).into(),
    ]
}

/// Every first response to one of a suit, for discriminators spanning them all
pub const FIRST_RESPONSES: [&str; 21] = [
    MAJOR_ONE_OVER_ONE,
    MINOR_ONE_OVER_ONE,
    TWO_OVER_ONE_RESPONSE,
    TWO_DIAMONDS_OVER_CLUBS,
    PREEMPTIVE_MAJOR,
    INVITATIONAL_JUMP,
    SINGLE_RAISE,
    JUMP_RAISE,
    FORCING_NOTRUMP,
    JACOBY,
    SPLINTER,
    INVERTED_MINOR,
    MINOR_JUMP_RAISE,
    NOTRUMP_OVER_A_MINOR,
    TWO_NT_OVER_A_MINOR,
    "3NT over a minor",
    DRURY_TWO_M,
    DRURY_TWO_CLUBS,
    DRURY_TWO_DIAMONDS,
    DRURY_THREE_M,
    PASSED_HAND_TWO_NT,
];

/// 1NT forcing with three or more cards in opener's major
///
/// It's forcing, so responder will show the fit next turn: that ranks it
/// between confirming a fit and proposing one.
#[must_use]
pub fn forcing_notrump_with_support() -> BidProperty {
    BidProperty::of_hands("1NT forcing with support", |bound| match (bound.node.as_str(), bound.suit()) {
        (FORCING_NOTRUMP, Some(suit)) => at_least(suit, 3),
        _ => never(),
    })
}

/// The node 'minor 1-over-1', for other blocks to follow (1♦ over 1♣)
pub const MINOR_ONE_OVER_ONE: &str = "minor 1-over-1";

/// Walsh: over 1♣, 4+ diamonds and a 4+ major bid 1♦ with game values
///
/// Changed 2026-12-18 (was any strength): below game values the major comes
/// first, so a weak 4♦-4M hand doesn't lose the major fit.
///
/// The user's rule (agreed 2026-12-11): responder returning to the major
/// later is game forcing (1♣-1♦-1♥-2♥), and opener bids a four-card major
/// over 1♦ before 1NT ([`major_games::walsh_major`](super::major_games::walsh_major)).
/// So 1♦ beats the major 1-over-1 and the game-forcing 2♦ (which now denies
/// a major) — but not the pre-emptive jump with 6+ in the major, a weak hand
/// with nothing to come back with.  Placed before "major fit first", which
/// would otherwise bid the major.
///
/// The cost: a weak hand (6-10) with four diamonds and four of a major now
/// finds a 4-4 major fit only when opener bids the major; over opener's 1NT
/// or 2♣ it can't show the major below game force.
#[must_use]
pub fn walsh() -> Discriminator {
    let others: Vec<&str> = FIRST_RESPONSES.iter().copied().filter(|node| *node != PREEMPTIVE_MAJOR).collect();
    Discriminator::new("Walsh: 1♦ with diamonds and a major", &others, |x, _| {
        if x.node == MINOR_ONE_OVER_ONE {
            all(vec![Bands::default().responder_game_force(), any(vec![at_least(Suit::Hearts, 4), at_least(Suit::Spades, 4)])])
        } else {
            never()
        }
    })
}

/// Responder looks for a major fit first, then follows Leo's order over a minor
///
/// - Walsh first ([`walsh`]): over 1♣, 4+♦ and a 4+ major bid 1♦.
/// - A bid confirming a major fit beats 1NT forcing with support, which beats
///   one proposing a major fit, which beats any other.
/// - Between proposals, the pre-empt's 6-2 beats a 1-over-1's 4-4.
/// - A splinter beats a jump raise, and an invitational jump beats 1NT
///   forcing and the inverted minor (1♦-3♣ with six clubs and four diamonds).
/// - Over a minor, after all that: 2-over-1, inverted minor, 1-over-1, weak
///   jump raise, then the notrump lines.  TODO: there's room to do better here,
///   with less overlap between these nodes.
///
/// `tests/responses.rs` checks what this should prove: every other response
/// denies the major fits a preferred bid would have shown.
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        walsh(),
        Discriminator::ranked(
            "major fit first",
            &FIRST_RESPONSES,
            vec![confirms_fit(&MAJORS), forcing_notrump_with_support(), proposes_fit(&MAJORS)],
        ),
        Discriminator::prefer("longer proposal first", &[PREEMPTIVE_MAJOR], &[MAJOR_ONE_OVER_ONE]),
        // TODO: decide this by some measure of shape interest instead.
        Discriminator::prefer(
            "splinter before a jump raise",
            &[SPLINTER],
            &[JUMP_RAISE],
        ),
        Discriminator::prefer("invitational jump before 1NT forcing", &[INVITATIONAL_JUMP], &[FORCING_NOTRUMP]),
        // Agreed 2026-11-13: 11-12 with six clubs and four diamonds over 1♦
        // shows the six-card suit and invites, rather than raising.
        Discriminator::prefer("invitational jump before the inverted minor", &[INVITATIONAL_JUMP], &[INVERTED_MINOR]),
        Discriminator::in_order(&[
            TWO_OVER_ONE_RESPONSE,
            TWO_DIAMONDS_OVER_CLUBS,
            INVERTED_MINOR,
            MINOR_ONE_OVER_ONE,
            MINOR_JUMP_RAISE,
            NOTRUMP_OVER_A_MINOR,
            TWO_NT_OVER_A_MINOR,
            "3NT over a minor",
        ])
        .named("Leo's minor order"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(bands: &Bands) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(bands), discriminators())
}
