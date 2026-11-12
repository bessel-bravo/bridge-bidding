//! First answers once both sides have acted, before the auction gets
//! complex (three players acting): the advancer, and the responder after an
//! overcall or a double.  Where a system is on (a 1NT overcall), it takes
//! over instead.
//!
//! **After a takeout double**, (1x)-X-(P)-?:
//!
//! | Node | Hands | Call |
//! |---|---|---|
//! | Penalty pass | 9-11, 6+ in their suit (5+ vulnerable, once vulnerability is public) | P |
//! | Cue bid | game values opposite the double (12+ over a direct one), a four-card unbid major; game forcing | their suit, cheapest |
//! | Suit | longest unbid suit: 0-8 cheapest, 9-11 a jump, 12+ a double jump (a minor: with a major, cue-bid); +3 to the band for each level above two partner answers at | |
//! | Notrump | their suit stopped: the shared notrump nodes below (6-10, 11-12, 13+) | |
//!
//! With a four-card unbid major a suit comes before notrump, else notrump
//! before a suit.
//!
//! **Shared** by the advancer (partner overcalled a suit) and the responder
//! (they overcalled or doubled partner's one of a suit), in this order:
//!
//! | Node | Hands | Call |
//! |---|---|---|
//! | Cue raise | 10+, a fit; invites; +3 a level above two | their suit, cheapest |
//! | Competitive jump raise | 5-7, 4+ support, a fit; pre-emptive; +3 a level above three | partner's suit, a jump |
//! | Competitive raise | 6-9, a fit; +3 to the minimum a level above two | partner's suit, cheapest |
//! | Competitive new suit | 8+, 5+ cards; +3 a level above one | cheapest |
//! | Notrump | their suits stopped, by combined HCP proven | 1NT, 2NT, 3NT |
//! | Negative double | responder only: 8-10, 3+ in both unbid suits; +3 a level above two opener must answer at | X |
//!
//! Notrump reads partner's shown minimum: 1NT needs a combined 18, 2NT 23,
//! 3NT 25 (over a takeout double, 12+: 6-10, 11-12, 13+).  The responder's
//! are free bids, needing 2 more for 1NT and 1 more for 2NT.
//!
//! Over a cue raise, partner declines at the 3 level and accepts at the 4.

use core::ops::RangeBounds;
use crate::system::adjust::Cost;
use crate::abstractions::knowledge::{PairFact, Status, fit, game_values};
use crate::abstractions::vocabulary::{at_least, hcp, longer};
use crate::constraint::{Pred, all, always, any, never, not, partnership};
use crate::system::author::{
    Bound, Discriminator, FixedNode, Forcing, GenericNode, MAJORS, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
    longest_then_higher,
};
use crate::system::available::{
    Available, balancing, bid_count, competitive, contract_at_most, complex, has_acted, has_bid, last_bid_was, natural_opening, opening_level,
    role,
};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use contract_bridge::auction::Call;
use contract_bridge::{Strain, Suit};

/// My first call, before three players have acted
fn first_answer() -> Available {
    (!has_acted(Who::Me)).and(!complex())
}

/// The advancer, unless partner's 1NT put our system on
fn advancing() -> Available {
    role(Role::Advancer).and(!last_bid_was(Who::Partner, "1NT overcall"))
}

/// The responder, once they've overcalled or doubled partner's natural one of a suit
fn responding() -> Available {
    role(Role::Responder).and(opening_level(1)).and(natural_opening(2)).and(competitive())
}

/// Partner bid a suit: the advancer after an overcall, or the responder
fn shared() -> Available {
    first_answer().and(has_bid(Who::Partner)).and(advancing().or(responding()))
}

/// The advancer after partner's double
fn after_takeout() -> Available {
    first_answer().and(role(Role::Advancer)).and(!has_bid(Who::Partner))
}

fn combined(hcp: u8) -> Pred {
    partnership(PairFact::CombinedHcp(hcp), Status::Proven)
}

/// A four-card or longer major they haven't bid
fn unbid_major(theirs: Suit) -> Pred {
    any(MAJORS.into_iter().filter(|major| *major != theirs).map(|major| at_least(major, 4)).collect())
}

