//! Part scores: deliberate passes, and competing by expectation.
//!
//! Two kinds of node live here (agreed 2026-11-13):
//!
//! - **Passes made on purpose**, each a named placeholder with a TODO, so a
//!   pass says why it's a pass: waiting over the multi, no defence yet to
//!   their notrump or conventions, the messy auction, and not escaping a
//!   poor notrump part score yet.
//! - **Competing by expectation** ([`part_score`]): once the opponents are in,
//!   proof gives way to what the auction suggests partner holds.  Compete in
//!   our fit to the level our trumps and the strength we expect reach.
//!   (Balancing after they've found a fit presumes ours by a situational
//!   discount on the overcalls instead: see `overcalls::PLAIN_LINES`.)
//!
//! These part-score nodes never bid 3NT or higher (games are proved, by
//! other nodes), and come after every other bid at a position.
//!
//! [`part_score`]: crate::system::part_score

use crate::system::view::Stage;
use super::overcalls;
use crate::constraint::{always, never};
use crate::system::author::{
    Discriminator, FixedNode, GenericNode, SuitDiscriminator, PassKind, SUIT, SuitRole, SuitedNode, longest_then_higher,
};
use crate::system::available::{
    Available, balancing, competitive, complex, contract_at_most, contract_below, game_forced, has_acted, has_bid, last_bid_artificial,
    last_bid_was, opening_level, opening_was, partner_bid_last, role, stage, their_contract,
};
use crate::system::part_score::{competes, competes_to_game, expects_combined, rebids_own_suit};
use crate::abstractions::knowledge::fit;
use crate::abstractions::vocabulary::at_least;
use crate::system::author::Forcing;
use crate::system::goal::Goal;
use contract_bridge::Suit;
use crate::abstractions::knowledge::{PairFact, Status};
use crate::constraint::{Pred, all, not, partnership};
use crate::system::view::{MULTI, Role, Who};
use contract_bridge::auction::Call;
use contract_bridge::Strain;
use crate::blocks::constructive::openings::{ONE_NOTRUMP, TWO_NOTRUMP};
use crate::blocks::constructive::major_games::MINOR_NOTRUMP_REBID;

/// The node 'messy notrump: 1NT', by expectation
pub const MESSY_ONE_NOTRUMP: &str = "messy notrump: 1NT";
/// The node 'messy notrump: 2NT', by expectation
pub const MESSY_TWO_NOTRUMP: &str = "messy notrump: 2NT";
/// The combined TP expected for 1NT in the messy auction: 19-21
pub const MESSY_ONE_NOTRUMP_POINTS: u8 = 19;
/// The combined TP expected for 2NT in the messy auction: 22+ (25 proven is
/// the notrump game)
pub const MESSY_TWO_NOTRUMP_POINTS: u8 = 22;
/// The node 'compete in our fit'
pub const COMPETE_IN_OUR_FIT: &str = "compete in our fit";
/// The node 'compete in our fit: jump'
pub const COMPETE_IN_OUR_FIT_JUMP: &str = "compete in our fit: jump";
/// The node 'competitive game': 4 of our major, by expectation
pub const COMPETITIVE_GAME: &str = "competitive game";
/// The node 'competitive game', reopening
pub const COMPETITIVE_GAME_REOPENING: &str = "competitive game (reopening)";
/// The node 'competitive game', in competitive support
pub const COMPETITIVE_GAME_COMPETITIVE: &str = "competitive game (competitive support)";
/// The node 'compete in our fit', reopening (the weak two opener)
pub const COMPETE_IN_OUR_FIT_REOPENING: &str = "compete in our fit (reopening)";
/// The node 'compete in our fit', in competitive support
pub const COMPETE_IN_OUR_FIT_COMPETITIVE: &str = "compete in our fit (competitive support)";
/// The node 'compete in our fit: jump', reopening
pub const COMPETE_IN_OUR_FIT_JUMP_REOPENING: &str = "compete in our fit: jump (reopening)";
/// The node 'compete in our fit: jump', in competitive support
pub const COMPETE_IN_OUR_FIT_JUMP_COMPETITIVE: &str = "compete in our fit: jump (competitive support)";
/// The node 'messy: pass', reopening
pub const MESSY_PASS_REOPENING: &str = "messy: pass (reopening)";
/// The node 'messy: pass', in competitive support
pub const MESSY_PASS_COMPETITIVE: &str = "messy: pass (competitive support)";

