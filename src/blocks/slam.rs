//! Slam: a toy key-card ask, the first block in the slam layer (agreed
//! 2026-12-08).
//!
//! The condition is a stand-in: 28+ TP between us proven, a major both of
//! us have shown 8+ cards in, and 4 of the 5 key cards (the four aces and
//! the trump king).  TODO: real slam bidding (tricks, controls, the trump
//! queen's use, grand slams, quantitative notrump).
//!
//! - **The ask**, 4NT: in a game-forcing auction or once we've bid game,
//!   with a major agreed, one of us notices 28+ from what partner has shown
//!   and holds at least one key card.  Asking with none is unhandled (TODO): the
//!   hand bids on as if slam weren't there.  Holding one, partner can't hold
//!   all five, so the answers need no step for five.
//! - **The answers** (1430): 5♣ one or four, 5♦ none or three, 5♥ two
//!   without the trump queen, 5♠ two with it.
//! - **The decision**: 6 of the major with 4+ key cards between us, else
//!   back to 5 of it (cheapest: over 5♠ with hearts, that's 6♥ anyway).
//!   Partner's answer is read against my own key cards first (holding two,
//!   5♣ is one), then against what partner has shown: four key cards need
//!   15 TP and three need 11, so a partner who can't hold them is read
//!   low.  If both readings are still possible, the higher, which random
//!   deals with 28+ between us make right 89% of the time at 15 TP and
//!   nearly always above (2026-12-08).
//!
//! Every node here reads the slam layer (`key_cards()`, the slam layer): positions where
//! the ask is on offer are compiled in it, and the line stays there.
//!
//! TODO: asking on private information.  Where the ask is on offer is public
//! (a game force or our game, a major both of us have shown 8+ in), to keep
//! the slam layer small, so some hands that know slam is there can't
//! ask.  For example, ♠AKJ ♥AK876 ♦Q8 ♣QJ7 (20) over partner's multi:
//! 2♦ P 2NT P 3♠ (9-11, six spades) proves 29+ and a spade fit to this
//! hand, but the auction isn't game forcing and its spades are unshown, so
//! it signs off in 4♠; partner, seeing only 15+ opposite, can't ask either.
//! Left for real slam bidding (2026-12-08).

use crate::system::view::Stage;
use crate::abstractions::knowledge::{PairFact, Status};
use crate::abstractions::vocabulary::{key_cards, trump_queen};
use crate::constraint::{Pred, all, always, any, never, not, partnership};
use crate::system::author::{Authored, Discriminator, Forcing, GenericNode, PassKind, SUIT, SuitRole, SuitedNode};
use crate::system::available::{
    Available, agreed_major, competitive, contract_below, game_forced, has_bid, last_bid_was, last_bid_was_any, our_game, role,
    slam_possible,
};
use crate::system::view::{AuctionView, Role, Who};
use contract_bridge::auction::Call;
use contract_bridge::{Strain, Suit};

/// The node 'key cards: 1 or 4'
pub const KEY_CARDS_ONE_OR_FOUR: &str = "key cards: 1 or 4";
/// The node 'key cards: 0 or 3'
pub const KEY_CARDS_0_OR_THREE: &str = "key cards: 0 or 3";
/// The node 'key cards: 2 without the queen'
pub const KEY_CARDS_TWO_WITHOUT_THE_QUEEN: &str = "key cards: 2 without the queen";
/// The node 'key cards: 2 with the queen'
pub const KEY_CARDS_TWO_WITH_THE_QUEEN: &str = "key cards: 2 with the queen";

/// The node 'key cards: slam'
pub const KEY_CARDS_SLAM: &str = "key cards: slam";
/// The node 'key cards: sign off'
pub const KEY_CARDS_SIGN_OFF: &str = "key cards: sign off";
/// The node 'key cards: pass the answer in 5 of the major'
pub const KEY_CARDS_PASS: &str = "key cards: pass 5 of the major";

/// The ask's node name, for other blocks to follow
pub const ASK: &str = "key card ask";