// ---------------------------------------------------------------------------
// After a takeout double

/// P: converting the double, with long trumps of their suit
#[must_use]
pub fn penalty_pass() -> SuitedNode {
    GenericNode::new("takeout: penalty pass")
        .notes("9-11 HCP with six or more of their suit: pass, for penalties. (Five when vulnerable, later.)")
        .available(after_takeout())
        .for_each_suit(SuitRole::Opponent)
        .pass()
        .when(|theirs| all(vec![hcp(9..=11), at_least(theirs, 6)]))
        .contested()
}

/// Their suit: game values with a four-card major, game forcing
#[must_use]
pub fn takeout_cue_bid() -> SuitedNode {
    GenericNode::new("takeout: cue bid")
        .notes(
            "Game values opposite the double (12+ over a direct one) with a four-card unbid major: \
             their suit, game forcing.",
        )
        .available(after_takeout())
        .for_each_suit(SuitRole::Opponent)
        .bid_cheapest(SUIT)
        .when(|theirs| all(vec![game_values(), unbid_major(theirs)]))
        .forcing(Forcing::Game)
        .artificial()
        .contested()
}

/// Over 1x the ranges stand; each level partner must bid above two to name
/// the lowest unbid suit adds 3 to the whole band (over 2♠: 0-11 cheapest,
/// 12-14 a jump), as it does to the double
fn takeout_suit(
    name: &str,
    notes: &str,
    available: Available,
    within: SuitRole,
    jumps: u8,
    strength: impl RangeBounds<u8>,
) -> SuitedNode {
    GenericNode::new(name)
        .notes(notes)
        .available(available)
        .for_each_suit(SuitRole::Unbid)
        .within(within)
        .bid_jump(jumps, SUIT)
        .when(|_| always())
        .strength_band(strength, Cost::Advance)
        .discriminate_suits(longest_then_higher())
        .contested()
}

/// The longest unbid suit, cheapest: 0-8
#[must_use]
pub fn takeout_cheapest() -> SuitedNode {
    takeout_suit("takeout: cheapest suit", "0-8 HCP: the longest unbid suit, cheapest.", after_takeout(), SuitRole::Any, 0, ..=8)
}

/// The longest unbid suit, a minor, a jump: 9-11
#[must_use]
pub fn takeout_jump() -> SuitedNode {
    let notes = "9-11 HCP: the longest unbid suit, a minor, a jump.";
    takeout_suit("takeout: jump", notes, after_takeout(), SuitRole::Minor, 1, 9..=11)
}

/// The longest unbid suit, a major, a jump: 9-11, only over a one-level
/// opening, since higher the band reaches 12 and a major cue-bids
#[must_use]
pub fn takeout_major_jump() -> SuitedNode {
    let notes = "9-11 HCP: the longest unbid suit, a major, a jump. Over a two-level opening, 12+: cue-bid.";
    takeout_suit("takeout: major jump", notes, after_takeout().and(opening_level(1)), SuitRole::Major, 1, 9..=11)
}

/// The longest unbid suit, a double jump: 12+, so only ever a minor, since
/// 12+ with four or more in an unbid major cue-bids
#[must_use]
pub fn takeout_double_jump() -> SuitedNode {
    let notes = "12+ HCP: the longest unbid suit, a double jump. Only a minor: with a four-card major, cue-bid.";
    takeout_suit("takeout: double jump", notes, after_takeout(), SuitRole::Minor, 2, 12..)
}

// ---------------------------------------------------------------------------
// Shared by the advancer and the responder

/// Their suit: 10+ with a fit, inviting
#[must_use]
pub fn cue_raise() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("cue raise")
        .notes("10-15 HCP with a fit in partner's suit: their suit, inviting game (with game values, game).")
        .available(shared())
        .for_each_suit(SuitRole::Opponent)
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(|[_, ours]| fit(ours))
        // At most 15: with more, a proven game comes first, so a cue raise
        // above the three level is never made.
        .strength_priced(10..=15, Cost::Above(2))
        .invites(Goal::MajorGame)
        .artificial()
        .contested()
}