/// The node 'multi 2♦: wait'
pub const MULTI_TWO_DIAMONDS_WAIT: &str = "multi 2♦: wait";
/// The node 'no defence to notrump yet'
pub const NO_DEFENCE_TO_NOTRUMP_YET: &str = "no defence to notrump yet";
/// The node 'no defence yet'
pub const NO_DEFENCE_YET: &str = "no defence yet";
/// The node 'messy: pass'
pub const MESSY_PASS: &str = "messy: pass";
/// The node 'game forced in competition: 3NT', their suits stopped
pub const GAME_FORCED_IN_COMPETITION_THREE_NT: &str = "game forced in competition: 3NT";
/// The node 'game forced in competition: major game'
pub const GAME_FORCED_MAJOR_GAME: &str = "game forced in competition: major game";
/// The node 'game forced in competition: own suit'
pub const GAME_FORCED_OWN_SUIT: &str = "game forced in competition: own suit";
/// The node 'game forced in competition: minor fit'
pub const GAME_FORCED_MINOR_FIT: &str = "game forced in competition: minor fit";
/// The node 'game forced in competition: forcing pass'
pub const GAME_FORCED_PASS: &str = "game forced in competition: forcing pass";
/// The node 'game forced in competition: double'
pub const GAME_FORCED_DOUBLE: &str = "game forced in competition: double";
/// The node 'game forced in competition: 3NT anyway'
pub const GAME_FORCED_NOTRUMP_ANYWAY: &str = "game forced in competition: 3NT anyway";
/// The node 'game forced in competition: cheapest game'
pub const GAME_FORCED_CHEAPEST_GAME: &str = "game forced in competition: cheapest game";
/// The node 'messy: own suit'
pub const MESSY_OWN_SUIT: &str = "messy: own suit";
/// The node '1m-1y-1NT: don't escape'
pub const ONE_M_ONE_Y_ONE_NT_DON_T_ESCAPE: &str = "1m-1y-1NT: don't escape";
/// The node '1NT: don't escape'
pub const ONE_NT_DON_T_ESCAPE: &str = "1NT: don't escape";

/// Defending, and our side hasn't acted
fn silent_defender() -> Available {
    role(Role::Overcaller).and(!has_acted(Who::Me)).and(!has_acted(Who::Partner))
}

/// Their notrump openings
fn over_their_notrump() -> Available {
    opening_was(ONE_NOTRUMP).or(opening_was(TWO_NOTRUMP))
}

/// Directly over the multi, before their major shows
fn over_the_multi() -> Available {
    opening_was(MULTI).and(crate::system::available::bid_count(1))
}

/// Over the multi 2♦: wait for their major (2♦-P-2♥-? reads as a weak two)
///
/// TODO: a direct defence (Dixon) over 2♦.
#[must_use]
pub fn wait_over_the_multi() -> FixedNode {
    GenericNode::new(MULTI_TWO_DIAMONDS_WAIT)
        .stage(Stage::Overcalling)
        .notes("Pass over the multi and wait: once their major shows, it's a weak two. TODO: a direct defence.")
        .available(silent_defender().and(over_the_multi()))
        .pass(PassKind::Authored)
        .when(always())
}

/// Over their 1NT or 2NT, and its Stayman and transfers: pass
///
/// TODO: a defence to notrump.
#[must_use]
pub fn no_defence_to_notrump() -> FixedNode {
    GenericNode::new(NO_DEFENCE_TO_NOTRUMP_YET)
        .stage(Stage::Overcalling)
        .notes("Over their notrump, and its Stayman and transfers: pass. TODO: a defence to notrump.")
        .available(silent_defender().and(over_their_notrump()))
        .pass(PassKind::Authored)
        .when(always())
}