/// Combined total points the toy asks with
pub const SLAM_HCP: u8 = 28;

/// The answers' node names: 5♣, 5♦, 5♥, 5♠
pub const ANSWERS: [&str; 4] =
    [KEY_CARDS_ONE_OR_FOUR, KEY_CARDS_0_OR_THREE, KEY_CARDS_TWO_WITHOUT_THE_QUEEN, KEY_CARDS_TWO_WITH_THE_QUEEN];

/// Where the ask can be made: our uncontested auction, both of us having
/// bid, below 4NT, in a game-forcing auction or once we've bid game, with a
/// major agreed and 28 between us possible (agreed 2026-12-08)
fn asking() -> Available {
    role(Role::Opener)
        .or(role(Role::Responder))
        .and(!competitive())
        .and(has_bid(Who::Me))
        .and(has_bid(Who::Partner))
        .and(contract_below("4NT"))
        .and(game_forced().or(our_game()))
        .and(agreed_major())
        .and(slam_possible(SLAM_HCP))
}

fn combined(hcp: u8) -> Pred {
    partnership(PairFact::CombinedPoints(hcp), Status::Proven)
}

/// 4NT: 28+ between us proven, a major agreed, and a key card
#[must_use]
pub fn key_card_ask() -> SuitedNode {
    GenericNode::new(ASK)
        .stage(Stage::Continuation)
        .notes(format!(
            "{SLAM_HCP}+ TP between us, a major we've both shown, and at least one key card: asks how many key \
             cards partner holds (1430). TODO: asking with none."
        ))
        .available(asking())
        .for_each_suit(SuitRole::AgreedMajor)
        .bid(4, Strain::Notrump)
        .when(|trumps| all(vec![combined(SLAM_HCP), key_cards(trumps, &[1, 2, 3, 4, 5])]))
        .forcing(Forcing::OneRound)
        .artificial()
        .key_cards()
}

/// One answer: this strain, these key-card counts, and the queen if it says
fn answer(name: &'static str, strain: Strain, counts: &'static [u8], queen: Option<bool>) -> SuitedNode {
    let node = GenericNode::new(name)
        .stage(Stage::Continuation)
        .notes(format!("Answering the key-card ask: {}.", name.trim_start_matches("key cards: ")))
        .available(last_bid_was(Who::Partner, ASK))
        .for_each_suit(SuitRole::AgreedMajor)
        .bid(5, strain)
        .when(move |trumps| {
            let count = key_cards(trumps, counts);
            match queen {
                Some(true) => all(vec![count, trump_queen(trumps)]),
                Some(false) => all(vec![count, not(trump_queen(trumps))]),
                None => count,
            }
        });
    // The asker places the contract: 5♣ and 5♦ are never passed.  5♥ and 5♠
    // are passed when they're our major and the key cards are missing.
    let node = if matches!(strain, Strain::Clubs | Strain::Diamonds) { node.forcing(Forcing::OneRound) } else { node };
    node.artificial().key_cards()
}

/// The 1430 answers.  Five key cards join 5♣: the asker holds one, so five
/// can't happen, but each hand's possible holdings don't know that.
#[must_use]
pub fn answers() -> Vec<SuitedNode> {
    vec![
        answer(ANSWERS[0], Strain::Clubs, &[1, 4, 5], None),
        answer(ANSWERS[1], Strain::Diamonds, &[0, 3], None),
        answer(ANSWERS[2], Strain::Hearts, &[2], Some(false)),
        answer(ANSWERS[3], Strain::Spades, &[2], Some(true)),
    ]
}

/// The fewest HCP holding this many key cards: the aces, and the king for the fifth
const fn fewest_hcp(key_cards: u8) -> u8 {
    if key_cards == 0 { 0 } else { 4 * key_cards - 1 }
}

