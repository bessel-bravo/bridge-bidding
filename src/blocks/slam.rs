//! Slam: cue bids and a key-card ask, in the slam layer (the ask agreed
//! 2026-12-08, cue bids 2026-12-13).
//!
//! The bar is 28+ TP between us proven, with a major both of us have shown
//! 8+ cards in.  TODO: real slam bidding (tricks, the trump queen's use,
//! grand slams).
//!
//! - **Cue bids**: with a major agreed and 28+ between us proven, the
//!   cheapest 4-level side suit I hold first- or second-round control in
//!   (A, K, singleton or void).  The cue bid may itself be what proves 28+,
//!   and it forces game: 1♥-1♠-2♠-4♣ with 16+ opposite 12-14.  Skipping a
//!   suit denies control of it.  With hearts agreed 4♠ is a cue bid too,
//!   but not when a side suit is known to be uncontrolled (partner denied
//!   it and I don't hold it).  Partner cues back the same way; 4 of the
//!   major signs off, and stops the cue bidding.  Not over partner's
//!   forcing bid other than a cue bid (Jacoby 2NT asks opener to describe).
//! - **The ask**, 4NT: in a game-forcing auction or once we've bid game,
//!   with a major agreed and 28+ between us proven, when every side suit is
//!   controlled between us, from my hand and partner's cue bids (shown, or
//!   denied by skipping).  Before a cue bid, instead of the 4M sign-off, and
//!   over partner's 4M sign-off.
//! - **The answers** (1430): 5♣ one or four, 5♦ none or three, 5♥ two
//!   without the trump queen, 5♠ two with it.
//! - **The decision**: 6 of the major with 4+ key cards between us, else
//!   back to 5 of it: pass an answer in 5 of the major itself, and over 5♠
//!   with hearts, 6♥ is forced.
//!   Partner's answer is read against my own key cards first (holding two,
//!   5♣ is one), then against what partner has shown: four key cards need
//!   15 TP and three need 11, so a partner who can't hold them is read
//!   low.  If both readings are still possible, the higher, which random
//!   deals with 28+ between us make right 89% of the time at 15 TP and
//!   nearly always above (2026-12-08).
//!
//! Every node here reads the slam layer: positions where a cue bid or the
//! ask is on offer are compiled in it, and the line stays there.
//!
//! TODO: cue bidding on private information.  Where cue bids are on offer is public
//! (a game force or our game, a major both of us have shown 8+ in), to keep
//! the slam layer small, so some hands that know slam is there can't
//! ask.  For example, ♠AKJ ♥AK876 ♦Q8 ♣QJ7 (20) over partner's multi:
//! 2♦ P 2NT P 3♠ (9-11, six spades) proves 29+ and a spade fit to this
//! hand, but the auction isn't game forcing and its spades are unshown, so
//! it signs off in 4♠; partner, seeing only 15+ opposite, can't ask either.
//! Left for real slam bidding (2026-12-08).

use crate::system::view::Stage;
use crate::abstractions::knowledge::{PairFact, Status};
use crate::abstractions::state::SuitControl;
use crate::abstractions::vocabulary::{at_least, key_cards, suit_control, trump_queen};
use crate::constraint::{Pred, all, always, any, never, not, partnership};
use crate::system::author::{Authored, Discriminator, Forcing, FixedNode, GenericNode, PassKind, SUIT, SuitDiscriminator, SuitRole, SuitedNode};
use crate::system::available::{
    Available, agreed_major, competitive, contract_below, game_forced, has_bid, last_bid_forcing, last_bid_was, last_bid_was_any, last_bid_artificial, our_game, partner_bid_last, partner_limited, role,
    slam_possible,
};
use crate::system::goal::Goal;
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