/// Over any other artificial opening (strong 2♣, the multi's asks), and
/// their 2NT ask over a weak two: pass
///
/// TODO: defences to these.
#[must_use]
pub fn no_defence_yet() -> FixedNode {
    GenericNode::new(NO_DEFENCE_YET)
        .stage(Stage::Overcalling)
        .notes("Over their artificial openings and asks (strong 2♣, the multi's 2NT): pass. TODO: defences.")
        .available(
            silent_defender()
                .and((!overcalls::silent_over_a_natural_opening()).or(overcalls::over_their_ask()))
                .and(!over_their_notrump())
                .and(!over_the_multi()),
        )
        .pass(PassKind::Authored)
        .when(always())
}

/// Three or more players have bid or doubled: pass, unless something
/// else applies (a forced answer, a proven game, competing in our fit)
///
/// TODO: uniform nodes for the messy auction, competing on what the
/// partnership has shown.
#[must_use]
pub fn messy_pass() -> FixedNode {
    GenericNode::new(MESSY_PASS)
        .notes("Three or more players have acted, and nothing else applies: pass. TODO: messy nodes.")
        // Where partner bid last, a pass is to play.
        .available(complex().and(!partner_bid_last()))
        .pass(PassKind::Authored)
        .when(always())
        .contested()
        .label()
}

/// The competing nodes: each bids straight to our level, once per side
const COMPETE: [&str; 4] = [COMPETE_IN_OUR_FIT, COMPETE_IN_OUR_FIT_JUMP, COMPETITIVE_GAME, MESSY_OWN_SUIT];

/// Where competing in our fit is written: the messy auction, and the weak
/// two opener after interference (2♥-2♠-P-P), with their contract at the
/// three level or lower and natural (not over a transfer), never in a game-forcing
/// auction, and once per side: competing bids our limit at once
fn competing() -> Available {
    let weak_two_opener = role(Role::Opener).and(opening_level(2)).and(competitive()).and(!has_acted(Who::Partner));
    let competed = COMPETE
        .iter()
        .flat_map(|node| [last_bid_was(Who::Me, node), last_bid_was(Who::Partner, node)])
        .reduce(Available::or)
        .expect("competing nodes");
    complex()
        .or(weak_two_opener)
        .and(their_contract())
        .and(!last_bid_artificial())
        .and(contract_at_most(3))
        .and(!competed)
        .and(!game_forced())
}

/// The highest level a part-score node bids at: below 3NT
const PART_SCORE_LEVEL: u8 = 3;

/// Whether a call is a part score: below 3NT
fn part_score(call: Call) -> bool {
    matches!(call, Call::Bid(bid) if bid.level.get() <= PART_SCORE_LEVEL && !(bid.level.get() == 3 && bid.strain == Strain::Notrump))
}

/// Our suit again, cheapest or with a jump, when the trumps and strength
/// we expect reach that level (see [`competes`]); the jump comes first
fn compete(name: &str, jumps: u8) -> SuitedNode {
    GenericNode::new(name)
        .notes(
            "Their contract at the three level or lower, and a suit our side has bid: bid it again to the level our trumps \
             (mine and what partner has shown) and the HCP we expect between us reach (8 trumps and 16-18 the two level, a level more for each trump \
             or band above), at once and once per side. Never 3NT or higher.",
        )
        .available(competing())
        .for_each_suit(SuitRole::Ours)
        .within(SuitRole::CheapestAtMost(PART_SCORE_LEVEL - jumps))
        .bid_jump(jumps, SUIT)
        .when_seen(|view, suit, call| if part_score(call) { competes(view, suit, call) } else { never() })
        .discriminate_suits(longest_then_higher())
        .contested()
}

/// Our suit again, cheapest
#[must_use]
pub fn compete_in_our_fit() -> SuitedNode {
    compete(COMPETE[0], 0)
}

/// Our suit again, a level higher: our limit is a level above the cheapest
#[must_use]
pub fn compete_with_a_jump() -> SuitedNode {
    compete(COMPETE[1], 1)
}