/// What I read partner's answer as, holding `mine` key cards
///
/// Exact first: the readings partner's possible hands allow, with mine
/// (five between us at most).  Of two, the higher if partner's shown HCP
/// can hold it, else the lower.
fn reading(view: &AuctionView<'_>, trumps: Suit, mine: u8) -> u8 {
    let possible: Vec<u8> = view
        .values(Who::Partner, |state| state.key_cards(trumps))
        .into_iter()
        .filter(|theirs| theirs + mine <= 5)
        .collect();
    let most_hcp = view.ranges(Who::Partner).map_or(0, |(hcp, _)| hcp.1);
    match possible.as_slice() {
        [] => 0,
        [only] => *only,
        [low, .., high] => {
            if most_hcp >= fewest_hcp(*high) {
                *high
            } else {
                *low
            }
        }
    }
}

/// The hands that bid slam: 4+ key cards between us, partner's answer read
fn slam(view: &AuctionView<'_>, trumps: Suit) -> Pred {
    any((0..=5).filter(|mine| mine + reading(view, trumps, *mine) >= 4).map(|mine| key_cards(trumps, &[mine])).collect())
}

fn deciding() -> Available {
    let answered = last_bid_was_any(Who::Partner, &ANSWERS);
    answered.and(last_bid_was(Who::Me, ASK))
}

/// 6 of the major: 4+ key cards between us
#[must_use]
pub fn slam_bid() -> SuitedNode {
    GenericNode::new(KEY_CARDS_SLAM)
        .stage(Stage::Continuation)
        .notes("Four or more key cards between us, reading partner's answer: 6 of the major.  Over 5♠ with hearts, 6♥ whatever the count: the cheapest way back.")
        .available(deciding())
        .for_each_suit(SuitRole::AgreedMajor)
        .bid(6, SUIT)
        .when_seen(|view, trumps, _| {
            if answer_against_trumps(view, trumps).is_gt() { always() } else { slam(view, trumps) }
        })
        .key_cards()
}

/// Where partner's answer stands against 5 of the major: below it (sign
/// off there), at it (pass), or above it (5♠ with hearts: 6♥ is forced)
fn answer_against_trumps(view: &AuctionView<'_>, trumps: Suit) -> core::cmp::Ordering {
    match view.last_call() {
        Some((Who::Partner, Call::Bid(bid))) => bid.strain.cmp(&Strain::from(trumps)),
        _ => core::cmp::Ordering::Less,
    }
}

/// Back to the major, cheapest: fewer than 4 key cards between us
#[must_use]
pub fn sign_off() -> SuitedNode {
    GenericNode::new(KEY_CARDS_SIGN_OFF)
        .stage(Stage::Continuation)
        .notes(
            "Fewer than four key cards between us: back to 5 of the major (after 5♦ with spades, 5♠; over 5♠ with \
             hearts, 6♥ is forced). Over an answer in 5 of the major itself, pass instead.",
        )
        .available(deciding())
        .for_each_suit(SuitRole::AgreedMajor)
        .bid(5, SUIT)
        .when_seen(|view, trumps, _| {
            if answer_against_trumps(view, trumps).is_lt() { not(slam(view, trumps)) } else { never() }
        })
        .key_cards()
}

/// Pass: the answer is 5 of the major, and fewer than 4 key cards between us
#[must_use]
pub fn pass_the_answer() -> SuitedNode {
    GenericNode::new(KEY_CARDS_PASS)
        .stage(Stage::Continuation)
        .notes("Fewer than four key cards between us, and partner's answer is 5 of the major: pass it.")
        .available(deciding())
        .for_each_suit(SuitRole::AgreedMajor)
        .pass(PassKind::ToPlay)
        .when_seen(|view, trumps, _| {
            if answer_against_trumps(view, trumps).is_eq() { not(slam(view, trumps)) } else { never() }
        })
        .key_cards()
}

/// Every node here
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = vec![key_card_ask().into()];
    nodes.extend(answers().into_iter().map(GenericNode::from));
    nodes.extend([slam_bid().into(), sign_off().into(), pass_the_answer().into()]);
    nodes
}

/// The ask comes before anything else on offer
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![Discriminator::first("a key-card ask before anything else", &[ASK])]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(nodes(), discriminators())
}