/// The node 'cue bid': a 4-level control bid with a major agreed
pub const CUE_BID: &str = "cue bid";
/// The node 'cue bids: pass the sign-off'
pub const CUE_BIDS_PASS_THE_SIGN_OFF: &str = "cue bids: pass the sign-off";
/// The node 'cue bids: back to the major', for other blocks to follow
pub const CUE_BIDS_RETURN: &str = "cue bids: back to the major";
/// The node 'cue bid agreeing partner's suit': over a narrow long-suit bid
pub const CUE_BID_AGREEING: &str = "cue bid agreeing partner's suit";
/// Its copy answering partner's opening (a pre-empt or weak two): the same node
pub const CUE_BID_AGREEING_RESPONDING: &str = "cue bid agreeing partner's suit (responding)";

/// Both cue bids, for what follows them
pub const CUE_BIDS: [&str; 2] = [CUE_BID, CUE_BID_AGREEING];

/// The widest range of partner's narrow bid a cue bid can agree
const NARROW: u8 = 4;

/// Combined total points to cue bid or ask with
///
/// NOTE: 28-30 between us can make slam with the right controls and fit, so
/// the 28 bar is kept, but it may need reform (a trick count, or a bar
/// that moves with the fit and shape).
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

/// Cue bidding values (agreed 2026-12-29): 28 proven, or 27 with 30
/// possible, the game bar's room three higher
fn cue_values() -> Pred {
    let room = all(vec![combined(SLAM_HCP - 1), not(partnership(PairFact::CombinedPoints(SLAM_HCP + 2), Status::Denied))]);
    crate::constraint::named("cue values", any(vec![combined(SLAM_HCP), room]))
}

/// The side suits: every suit but trumps
fn side_suits(trumps: Suit) -> impl Iterator<Item = Suit> {
    Suit::ASC.into_iter().filter(move |suit| *suit != trumps)
}

/// First- or second-round control of a suit: the ace, king, a singleton or a void
fn control(suit: Suit) -> Pred {
    suit_control(suit, SuitControl::Second)
}

/// What partner's calls say about controlling a suit: shown (a cue bid),
/// denied (a cue bid skipping it), or open
fn partner_control(view: &AuctionView<'_>, suit: Suit) -> Status {
    view.status(Who::Partner, &control(suit))
}

/// Every side suit controlled between us: in my hand, or shown by partner
fn every_suit_controlled(view: &AuctionView<'_>, trumps: Suit) -> Pred {
    all(side_suits(trumps).filter(|suit| partner_control(view, *suit) != Status::Proven).map(control).collect())
}

/// No side suit known to be uncontrolled: each one partner has denied, I hold
fn no_known_hole(view: &AuctionView<'_>, trumps: Suit) -> Pred {
    all(side_suits(trumps).filter(|suit| partner_control(view, *suit) == Status::Denied).map(control).collect())
}

/// 4NT: 28+ between us proven, a major agreed, and every side suit
/// controlled between us, from my hand and partner's cue bids
#[must_use]
pub fn key_card_ask() -> SuitedNode {
    GenericNode::new(ASK)
        .stage(Stage::Continuation)
        .notes(format!(
            "{SLAM_HCP}+ TP between us, a major we've both shown, and every side suit controlled between us (first \
             or second round, from my hand and partner's cue bids, shown or denied by skipping): asks how many key \
             cards partner holds (1430). Also instead of signing off in 4M, and over partner's 4M sign-off."
        ))
        .available(asking())
        .for_each_suit(SuitRole::AgreedMajor)
        .bid(4, Strain::Notrump)
        .when_seen(|view, trumps, _| all(vec![combined(SLAM_HCP), every_suit_controlled(view, trumps)]))
        .forcing(Forcing::OneRound)
        .artificial()
        .key_cards()
}