/// 4 of our major, when the trumps and strength we expect reach the four
/// level: competing by expectation, unlike the proven major game, which
/// comes first
#[must_use]
pub fn competitive_game() -> SuitedNode {
    GenericNode::new(COMPETITIVE_GAME)
        .notes(
            "Their contract at the three level or lower, and a major our side has bid: 4 of it when our trumps \
             (8+ between us, mine and what partner has shown) and the HCP we expect reach the four level, by the \
             same table as competing in our fit, and we expect 22+ TP between us. Once per side.",
        )
        .available(competing())
        .for_each_suit(SuitRole::Ours)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when_seen(competes_to_game)
        .discriminate_suits(longest_then_higher())
        .contested()
}

/// Where the messy notrumps are written: partner has bid, their contract,
/// natural, below this notrump, not in a game-forcing auction
fn messy_notrump_available(below: &str) -> Available {
    stage(Stage::Messy)
        .and(has_bid(Who::Partner))
        .and(their_contract())
        .and(!last_bid_artificial())
        .and(contract_below(below))
        .and(!game_forced())
}

/// 25+ TP between us proven: the notrump game's
fn game_proven() -> Pred {
    partnership(PairFact::CombinedPoints(25), Status::Proven)
}

/// 1NT in the messy auction: every suit of theirs stopped, and 19-21 TP
/// expected between us (as competing reads it)
#[must_use]
pub fn messy_one_notrump() -> FixedNode {
    GenericNode::new(MESSY_ONE_NOTRUMP)
        .stage(Stage::Messy)
        .notes(format!(
            "Their contract, partner has bid: 1NT with every suit of theirs stopped and {MESSY_ONE_NOTRUMP_POINTS}-{} TP expected between us.",
            MESSY_TWO_NOTRUMP_POINTS - 1
        ))
        .available(messy_notrump_available("1NT"))
        .bid(1, Strain::Notrump)
        .when_seen(|view, _| all(vec![expects_combined(view, MESSY_ONE_NOTRUMP_POINTS, Some(MESSY_TWO_NOTRUMP_POINTS - 1)), not(game_proven())]))
        .stops_their_suits()
        .contested()
}

/// 2NT in the messy auction: every suit of theirs stopped, 22+ TP expected
/// between us, and 25 not proven (that's the notrump game)
#[must_use]
pub fn messy_two_notrump() -> FixedNode {
    GenericNode::new(MESSY_TWO_NOTRUMP)
        .stage(Stage::Messy)
        .notes(format!(
            "Their contract, partner has bid: 2NT with every suit of theirs stopped, {MESSY_TWO_NOTRUMP_POINTS}+ TP expected between us and 25 not proven."
        ))
        .available(messy_notrump_available("2NT"))
        .bid(2, Strain::Notrump)
        .when_seen(|view, _| all(vec![expects_combined(view, MESSY_TWO_NOTRUMP_POINTS, None), not(game_proven())]))
        .stops_their_suits()
        .contested()
}

// ---------------------------------------------------------------------------
// The messy game-forced menu (2026-12-14), replacing the 3NT placeholder:
// 1♠ P 2♣ (2♥) ?.  In order: a major game in a proven fit; my own 6+ suit
// again (forcing a round, below game); our minor fit (forcing below game);
// 3NT with their suits stopped; a forcing pass (over their bid), or, where
// a pass would leave us short of game, a double (theirs) or the cheapest
// game (ours).

/// Where the game-forced menu is written: a game-forcing auction both sides
/// are in, with a contract below game
fn forced_menu() -> Available {
    stage(Stage::Messy).and(game_forced()).and(competitive())
}

/// Whether a bid in this suit is below game (4 of a major, 5 of a minor)
fn below_game(suit: Suit, call: Call) -> bool {
    let game = if matches!(suit, Suit::Hearts | Suit::Spades) { 4 } else { 5 };
    matches!(call, Call::Bid(bid) if bid.level.get() < game)
}