/// Partner's suit, a jump: 5-7 with four or more, pre-emptive
#[must_use]
pub fn competitive_jump_raise() -> SuitedNode {
    GenericNode::new("competitive jump raise")
        .notes("5-7 HCP with four or more of partner's suit: a jump, pre-emptive.")
        .available(shared())
        .for_each_suit(SuitRole::PartnerLast)
        .bid_jump(1, SUIT)
        .when(|ours| all(vec![at_least(ours, 4), fit(ours)]))
        .strength_priced(5..=7, Cost::Above(3))
        .preemptive()
        .contested()
}

/// Partner's suit, cheapest: 6-9 with a fit, the minimum rising 3 a level
/// above two (the situation doesn't move it)
#[must_use]
pub fn competitive_raise() -> SuitedNode {
    GenericNode::new("competitive raise")
        .notes("6-9 HCP with a fit in partner's suit: the cheapest raise; 3 more for each level above two (4♥ needs 12, so never).")
        .available(shared())
        .for_each_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(fit)
        .strength_priced(6..=9, Cost::Above(2))
        .contested()
}

/// A new suit, cheapest: 8+ with five or more, 3 more a level above one
#[must_use]
pub fn competitive_new_suit() -> SuitedNode {
    GenericNode::new("competitive new suit")
        .notes("8+ HCP with five or more cards, at the cheapest level: 3 more for each level above one.")
        .available(shared())
        .for_each_suit(SuitRole::Unbid)
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 5))
        .strength_priced(8.., Cost::Above(1))
        .discriminate_suits(longest_then_higher())
        .contested()
}

/// Notrump at this level, their suits stopped, by combined HCP proven
fn notrump(name: &str, level: u8, available: Available, from: u8, below: Option<u8>) -> SuitedNode {
    let strength = match below {
        Some(below) => all(vec![combined(from), not(combined(below))]),
        None => combined(from),
    };
    let notes = match below {
        Some(below) => format!("Their suits stopped, and combined {from}-{} HCP from partner's minimum.", below - 1),
        None => format!("Their suits stopped, and combined {from}+ HCP from partner's minimum."),
    };
    GenericNode::new(name)
        .notes(notes)
        .available(available)
        .for_each_suit(SuitRole::Opponent)
        .bid(level, Strain::Notrump)
        .when(move |_| strength.clone())
        .stops_their_suits()
        .contested()
}

fn advancer_notrump() -> Available {
    first_answer().and(advancing())
}

fn responder_notrump() -> Available {
    first_answer().and(responding())
}

/// The notrump nodes: the advancer's, the responder's free bids, and 3NT
#[must_use]
pub fn notrumps() -> Vec<SuitedNode> {
    vec![
        notrump("competitive 1NT", 1, advancer_notrump(), 18, Some(23)),
        notrump("competitive 2NT", 2, advancer_notrump(), 23, Some(25)),
        notrump("free 1NT", 1, responder_notrump(), 20, Some(24)),
        notrump("free 2NT", 2, responder_notrump(), 24, Some(25)),
        notrump("competitive 3NT", 3, advancer_notrump().or(responder_notrump()), 25, None),
    ]
}

/// The notrump nodes' names
pub const NOTRUMPS: [&str; 5] = ["competitive 1NT", "competitive 2NT", "free 1NT", "free 2NT", "competitive 3NT"];

/// X: responder, 8-10 with three or more in both unbid suits
#[must_use]
pub fn negative_double() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("negative double")
        .notes("8-10 HCP with three or more in both unbid suits.")
        .available(first_answer().and(responding()))
        .for_each_suit(SuitRole::Opponent)
        .with_suit(SuitRole::PartnerLast)
        .double()
        .when(|[theirs, ours]| {
            let unbid = Suit::ASC.into_iter().filter(|suit| *suit != theirs && *suit != ours);
            all(unbid.map(|suit| at_least(suit, 3)).collect())
        })
        .strength_priced(8..=10, Cost::Advance)
        .contested()
}

/// Placeholder until the cue bid's continuations are written: 4 of an unbid
/// major with a proven fit
#[must_use]
pub fn takeout_cue_major() -> SuitedNode {
    GenericNode::new("takeout cue: major game (placeholder)")
        .notes("Placeholder: over the takeout cue bid, 4 of an unbid major with a fit.")
        .available(last_bid_was(Who::Partner, "takeout: cue bid"))
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(fit)
        .to_play(Goal::MajorGame)
        .contested()
}