/// Where a cue bid can be made: our uncontested auction, both of us having
/// bid, a major agreed, 28 between us possible, below 4NT (the bid itself
/// must be a 4-level side suit below 4 of the major, or 4♠ over hearts).
/// Not over partner's forcing bid, which asks me to describe (Jacoby 2NT),
/// unless it was a cue bid.
fn cueing() -> Available {
    role(Role::Opener)
        .or(role(Role::Responder))
        .and(!competitive())
        .and(has_bid(Who::Me))
        .and(has_bid(Who::Partner))
        // Over a forcing bid only where it doesn't ask (2026-12-29: cue bids
        // by default): a natural one, a cue, or an agreeing raise.
        .and((!last_bid_forcing()).or(!last_bid_artificial()).or(last_bid_was_any(Who::Partner, &CUE_BIDS)).or(last_bid_was_any(Who::Partner, &FIT_RAISES)))
        .and(contract_below("4NT"))
        .and(agreed_major())
        .and(slam_possible(SLAM_HCP))
}

/// Forcing raises that agree the major rather than ask opener to describe:
/// Drury's 2♣ and 2♦ (2026-12-18: opener with slam values cue bids over
/// them, as over any agreed fit)
///
/// Jacoby's answers too, and responder's shortness after them (2026-12-29:
/// cue bids for both players).  Not Jacoby 2NT itself, which asks.
const FIT_RAISES: [&str; 7] = [
    crate::blocks::constructive::passed_hand::DRURY_TWO_CLUBS,
    crate::blocks::constructive::passed_hand::DRURY_TWO_DIAMONDS,
    crate::blocks::constructive::two_over_one::JACOBY_DESCRIPTIONS[0],
    crate::blocks::constructive::two_over_one::JACOBY_DESCRIPTIONS[1],
    crate::blocks::constructive::two_over_one::JACOBY_DESCRIPTIONS[2],
    crate::blocks::constructive::two_over_one::JACOBY_DESCRIPTIONS[3],
    crate::blocks::constructive::two_over_one::JACOBY_DESCRIPTIONS[4],
];

/// Whether the contract is still below 4 of the major: once it's there
/// (partner's sign-off), no more cue bids
fn below_game_in(view: &AuctionView<'_>, trumps: Suit) -> bool {
    view.contract.is_none_or(|bid| bid.level.get() < 4 || (bid.level.get() == 4 && bid.strain < Strain::from(trumps)))
}

/// A cue bid: the cheapest 4-level side suit I control (A, K, singleton or
/// void), with 28+ between us proven and no side suit known to be
/// uncontrolled
#[must_use]
pub fn cue_bid() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(CUE_BID)
        .stage(Stage::Continuation)
        .notes(format!(
            "A major agreed and {SLAM_HCP}+ TP between us proven (this bid may be what proves it, and it forces \
             game): the cheapest 4-level side suit I hold first- or second-round control in (A, K, singleton or \
             void). Skipping a suit denies control of it. With hearts agreed, 4♠ is a cue bid too. Not when a side \
             suit is known to be uncontrolled: one partner has denied, which I don't control either. 4 of the \
             major is the sign-off."
        ))
        .available(cueing())
        .for_each_suit(SuitRole::Any)
        .with_suit(SuitRole::AgreedMajor)
        .bid(4, SUIT)
        .when_seen(|view, [side, trumps], _| {
            if !below_game_in(view, trumps) {
                return never();
            }
            all(vec![cue_values(), control(side), no_known_hole(view, trumps)])
        })
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
        .artificial()
        .controls()
}

/// Where a cue bid can agree partner's suit: partner's last bid is narrow
/// (at most 4 TP wide) and natural, our uncontested auction, no major
/// agreed yet, and 28 between us possible
fn agreeing() -> Available {
    partner_bid_last()
        .and(!competitive())
        .and(!last_bid_artificial())
        .and(!last_bid_forcing())
        .and(partner_limited(NARROW))
        .and(!agreed_major())
        .and(contract_below("4C"))
        .and(slam_possible(SLAM_HCP))
}