/// Game forced: 4 of a major with a proven fit
#[must_use]
pub fn forced_major_game() -> SuitedNode {
    GenericNode::new(GAME_FORCED_MAJOR_GAME)
        .stage(Stage::Messy)
        .notes("A game-forcing auction they've bid into: 4 of a major with a proven fit (8+ between us).")
        .available(forced_menu())
        .for_each_suit(SuitRole::Ours)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        // Equal fits in both majors (six-six opposite 2-4, say): spades.
        .discriminate_suits(vec![SuitDiscriminator::longest(), SuitDiscriminator::higher_ranking()])
        .to_play(Goal::MajorGame)
        .contested()
}

/// Game forced: my own six-card or longer suit again, cheapest and below
/// game, natural and forcing a round
#[must_use]
pub fn forced_own_suit() -> SuitedNode {
    GenericNode::new(GAME_FORCED_OWN_SUIT)
        .stage(Stage::Messy)
        .notes("A game-forcing auction they've bid into: my own six-card suit again, cheapest, below game; forcing a round.")
        .available(forced_menu().and(!last_bid_was(Who::Me, GAME_FORCED_OWN_SUIT)))
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::NotOpponent)
        .within(SuitRole::CheapestBelow(4, Suit::Hearts))
        .bid_cheapest(SUIT)
        .when_seen(|_, suit, call| if below_game(suit, call) { at_least(suit, 6) } else { never() })
        .discriminate_suits(longest_then_higher())
        .forcing(Forcing::OneRound)
        .contested()
}

/// Game forced: our minor fit, cheapest, below game (the game force makes it forcing)
#[must_use]
pub fn forced_minor_fit() -> SuitedNode {
    GenericNode::new(GAME_FORCED_MINOR_FIT)
        .stage(Stage::Messy)
        .notes("A game-forcing auction they've bid into: our proven minor fit (8+ between us), cheapest; forcing below game.")
        // Over 2♦ or higher (2026-12-18: with 3NT before it, a 2♦ fit bid
        // is never made).
        .available(forced_menu().and(!last_bid_was(Who::Partner, GAME_FORCED_MINOR_FIT)).and(!contract_below("2D")))
        .for_each_suit(SuitRole::Ours)
        .within(SuitRole::Minor)
        .within(SuitRole::CheapestBelow(5, Suit::Clubs))
        .bid_cheapest(SUIT)
        .when_seen(|_, suit, call| if below_game(suit, call) { fit(suit) } else { never() })
        .discriminate_suits(longest_then_higher())
        // Forcing by the game force itself.
        .contested()
}

/// Game forced: 3NT with every suit of theirs stopped
#[must_use]
pub fn forced_notrump() -> FixedNode {
    GenericNode::new(GAME_FORCED_IN_COMPETITION_THREE_NT)
        .stage(Stage::Messy)
        .notes("A game-forcing auction they've bid into: 3NT with every suit of theirs stopped.")
        .available(forced_menu().and(contract_below("3NT")))
        .bid(3, Strain::Notrump)
        .when(always())
        .stops_their_suits()
        .to_play(Goal::NotrumpGame)
        .contested()
}

/// Game forced, over their bid with nothing else to say: pass, forcing
/// partner to act
#[must_use]
pub fn forced_pass() -> FixedNode {
    GenericNode::new(GAME_FORCED_PASS)
        .stage(Stage::Messy)
        .notes("A game-forcing auction, their bid, nothing else to say: pass, forcing (partner bids or doubles).")
        .available(forced_menu().and(their_contract()).and(!balancing()))
        .pass(PassKind::Authored)
        .when(always())
        .contested()
}

/// Game forced, their bid passed round to me: double, for penalties
#[must_use]
pub fn forced_double() -> FixedNode {
    GenericNode::new(GAME_FORCED_DOUBLE)
        .stage(Stage::Messy)
        .notes("A game-forcing auction, partner's forcing pass, nothing else to say: double their contract, for penalties.")
        .available(forced_menu().and(their_contract()).and(balancing()))
        .double()
        .when(always())
        .contested()
}