/// Placeholder until the cue bid's continuations are written: 3NT, since the
/// cue bid forces game (a balancing double opposite a passed hand may hold
/// only 24 between them)
#[must_use]
pub fn takeout_cue_notrump() -> FixedNode {
    GenericNode::new("takeout cue: 3NT (placeholder)")
        .notes("Placeholder: over the takeout cue bid, without a major fit, 3NT.")
        .available(last_bid_was(Who::Partner, "takeout: cue bid"))
        .bid(3, Strain::Notrump)
        .when(always())
        .contested()
}

// ---------------------------------------------------------------------------
// Over a cue raise

fn after_cue_raise() -> Available {
    last_bid_was(Who::Partner, "cue raise")
}

/// 3 of our suit: no game values
///
/// TODO(fix): declining should probably be the cheapest bid in our suit
/// (`bid_cheapest(SUIT)`), not always the 3 level: over a cue raise in a
/// lower suit (P 1♣ P P 1♥ P 2♣ P) the natural decline is 2♥, and 3♥ is a
/// level too high.  Related concern: getting to game through competition is
/// janky for now.  Here the balancing 1♥ (5-11, a passed hand) can never
/// accept (24 opposite 10+ needs 14), so the decline is automatic even at the
/// top of the range, and the cue raiser has nothing written after a decline.
#[must_use]
pub fn cue_raise_decline() -> SuitedNode {
    GenericNode::new("cue raise: decline")
        .notes("Without game values: 3 of the suit partner raised.")
        .available(after_cue_raise())
        .for_each_suit(SuitRole::OwnLast)
        .bid(3, SUIT)
        .when(|_| not(game_values()))
        .declines(Goal::MajorGame)
        .contested()
}

/// 4 of our suit: game values
#[must_use]
pub fn cue_raise_accept() -> SuitedNode {
    GenericNode::new("cue raise: accept")
        .notes("Game values: 4 of the suit partner raised.")
        .available(after_cue_raise())
        .for_each_suit(SuitRole::OwnLast)
        .bid(4, SUIT)
        .when(|_| game_values())
        .accepts(Goal::MajorGame)
        .contested()
}

// ---------------------------------------------------------------------------
// Opener reopens: 1x-(1y or 2y)-P-P-?
//
// Short in their suit (0-1), opener doubles: 9+ over a one-level overcall,
// 12+ over two, 3 more a level.  With 2+ of theirs: a six-card suit, a new
// four-card suit or notrump with their suit stopped, cheapest, at 12+ a
// one-level bid and 3 more a level.  Otherwise (long in theirs, say) pass.

/// Opener in the balancing seat, after an overcall and partner's pass
fn reopening() -> Available {
    role(Role::Opener)
        .and(balancing())
        .and(bid_count(2))
        .and(!has_acted(Who::Partner))
        .and(opening_level(1))
        .and(contract_at_most(2))
}

/// X: short in their suit
#[must_use]
pub fn reopening_double() -> SuitedNode {
    GenericNode::new("reopening double")
        .notes("0-1 cards in their suit: 9+ HCP over a one-level overcall, 12+ over two, 3 more a level.")
        .available(reopening())
        .for_each_suit(SuitRole::Opponent)
        .double()
        .when(|theirs| not(at_least(theirs, 2)))
        .strength_priced(9.., Cost::Contract(1))
        .contested()
}

/// Opener's own suit again, cheapest: six or more
#[must_use]
pub fn reopening_own_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("reopening: own suit")
        .notes("Six or more cards in my suit and 2+ of theirs, cheapest: 12+ HCP at one level, 3 more a level.")
        .available(reopening())
        .for_each_suit(SuitRole::Own)
        .with_suit(SuitRole::Opponent)
        .bid_cheapest(SUIT)
        .when(|[own, theirs]| all(vec![at_least(own, 6), at_least(theirs, 2)]))
        .strength_priced(12.., Cost::Above(1))
        .contested()
}