/// A cue bid agreeing partner's major: partner's narrow bid showed 6+, I
/// hold the rest of an 8-card fit, and 28+ between us from my hand and
/// partner's minimum; the cheapest 4-level side suit I control
#[must_use]
pub fn cue_bid_agreeing() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(CUE_BID_AGREEING)
        .stage(Stage::Continuation)
        .notes(format!(
            "Partner's narrow bid (at most {NARROW} TP wide) showed six or more of a major, which I fit (8+ between \
             us), and {SLAM_HCP}+ TP between us is proven with partner's minimum: a cue bid agrees the major and \
             forces game. The cheapest 4-level side suit I control, as for any cue bid. 3♠ (8-11, seven spades) \
             opposite ♠AKJ ♥AK876 ♦Q8 ♣QJ7: 4♥."
        ))
        .available(agreeing())
        .for_each_suit(SuitRole::Any)
        .with_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when_seen(|view, [side, trumps], _| {
            let shown = view.ranges(Who::Partner).map_or(0, |(_, lengths)| lengths[trumps as usize].0);
            if shown < 6 || !below_game_in(view, trumps) {
                return never();
            }
            all(vec![
                combined(SLAM_HCP),
                at_least(trumps, 8 - shown),
                control(side),
                no_known_hole(view, trumps),
            ])
        })
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .forcing(Forcing::Game)
        .artificial()
        .controls()
}

/// Back to the agreed major over a cue bid past its game: partner's 4♠ with
/// hearts agreed leaves no 4♥ to sign off in, and can't be passed
#[must_use]
pub fn return_to_the_major() -> SuitedNode {
    GenericNode::new(CUE_BIDS_RETURN)
        .stage(Stage::Continuation)
        .notes("Partner cue bid 4♠ with hearts agreed, past 4♥: 5♥, unless I can ask. 4♠ is never passed.")
        .available(last_bid_was_any(Who::Partner, &CUE_BIDS).and(partner_bid_last()))
        .for_each_suit(SuitRole::AgreedMajor)
        .bid(5, SUIT)
        .when_seen(|view, trumps, _| if below_game_in(view, trumps) { never() } else { always() })
        .to_play(Goal::MajorGame)
        .controls()
}

/// Pass partner's sign-off over my cue bid, unless I can ask
#[must_use]
pub fn pass_the_sign_off() -> FixedNode {
    GenericNode::new(CUE_BIDS_PASS_THE_SIGN_OFF)
        .stage(Stage::Continuation)
        .notes(
            "Partner signed off over my cue bid (neither cued back nor asked): pass, unless every side suit is \
             controlled between us and I can ask.",
        )
        .available(
            last_bid_was_any(Who::Me, &CUE_BIDS)
                .and(partner_bid_last())
                .and(!last_bid_was_any(Who::Partner, &CUE_BIDS))
                .and(!last_bid_was(Who::Partner, ASK)),
        )
        .pass(PassKind::ToPlay)
        .when(always())
        .controls()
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
    let mut nodes: Vec<GenericNode> = vec![key_card_ask().into(), cue_bid().into(), return_to_the_major().into(), pass_the_sign_off().into()];
    nodes.extend(GenericNode::from(cue_bid_agreeing()).per_stage(&[
        (Stage::Continuation, CUE_BID_AGREEING),
        (Stage::Responding, CUE_BID_AGREEING_RESPONDING),
    ]));
    nodes.extend(answers().into_iter().map(GenericNode::from));
    nodes.extend([slam_bid().into(), sign_off().into(), pass_the_answer().into()]);
    nodes
}

/// The ask comes before anything else on offer
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        // Up the line (2026-12-29): responder's 3-level shortness first.
        Discriminator::first("responder's Jacoby shortness before anything else", &[crate::blocks::constructive::two_over_one::JACOBY_RESPONDER_SHORTNESS]),
        Discriminator::first("a key-card ask before anything else", &[ASK]),
        Discriminator::first("a cue bid before anything but the ask", &[CUE_BID, CUE_BID_AGREEING]),
        Discriminator::first("back to the major before anything but the ask", &[CUE_BIDS_RETURN]),
        Discriminator::first("passing the sign-off before anything but the ask", &[CUE_BIDS_PASS_THE_SIGN_OFF]),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(nodes(), discriminators())
}