/// Game forced, our contract at 3NT's level or above, below game, nothing
/// else to say: game in partner's last suit
#[must_use]
pub fn forced_cheapest_game() -> SuitedNode {
    GenericNode::new(GAME_FORCED_CHEAPEST_GAME)
        .stage(Stage::Messy)
        .notes("A game-forcing auction, our contract below game and past 3NT, nothing else to say: game in partner's last suit.")
        .available(forced_menu().and(!their_contract()).and(!contract_below("3NT")))
        .for_each_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when_seen(|_, suit, call| if below_game(suit, call) { never() } else { always() })
        .contested()
}

/// Game forced, our contract below 3NT and nothing else to say: 3NT
#[must_use]
pub fn forced_cheapest_notrump() -> FixedNode {
    GenericNode::new(GAME_FORCED_NOTRUMP_ANYWAY)
        .stage(Stage::Messy)
        .notes("A game-forcing auction, our contract below 3NT, nothing else to say: 3NT, the cheapest game.")
        .available(forced_menu().and(!their_contract()).and(contract_below("3NT")))
        .bid(3, Strain::Notrump)
        .when(always())
        .to_play(Goal::NotrumpGame)
        .contested()
}

/// The game-forced menu, in order
pub const GAME_FORCED_MENU: [&str; 8] = [
    GAME_FORCED_MAJOR_GAME,
    GAME_FORCED_OWN_SUIT,
    GAME_FORCED_MINOR_FIT,
    GAME_FORCED_IN_COMPETITION_THREE_NT,
    GAME_FORCED_PASS,
    GAME_FORCED_DOUBLE,
    GAME_FORCED_NOTRUMP_ANYWAY,
    GAME_FORCED_CHEAPEST_GAME,
];

/// Messy: my own six-card or longer suit again, priced as competing in our
/// fit with my length as the trumps (six of mine is a fit)
#[must_use]
pub fn rebid_own_suit() -> SuitedNode {
    GenericNode::new(MESSY_OWN_SUIT)
        .stage(Stage::Messy)
        .notes(
            "Their contract at the three level or lower: my own six-card suit again, cheapest, when my trumps (and what partner \
             has shown) and the HCP we expect reach its level, as competing in our fit. Once per side. Never 3NT or higher.",
        )
        .available(competing().and(stage(Stage::Messy)))
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::NotOpponent)
        .within(SuitRole::CheapestAtMost(PART_SCORE_LEVEL))
        .bid_cheapest(SUIT)
        .when_seen(|view, suit, call| if part_score(call) { rebids_own_suit(view, suit, call) } else { never() })
        // Six-six: the higher (one six-card suit can never be longer than another).
        .discriminate_suits(vec![SuitDiscriminator::higher_ranking()])
        .contested()
}

/// After 1m-1y-1NT, responder passes rather than escaping: TODO
///
/// TODO: escape a bad notrump part score to 2 of my suit (six, or a five-four)
/// or 2 of opener's minor.
#[must_use]
pub fn dont_escape_one_notrump_rebid() -> FixedNode {
    GenericNode::new(ONE_M_ONE_Y_ONE_NT_DON_T_ESCAPE)
        .stage(Stage::Continuation)
        .notes("Nothing else to say over opener's 1NT rebid: pass. TODO: escape to a suit with a poor notrump hand.")
        .available(role(Role::Responder).and(last_bid_was(Who::Partner, MINOR_NOTRUMP_REBID)).and(!competitive()))
        .pass(PassKind::Authored)
        .when(always())
}

/// Over partner's 1NT opening, responder passes rather than escaping: TODO
///
/// TODO: escapes beyond the transfers (a long minor, say).
#[must_use]
pub fn dont_escape_one_notrump() -> FixedNode {
    GenericNode::new(ONE_NT_DON_T_ESCAPE)
        .stage(Stage::Responding)
        .notes("Nothing else to say over partner's 1NT: pass. TODO: escapes beyond the transfers.")
        .available(role(Role::Responder).and(opening_was(ONE_NOTRUMP)).and(!has_bid(Who::Me)).and(!competitive()))
        .pass(PassKind::Authored)
        .when(always())
}