/// A new suit, cheapest: four or more
#[must_use]
pub fn reopening_new_suit() -> SuitedNode<[Suit; 2]> {
    GenericNode::new("reopening: new suit")
        .notes("Four or more cards in a new suit and 2+ of theirs, cheapest: 12+ HCP at one level, 3 more a level.")
        .available(reopening())
        .for_each_suit(SuitRole::Unbid)
        .with_suit(SuitRole::Opponent)
        .bid_cheapest(SUIT)
        .when(|[suit, theirs]| all(vec![at_least(suit, 4), at_least(theirs, 2)]))
        .strength_priced(12.., Cost::Above(1))
        // Never five: opener would have opened it.
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .contested()
}

/// Notrump, cheapest, with their suit stopped
#[must_use]
pub fn reopening_notrump() -> SuitedNode {
    GenericNode::new("reopening: notrump")
        .notes("Their suit stopped, cheapest: 12+ HCP at one level, 3 more a level.")
        .available(reopening())
        .for_each_suit(SuitRole::Opponent)
        .bid_cheapest(Strain::Notrump)
        .when(|theirs| at_least(theirs, 2))
        .stops_their_suits()
        .strength_priced(12.., Cost::Above(1))
        .contested()
}

/// Every node here
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = vec![
        penalty_pass().into(),
        takeout_cue_bid().into(),
        takeout_cheapest().into(),
        takeout_jump().into(),
        takeout_major_jump().into(),
        takeout_double_jump().into(),
        cue_raise().into(),
        competitive_jump_raise().into(),
        competitive_raise().into(),
        competitive_new_suit().into(),
        negative_double().into(),
        cue_raise_decline().into(),
        cue_raise_accept().into(),
        takeout_cue_major().into(),
        takeout_cue_notrump().into(),
        reopening_double().into(),
        reopening_own_suit().into(),
        reopening_new_suit().into(),
        reopening_notrump().into(),
    ];
    nodes.extend(notrumps().into_iter().map(GenericNode::from));
    nodes
}

const TAKEOUT_SUITS: [&str; 4] = ["takeout: cheapest suit", "takeout: jump", "takeout: major jump", "takeout: double jump"];

fn is_notrump(bound: &Bound) -> bool {
    matches!(bound.call, Call::Bid(bid) if bid.strain == Strain::Notrump)
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    let mut takeout: Vec<&str> = TAKEOUT_SUITS.to_vec();
    takeout.extend(["competitive 1NT", "competitive 2NT", "competitive 3NT"]);
    let mut below_cue = takeout.clone();
    below_cue.push("takeout: penalty pass");

    let mut shared = vec!["cue raise", "competitive jump raise", "competitive raise", "competitive new suit"];
    shared.extend(NOTRUMPS);
    shared.push("negative double");

    vec![
        Discriminator::in_order(&["reopening: own suit", "reopening: new suit", "reopening: notrump"])
            .named("reopening: my six-card suit, a new suit, notrump"),
        Discriminator::prefer("takeout: penalty pass first", &["takeout: penalty pass"], &takeout),
        Discriminator::prefer("takeout: cue bid before a suit or notrump", &["takeout: cue bid"], &below_cue),
        // Per hand, either every suit beats notrump or notrump beats every
        // suit, so this can't go round in a circle with "longest suit".
        Discriminator::new("takeout: a four-card major bids a suit, else notrump", &takeout, |x, y| {
            let major = |bound: &Bound| bound.suit().map_or_else(never, unbid_major);
            match (is_notrump(x), is_notrump(y)) {
                (false, true) => major(y),
                (true, false) => not(major(x)),
                _ => never(),
            }
        }),
        // The jump is two nodes (minors, and majors only over one level); between them, as within one.
        Discriminator::new("takeout jump: longest, then higher", &["takeout: jump", "takeout: major jump"], |x, y| {
            match (x.suit(), y.suit()) {
                (Some(a), Some(b)) => {
                    let higher = if a > b { always() } else { never() };
                    any(vec![longer(a, b), all(vec![not(longer(b, a)), higher])])
                }
                _ => never(),
            }
        }),
        Discriminator::in_order(&shared).named("competition: fit, new suit, notrump, negative double"),
        Discriminator::in_order(&["takeout cue: major game (placeholder)", "takeout cue: 3NT (placeholder)"]),
    ]
}