/// Every part-score node
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = vec![
        wait_over_the_multi().into(),
        no_defence_to_notrump().into(),
        no_defence_yet().into(),
    ];
    nodes.extend(GenericNode::from(messy_pass()).per_stage(&[
        (Stage::Messy, MESSY_PASS),
        (Stage::Reopening, MESSY_PASS_REOPENING),
        (Stage::CompetitiveSupport, MESSY_PASS_COMPETITIVE),
    ]));
    nodes.extend(GenericNode::from(competitive_game()).per_stage(&[
        (Stage::Messy, COMPETITIVE_GAME),
        (Stage::Reopening, COMPETITIVE_GAME_REOPENING),
        (Stage::CompetitiveSupport, COMPETITIVE_GAME_COMPETITIVE),
    ]));
    nodes.extend(GenericNode::from(compete_in_our_fit()).per_stage(&[
        (Stage::Messy, COMPETE_IN_OUR_FIT),
        (Stage::Reopening, COMPETE_IN_OUR_FIT_REOPENING),
        (Stage::CompetitiveSupport, COMPETE_IN_OUR_FIT_COMPETITIVE),
    ]));
    nodes.extend(GenericNode::from(compete_with_a_jump()).per_stage(&[
        (Stage::Messy, COMPETE_IN_OUR_FIT_JUMP),
        (Stage::Reopening, COMPETE_IN_OUR_FIT_JUMP_REOPENING),
        (Stage::CompetitiveSupport, COMPETE_IN_OUR_FIT_JUMP_COMPETITIVE),
    ]));
    nodes.extend([
        messy_one_notrump().into(),
        messy_two_notrump().into(),
        dont_escape_one_notrump_rebid().into(),
        dont_escape_one_notrump().into(),
        forced_major_game().into(),
        forced_own_suit().into(),
        forced_minor_fit().into(),
        forced_notrump().into(),
        forced_pass().into(),
        forced_double().into(),
        forced_cheapest_notrump().into(),
        forced_cheapest_game().into(),
        rebid_own_suit().into(),
    ]);
    nodes
}

/// Nodes that come after every other bid at a position: judgement and
/// deliberate passes
pub const LAST: [&str; 18] = [
    GAME_FORCED_MAJOR_GAME,
    GAME_FORCED_OWN_SUIT,
    GAME_FORCED_MINOR_FIT,
    GAME_FORCED_IN_COMPETITION_THREE_NT,
    GAME_FORCED_PASS,
    GAME_FORCED_DOUBLE,
    GAME_FORCED_NOTRUMP_ANYWAY,
    GAME_FORCED_CHEAPEST_GAME,
    COMPETITIVE_GAME,
    COMPETE_IN_OUR_FIT_JUMP,
    COMPETE_IN_OUR_FIT,
    MESSY_OWN_SUIT,
    MESSY_TWO_NOTRUMP,
    MESSY_ONE_NOTRUMP,
    MESSY_PASS,
    ONE_M_ONE_Y_ONE_NT_DON_T_ESCAPE,
    ONE_NT_DON_T_ESCAPE,
    NO_DEFENCE_YET,
];

/// Every other bid comes first; competing comes before the messy pass
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::last("any other bid before part-score judgement", &LAST),
        Discriminator::in_order(&[
            GAME_FORCED_MAJOR_GAME,
            GAME_FORCED_OWN_SUIT,
            // 3NT with their suits stopped before our minor fit below game
            // (2026-12-18: the game, then 4m as the fallback).
            GAME_FORCED_IN_COMPETITION_THREE_NT,
            GAME_FORCED_MINOR_FIT,
            GAME_FORCED_PASS,
            GAME_FORCED_DOUBLE,
            GAME_FORCED_NOTRUMP_ANYWAY,
            GAME_FORCED_CHEAPEST_GAME,
            COMPETITIVE_GAME,
            COMPETE_IN_OUR_FIT_JUMP,
            COMPETE_IN_OUR_FIT,
            MESSY_OWN_SUIT,
            MESSY_TWO_NOTRUMP,
            MESSY_ONE_NOTRUMP,
            MESSY_PASS,
        ])
        .named("game forced: major game, my six-card suit, 3NT stopped, our minor fit, forcing pass; else compete to our limit (game first), else notrump, before the messy pass"),
    ]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(), discriminators())
}
