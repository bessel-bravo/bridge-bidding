//! First answers once both sides have acted, before the auction gets
//! complex (three players acting): the advancer, and the responder after an
//! overcall or a double.  Where a system is on (a 1NT overcall), it takes
//! over instead.
//!
//! **Answering partner's double**: the takeout double (the advancer), the
//! negative double (opener) and opener's reopening double (responder) share
//! one set of answers (`Answers`), in this order:
//!
//! | Answer | Hands | Call |
//! |---|---|---|
//! | Cue bid | game values opposite the double, a four-card unbid major; game forcing | their suit, cheapest |
//! | Penalty pass | 5+ of their suit, 20+ between us | P |
//! | Partner's suit | reopening double only: 3+ | cheapest |
//! | My suit | negative double only: 6+ | cheapest |
//! | Notrump | their suit stopped: the competitive notrumps (combined 18, 23, 25) | |
//! | Longest unbid suit | cheapest, a jump (minor; major over a one-level contract), a double jump (minor) | |
//!
//! The suit bands: takeout and reopening 0-8, 9-11, 12+, plus 3 for each
//! level above two partner answers at; negative (opener, 12+) 12-14, 15-17,
//! 18+, unmoved.  The passed responder has no major jump or double jump.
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
//! | Negative double | responder only: 5+, 3+ in both unbid suits; +3 a level above one opener must answer at | X |
//!
//! Notrump reads partner's shown minimum: 1NT needs a combined 18, 2NT 23,
//! 3NT 25 (over a takeout double, 12+: 6-10, 11-12, 13+).  The responder's
//! are free bids: 1NT from 20, 2NT from 23 (over a 12+ opening 8-10, 11-12, 13+).
//!
//! Over a cue raise, partner declines at the 3 level and accepts at the 4.

use crate::blocks::games::{MINOR_GAME_POINTS, NOTRUMP_GAME};
use crate::system::view::Stage;
use core::ops::RangeBounds;
use crate::system::adjust::Cost;
use crate::abstractions::knowledge::{PairFact, Status, fit, game_values};
use crate::abstractions::vocabulary::{Points, at_least, longer, points, stopper};
use crate::constraint::{Pred, all, always, any, never, not, partnership};
use crate::system::author::{PassKind, 
    Bound, Discriminator, FixedNode, Forcing, GenericNode, MAJORS, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
    longest_then_higher,
};
use crate::system::available::{
    Available, balancing, bid_count, competitive, complex, contract_at_most, contract_below, has_acted, has_bid, last_bid_was, line,
    last_bid_was_any, last_call_was, natural_opening, opening_bid, opening_level, opening_was, partner_just_doubled, role,
};
use crate::system::goal::Goal;
use crate::system::view::{Role, Who};
use contract_bridge::auction::Call;
use contract_bridge::{Strain, Suit};
use crate::blocks::competitive::overcalls::{NOTRUMP_OVERCALL, TAKEOUT_CUE_BID};
use crate::blocks::weak_twos::openings::WEAK_FIVE_FOUR;

/// The node 'competitive 1NT'
pub const COMPETITIVE_ONE_NT: &str = "competitive 1NT";
/// The node 'competitive 2NT'
pub const COMPETITIVE_TWO_NT: &str = "competitive 2NT";
/// The node 'free 1NT'
pub const FREE_ONE_NT: &str = "free 1NT";
/// The node 'free 2NT'
pub const FREE_TWO_NT: &str = "free 2NT";
/// The node 'competitive 1NT' answering a negative double: messy
pub const NEGATIVE_ONE_NT: &str = "negative: 1NT";
/// The node 'competitive 2NT' answering a negative double: messy
pub const NEGATIVE_TWO_NT: &str = "negative: 2NT";

/// The node 'cue raise'
pub const CUE_RAISE: &str = "cue raise";
/// The node 'competitive jump raise'
pub const COMPETITIVE_JUMP_RAISE: &str = "competitive jump raise";
/// The node 'competitive raise'
pub const COMPETITIVE_RAISE: &str = "competitive raise";
/// The node 'competitive new suit'
pub const COMPETITIVE_NEW_SUIT: &str = "competitive new suit";
/// The node 'negative double'
pub const NEGATIVE_DOUBLE: &str = "negative double";
/// The node 'weak two: penalty double', in place of the negative double
pub const WEAK_TWO_PENALTY_DOUBLE: &str = "weak two: penalty double";
/// The node 'negative: cue bid'
pub const NEGATIVE_CUE_BID: &str = "negative: cue bid";
/// The cue bids answering partner's double, game forcing
pub const CUE_BIDS: [&str; 2] = [TAKEOUT_CUE_BID, NEGATIVE_CUE_BID];
/// The node 'over the cue: major', the doubler's four-card unbid major
pub const CUE_ANSWER_MAJOR: &str = "over the cue: major";
/// The node 'over the cue: minor', a four-card unbid minor, minimum
pub const CUE_ANSWER_MINOR: &str = "over the cue: minor";
/// The node 'over the cue: 2NT', stopper and minimum
pub const CUE_ANSWER_TWO_NT: &str = "over the cue: 2NT";
/// The node 'over the cue: 3NT', stopper and extras
pub const CUE_ANSWER_THREE_NT: &str = "over the cue: 3NT";
/// The node 'over the cue: cue back'
pub const CUE_ANSWER_CUE_BACK: &str = "over the cue: cue back";
/// The node 'cue-bidder: major game'
pub const CUE_BIDDER_MAJOR_GAME: &str = "cue-bidder: major game";
/// The node 'cue-bidder: pass', a minimum answer without game values
pub const CUE_BIDDER_PASS: &str = "cue-bidder: pass";
/// The node 'cue-bidder: 3NT over 2NT'
pub const CUE_BIDDER_NOTRUMP_RAISE: &str = "cue-bidder: 3NT over 2NT";
/// The node 'cue-bidder: 3NT', their suit stopped
pub const CUE_BIDDER_NOTRUMP: &str = "cue-bidder: 3NT";
/// The node 'cue-bidder: minor game'
pub const CUE_BIDDER_MINOR_GAME: &str = "cue-bidder: minor game";
/// The node 'cue-bidder: my major game', the four-card unbid major the cue promised
pub const CUE_BIDDER_MY_MAJOR: &str = "cue-bidder: my major game";
/// The node 'cue raise: decline'
pub const CUE_RAISE_DECLINE: &str = "cue raise: decline";
/// The node 'cue raise: accept'
pub const CUE_RAISE_ACCEPT: &str = "cue raise: accept";
/// The node 'cue raise: minor game'
pub const CUE_RAISE_MINOR_GAME: &str = "cue raise: minor game";
/// The node 'competitive minor: no stopper'
pub const COMPETITIVE_MINOR_NO_STOPPER: &str = "competitive minor: no stopper";
/// The node 'no-stopper minor: 3NT'
pub const NO_STOPPER_MINOR_NOTRUMP: &str = "no-stopper minor: 3NT";
/// The node 'no-stopper minor: 5m'
pub const NO_STOPPER_MINOR_GAME: &str = "no-stopper minor: 5m";
/// The node 'reopening double'
pub const REOPENING_DOUBLE: &str = "reopening double";
/// The node 'reopening: own suit'
pub const REOPENING_OWN_SUIT: &str = "reopening: own suit";
/// The node 'reopening: new suit'
pub const REOPENING_NEW_SUIT: &str = "reopening: new suit";
/// The node 'reopening: notrump'
pub const REOPENING_NOTRUMP: &str = "reopening: notrump";

/// My first call, before three players have acted
fn first_answer() -> Available {
    (!has_acted(Who::Me)).and(!complex())
}

/// The advancer, unless partner's 1NT put our system on
fn advancing() -> Available {
    role(Role::Advancer).and(!last_bid_was(Who::Partner, NOTRUMP_OVERCALL))
}

/// The responder, once they've overcalled or doubled partner's natural one of a suit
fn responding() -> Available {
    role(Role::Responder).and(opening_level(1).or(weak_two())).and(natural_opening(2)).and(competitive())
}

/// Our side opened a weak two in a major (Leo's five-four)
fn weak_two() -> Available {
    opening_was(WEAK_FIVE_FOUR)
}

/// Partner bid a suit: the advancer after an overcall, or the responder
fn shared() -> Available {
    first_answer().and(has_bid(Who::Partner)).and(advancing().or(responding())).and(!partner_just_doubled())
}

fn combined(hcp: u8) -> Pred {
    partnership(PairFact::CombinedPoints(hcp), Status::Proven)
}

/// A four-card or longer major they haven't bid
fn unbid_major(theirs: Suit) -> Pred {
    any(MAJORS.into_iter().filter(|major| *major != theirs).map(|major| at_least(major, 4)).collect())
}

// ---------------------------------------------------------------------------
// Answering partner's double
//
// Three doubles ask partner to bid: the takeout double (the advancer
// answers), the negative double (opener answers) and opener's reopening
// double (responder answers).  One set of answers serves all three
// ([`Answers`]), in one order:
//
// cue bid > penalty pass (5+ of theirs) > partner's suit (reopening: 3+) >
// my own suit (negative: 6+) > notrump > the longest unbid suit
//
// Each kind sets when it applies, the HCP bands of the suit bids and what
// moves them, and the strength the penalty pass needs between the pair.

/// The first answers' HCP: this block's parameters (the price moves them)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// Answering a takeout or reopening double: the cheapest suit's band
    /// maximum, then the jump's; the double jump is anything above
    pub advancer_bands: (u8, u8),
    /// Opener answering a negative double, likewise
    pub opener_bands: (u8, u8),
    /// The penalty pass: this many HCP between us
    pub penalty_pass: u8,
    /// Cue raise, with a fit
    pub cue_raise: Points,
    /// Competitive jump raise, four or more
    pub jump_raise: Points,
    /// Competitive raise, with a fit
    pub raise: Points,
    /// Competitive new suit, five or more
    pub new_suit: Points,
    /// Negative double
    pub negative_double: Points,
    /// Opener's reopening double
    pub reopening_double: Points,
    /// Opener's reopening double with any shape: this many TP and more
    pub reopening_strong: u8,
    /// Opener's other reopening bids
    pub reopening_bid: Points,
    /// The advancer's notrump: 1NT from this many between us, 2NT from the second
    pub advancer_notrump: (u8, u8),
    /// The responder's free notrump, likewise
    pub responder_notrump: (u8, u8),
}

impl Default for Params {
    /// Leo's
    fn default() -> Self {
        Self {
            advancer_bands: (8, 11),
            opener_bands: (14, 17),
            penalty_pass: 19,
            cue_raise: Points::range(10, 15),
            jump_raise: Points::range(5, 7),
            raise: Points::range(6, 9),
            new_suit: Points::from(8),
            negative_double: Points::from(8),
            reopening_double: Points::from(9),
            reopening_strong: 18,
            reopening_bid: Points::from(12),
            advancer_notrump: (18, 23),
            responder_notrump: (20, 23),
        }
    }
}

/// Combined HCP for game: competitive 3NT, and the top of the notrump bands
const GAME: u8 = 25;

/// One kind of double partner answers
struct Answers {
    /// The kind's name, and the prefix of its nodes' names
    kind: &'static str,
    /// When this double is being answered
    available: fn() -> Available,
    /// Opener answers it (the negative double): opener's bands, not the advancer's
    by_opener: bool,
    /// What moves the bands: the level partner answers at, or nothing
    cost: Cost,
    /// The extra suit bid this double allows, if any
    extra: Option<Extra>,
    /// The stage the answers are in
    stage: Stage,
    /// The answerer already passed, so never holds the major jump's or the
    /// double jump's hand (they'd have bid it)
    passed: bool,
}

/// An extra suit answer, between the penalty pass and notrump
#[derive(Clone, Copy)]
enum Extra {
    /// Raise partner's suit with 3+ (over opener's reopening double)
    PartnerSuit,
    /// My own suit again with 6+ (over a negative double)
    OwnSuit,
}

/// The takeout double: 0-8 cheapest, 9-11 a jump, 12+ a double jump, the
/// bands moving with the level partner answers at
const TAKEOUT: Answers = Answers { kind: "takeout", available: after_takeout, by_opener: false, cost: Cost::Advance, extra: None, stage: Stage::CompetitiveSupport, passed: false };

/// The negative double, which opener answers with 12+: 12-14 cheapest,
/// 15-17 a jump, 18+ a double jump
const NEGATIVE: Answers =
    Answers { kind: "negative", available: after_negative, by_opener: true, cost: Cost::Free, extra: Some(Extra::OwnSuit), stage: Stage::Messy, passed: false };

/// Opener's reopening double, which responder (a passed hand) answers as a
/// takeout double, without the major jump or the double jump
const REOPENED: Answers =
    Answers { kind: "reopened", available: after_reopening, by_opener: false, cost: Cost::Advance, extra: Some(Extra::PartnerSuit), stage: Stage::CompetitiveSupport, passed: true };

/// Every kind of double partner answers
const ANSWERS: [Answers; 3] = [TAKEOUT, NEGATIVE, REOPENED];

/// The advancer after partner's double
///
/// Also once three players have acted, if partner has just doubled their
/// two-level contract and RHO passed: a takeout double of their two suits
/// (1♦-P-1♠-P-2♠-X-P) is answered the same way.
fn after_takeout() -> Available {
    let messy = (!has_acted(Who::Me)).and(partner_just_doubled()).and(contract_at_most(2));
    let answering = first_answer().or(messy);
    answering.and(role(Role::Advancer)).and(!has_bid(Who::Partner))
}

/// Opener after responder's negative double, the overcaller passing
fn after_negative() -> Available {
    role(Role::Opener).and(partner_just_doubled()).and(last_call_was(Who::Partner, NEGATIVE_DOUBLE))
}

/// Responder after opener's reopening double, the overcaller passing
fn after_reopening() -> Available {
    role(Role::Responder)
        .and(partner_just_doubled())
        .and(last_call_was(Who::Partner, REOPENING_DOUBLE))
        .and(!has_acted(Who::Me))
}

/// Answering any of these doubles
fn answering_double() -> Available {
    ANSWERS.iter().map(|answers| (answers.available)()).reduce(Available::or).expect("kinds")
}

impl Answers {
    fn name(&self, answer: &str) -> String {
        format!("{}: {answer}", self.kind)
    }

    /// The pair holds 19 between them: enough to defend their contract
    /// doubled with five of their trumps
    fn penalty_pass(&self, params: &Params) -> SuitedNode {
        let between = params.penalty_pass;
        GenericNode::new(self.name("penalty pass"))
            .stage(self.stage)
            .notes(format!("Five or more of their suit, and {between}+ HCP between us: pass, for penalties."))
            .available((self.available)())
            .for_each_suit(SuitRole::Opponent)
            .within(SuitRole::Contract)
            .pass(PassKind::Punitive)
            .when(move |theirs| all(vec![combined(between), at_least(theirs, 5)]))
            .contested()
    }

    /// Their suit: game values with a four-card major, game forcing
    fn cue_bid(&self) -> SuitedNode {
        GenericNode::new(self.name("cue bid"))
            .stage(self.stage)
            .notes("Game values opposite the double, with a four-card unbid major: their suit, game forcing.")
            // The advancer in the messy auction passed before, so can't hold
            // game values: no cue bid there.
            // Their contract at the 2 level at most: over a three-level
            // pre-empt the cue bid is at 4, past the 3NT placeholder that
            // answers it.  TODO: cue bids over 3-level pre-empts.
            .available(
                if self.kind == TAKEOUT.kind { (self.available)().and(!complex()) } else { (self.available)() }
                    .and(contract_at_most(2)),
            )
            .for_each_suit(SuitRole::Opponent)
            .bid_cheapest(SUIT)
            .when(|theirs| all(vec![game_values(), unbid_major(theirs)]))
            .forcing(Forcing::Game)
            .artificial()
            .contested()
    }

    /// The longest unbid suit at a jump, in a band
    ///
    /// Opener answering the negative double shows a new minor with four, as
    /// standard (back from five, 2026-12-12: five is for opener's reopening
    /// new suit only).
    fn suit(&self, answer: &str, notes: &str, available: Available, within: SuitRole, jumps: u8, band: impl RangeBounds<u8>) -> SuitedNode {
        let node = GenericNode::new(self.name(answer))
            .stage(self.stage)
            .notes(notes)
            .available(available)
            .for_each_suit(SuitRole::Unbid)
            .within(within)
            .bid_jump(jumps, SUIT)
            .when(|_| always())
            // Equal minors, higher first: opposite a weak two the passed
            // hand had no negative double (2026-12-13).  Answering opener's
            // reopening double the tie no longer arises (d*, 2026-12-17:
            // the weak two doesn't reopen), so the longest alone.
            .discriminate_suits(if matches!(self.extra, Some(Extra::PartnerSuit)) && jumps == 1 {
                vec![SuitDiscriminator::longest()]
            } else {
                longest_then_higher()
            })
            .contested();
        match self.cost {
            Cost::Free => node.strength_priced(band, Cost::Free),
            cost => node.strength_band(band, cost),
        }
    }

    /// The extra suit bid, if any
    fn extra(&self) -> Option<SuitedNode> {
        let (role, length, answer, notes) = match self.extra? {
            Extra::PartnerSuit => (SuitRole::PartnerLast, 3, "raise", "Three or more in partner's suit: raise, cheapest."),
            Extra::OwnSuit => (SuitRole::OwnLast, 6, "own suit", "Six or more in my suit: rebid it, cheapest."),
        };
        Some(
            GenericNode::new(self.name(answer))
                .stage(self.stage)
                .notes(notes)
                .available((self.available)())
                .for_each_suit(role)
                .bid_cheapest(SUIT)
                .when(move |suit| at_least(suit, length))
                .contested(),
        )
    }

    fn nodes(&self, params: &Params) -> Vec<GenericNode> {
        let (cheapest, jump) = if self.by_opener { params.opener_bands } else { params.advancer_bands };
        let available = (self.available)();
        let moves = if self.cost == Cost::Free { "" } else { "; 3 more for each level above two partner answers at" };
        let mut nodes: Vec<GenericNode> = vec![
            self.penalty_pass(params).into(),
            self.suit("cheapest suit", &format!("0-{cheapest} HCP: the longest unbid suit, cheapest{moves}."), available.clone(), SuitRole::Any, 0, ..=cheapest)
                .into(),
            self.suit(
                "jump",
                &format!("{}-{jump} HCP: the longest unbid suit, a minor, a jump{moves}.", cheapest + 1),
                available.clone(),
                SuitRole::Minor,
                1,
                cheapest + 1..=jump,
            )
            .into(),
            // A major jump only over a one-level contract: higher, the band
            // reaches the cue bid's game values.
            self.suit(
                "major jump",
                &format!("{}-{jump} HCP: the longest unbid suit, a major, a jump, over a one-level contract{moves}.", cheapest + 1),
                available.clone().and(contract_at_most(1)),
                SuitRole::Major,
                1,
                cheapest + 1..=jump,
            )
            .into(),
            self.suit(
                "double jump",
                &format!("{}+ HCP: the longest unbid suit, a double jump. Only a minor: with a four-card major, cue-bid.", jump + 1),
                // Over 3♥ or higher a double jump in a minor is past game.
                available.and(contract_below("3H")),
                SuitRole::Minor,
                2,
                jump + 1..,
            )
            .into(),
        ];
        // Not after opener's reopening double (2026-12-18): the responder
        // passed before, and since passes are read as shown (0-11) can't
        // hold game values.
        if self.kind != REOPENED.kind {
            nodes.push(self.cue_bid().into());
        }
        if self.passed {
            nodes.retain(|node| node.name != self.name("major jump") && node.name != self.name("double jump"));
        }
        nodes.extend(self.extra().map(GenericNode::from));
        nodes
    }

    /// The order: cue bid, penalty pass, the extra suit, notrump, a suit
    fn discriminators(&self) -> Vec<Discriminator> {
        let mut order = vec![self.name("cue bid"), self.name("penalty pass")];
        match self.extra {
            Some(Extra::PartnerSuit) => order.push(self.name("raise")),
            Some(Extra::OwnSuit) => order.push(self.name("own suit")),
            None => {}
        }
        order.extend(ANSWER_NOTRUMPS.iter().map(ToString::to_string));
        order.extend([self.name("cheapest suit"), self.name("jump")]);
        if !self.passed {
            order.extend([self.name("major jump"), self.name("double jump")]);
        }
        let order: Vec<&str> = order.iter().map(String::as_str).collect();
        let jumps = [self.name("jump"), self.name("major jump")];
        let jumps: Vec<&str> = jumps.iter().map(String::as_str).collect();
        let mut suits = vec![self.name("cheapest suit"), self.name("jump")];
        if !self.passed {
            suits.extend([self.name("major jump"), self.name("double jump")]);
        }
        let mut suits_and_notrump: Vec<&str> = suits.iter().map(String::as_str).collect();
        suits_and_notrump.extend(ANSWER_NOTRUMPS);
        // Per hand, either every suit beats notrump or notrump beats every
        // suit, so this can't go round in a circle with "longest suit".
        let major_first = Discriminator::new(
            format!("{}: a four-card major bids a suit, else notrump", self.kind),
            &suits_and_notrump,
            |x, y| {
                let notrump = |bound: &Bound| matches!(bound.call, Call::Bid(bid) if bid.strain == Strain::Notrump);
                let major = |bound: &Bound| bound.suit().map_or_else(never, unbid_major);
                match (notrump(x), notrump(y)) {
                    (false, true) => major(y),
                    (true, false) => not(major(x)),
                    _ => never(),
                }
            },
        );
        let order = Discriminator::in_order(&order)
            .named(format!("{}: cue bid, penalty pass, partner's or my suit, notrump, a suit", self.kind));
        if self.passed {
            return vec![major_first, order];
        }
        // The jumps first: the order lists them minor first.
        vec![
            // The jump is two nodes (minors, and majors only over one level); between them, as within one.
            Discriminator::new(format!("{} jump: longest, then higher", self.kind), &jumps, |x, y| match (x.suit(), y.suit()) {
                (Some(a), Some(b)) => {
                    let higher = if a > b { always() } else { never() };
                    any(vec![longer(a, b), all(vec![not(longer(b, a)), higher])])
                }
                _ => never(),
            }),
            major_first,
            order,
        ]
    }
}

/// The cue bids answering a double, which the doubler answers
fn after_double_cue_bid() -> Available {
    last_bid_was_any(Who::Partner, &CUE_BIDS)
}

// ---------------------------------------------------------------------------
// Shared by the advancer and the responder

/// Their suit: 10+ with a fit, inviting
#[must_use]
pub fn cue_raise(params: &Params) -> SuitedNode<[Suit; 2]> {
    GenericNode::new(CUE_RAISE)
        .stage(Stage::CompetitiveSupport)
        .notes(format!(
            "{} HCP with a fit in partner's suit: their suit, inviting game (with game values, game).",
            params.cue_raise
        ))
        // Below the four level (2026-12-17: d* can lower the price enough
        // to offer a 4-level cue, which no hand ever makes).
        .available(shared().and(contract_below("3C")))
        .for_each_suit(SuitRole::Opponent)
        .with_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        // An invitation (2026-12-10): game possible between us, and not
        // proven, from my hand and partner's shown range.
        .when(|[_, ours]| all(vec![fit(ours), inviting(GAME_HCP)]))
        // At most 15: with more, a proven game comes first, so a cue raise
        // above the three level is never made.
        .strength_priced(params.cue_raise, Cost::Above(2))
        // Two suits of theirs (opener's reopening new suit, 2026-12-17:
        // 1♠ P P 2♣ 2♥ ?): the cheaper cue.
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .invites(Goal::AnyGame)
        .artificial()
        .contested()
}

/// Partner's minor at the three level: game values, no stopper in their
/// suit, nothing else to bid (agreed 2026-12-18: strong hands shouldn't
/// pass).  Forcing to game: partner bids 3NT with their suit stopped.
#[must_use]
pub fn competitive_minor_no_stopper() -> SuitedNode<[Suit; 2]> {
    GenericNode::new(COMPETITIVE_MINOR_NO_STOPPER)
        .stage(Stage::CompetitiveSupport)
        .notes("Game values and three or more of partner's minor, but no stopper in their suit: 3 of the minor, forcing to game. Partner bids 3NT with a stopper.")
        .available(responding().and(first_answer()).and(!partner_just_doubled()).and(contract_below("3C")))
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Minor)
        .with_suit(SuitRole::Opponent)
        .bid(3, SUIT)
        .when(|[ours, theirs]| all(vec![game_values(), at_least(ours, 3), not(stopper(theirs))]))
        .forcing(Forcing::Game)
        .contested()
}

/// Over partner's no-stopper 3m: 3NT with every suit of theirs stopped
#[must_use]
pub fn no_stopper_minor_notrump() -> FixedNode {
    GenericNode::new(NO_STOPPER_MINOR_NOTRUMP)
        .stage(Stage::Messy)
        .notes("Partner's 3 of my minor showed game values without their stopper: 3NT with it.")
        .available(last_bid_was(Who::Partner, COMPETITIVE_MINOR_NO_STOPPER).and(contract_below("3NT")))
        .bid(3, Strain::Notrump)
        .when(always())
        .stops_their_suits()
        .to_play(Goal::NotrumpGame)
        .contested()
}

/// Over partner's no-stopper 3m, without their stopper: 5 of my minor
#[must_use]
pub fn no_stopper_minor_game() -> SuitedNode {
    GenericNode::new(NO_STOPPER_MINOR_GAME)
        .stage(Stage::Messy)
        .notes("Partner's 3 of my minor showed game values without their stopper; I haven't one either: 5 of the minor.")
        .available(last_bid_was(Who::Partner, COMPETITIVE_MINOR_NO_STOPPER).and(contract_below("5C")))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(5, SUIT)
        .when(|_| always())
        .to_play(Goal::AnyGame)
        .contested()
}

/// Partner's suit, a jump: 5-7 with four or more, pre-emptive
#[must_use]
pub fn competitive_jump_raise(params: &Params) -> SuitedNode {
    GenericNode::new(COMPETITIVE_JUMP_RAISE)
        .stage(Stage::CompetitiveSupport)
        .notes(format!("{} HCP with four or more of partner's suit: a jump, pre-emptive.", params.jump_raise))
        // Over a contract below 2♠ (2026-12-17: d* can lower the price
        // enough to offer a jump to the four level, which no hand makes).
        // Not the responder's jump in opener's minor (2026-12-18): that's
        // game values without a stopper ([`competitive_minor_no_stopper`]).
        .available(shared().and(contract_below("2S")).and(!responding().and(opening_bid("1C").or(opening_bid("1D")))))
        .for_each_suit(SuitRole::PartnerLast)
        .bid_jump(1, SUIT)
        .when(|ours| all(vec![at_least(ours, 4), fit(ours)]))
        .strength_priced(params.jump_raise, Cost::Above(3))
        .preemptive()
        .contested()
}

/// Partner's suit, cheapest: 6-9 with a fit, the minimum rising 3 a level
/// above two (the situation doesn't move it)
#[must_use]
pub fn competitive_raise(params: &Params) -> SuitedNode {
    GenericNode::new(COMPETITIVE_RAISE)
        .stage(Stage::CompetitiveSupport)
        .notes(format!(
            "{} HCP with a fit in partner's suit: the cheapest raise; 3 more for each level above two (4♥ needs {}, so never).",
            params.raise,
            params.raise.min + 6
        ))
        .available(shared())
        .for_each_suit(SuitRole::PartnerLast)
        .bid_cheapest(SUIT)
        .when(fit)
        .strength_priced(params.raise, Cost::Above(2))
        .contested()
}

/// A new suit, cheapest: 8+ with five or more, 3 more a level above one
#[must_use]
pub fn competitive_new_suit(params: &Params) -> SuitedNode {
    GenericNode::new(COMPETITIVE_NEW_SUIT)
        .stage(Stage::CompetitiveSupport)
        .notes(format!(
            "{} HCP with five or more cards, at the cheapest level: 3 more for each level above one.",
            params.new_suit
        ))
        // Not opposite a weak two (2026-12-13): it needs 20 at the three
        // level there, always game values, and nothing follows it, so the
        // games answer instead.
        .available(shared().and(!role(Role::Responder).and(weak_two())))
        .for_each_suit(SuitRole::Unbid)
        // At the five level the price (8, 3 more a level) is never met, and
        // 4♠ (over their 4♥ or 3NT) is never reached: up to 4♥.
        .within(SuitRole::CheapestBelow(4, Suit::Spades))
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 5))
        .strength_priced(params.new_suit, Cost::Above(1))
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

/// The advancer, or anyone answering partner's double
fn advancer_notrump() -> Available {
    first_answer().and(advancing()).or(answering_double())
}

/// The responder's free bids: not answering opener's double
fn responder_notrump() -> Available {
    first_answer().and(responding()).and(!partner_just_doubled())
}

/// The notrump nodes: the advancer's and the responder's free bids (3NT is
/// the generic notrump game)
#[must_use]
pub fn notrumps(params: &Params) -> Vec<GenericNode> {
    let (advancer_one, advancer_two) = params.advancer_notrump;
    let (responder_one, responder_two) = params.responder_notrump;
    // The advancer's notrumps also answer opener's negative double: messy.
    let both = |node: SuitedNode, name: &str, messy: &str| {
        GenericNode::from(node).per_stage(&[(Stage::CompetitiveSupport, name), (Stage::Messy, messy)])
    };
    let mut nodes = Vec::new();
    nodes.extend(both(
        notrump(COMPETITIVE_ONE_NT, 1, advancer_notrump(), advancer_one, Some(advancer_two)),
        COMPETITIVE_ONE_NT,
        NEGATIVE_ONE_NT,
    ));
    nodes.extend(both(
        notrump(COMPETITIVE_TWO_NT, 2, advancer_notrump(), advancer_two, Some(GAME)),
        COMPETITIVE_TWO_NT,
        NEGATIVE_TWO_NT,
    ));
    nodes.push(notrump(FREE_ONE_NT, 1, responder_notrump(), responder_one, Some(responder_two)).stage(Stage::CompetitiveSupport).into());
    nodes.push(notrump(FREE_TWO_NT, 2, responder_notrump(), responder_two, Some(GAME)).stage(Stage::CompetitiveSupport).into());
    // 3NT is the generic notrump game's (games.rs): its competitive-support
    // and messy copies need their suits stopped.
    nodes
}

/// The notrump answers to a double, as the advancer's
const ANSWER_NOTRUMPS: [&str; 3] = [COMPETITIVE_ONE_NT, COMPETITIVE_TWO_NT, NOTRUMP_GAME];

/// The notrump nodes' names
pub const NOTRUMPS: [&str; 5] = [COMPETITIVE_ONE_NT, COMPETITIVE_TWO_NT, FREE_ONE_NT, FREE_TWO_NT, NOTRUMP_GAME];

/// X: responder, 5+ (no maximum) with three or more in both unbid suits
#[must_use]
pub fn negative_double(params: &Params) -> SuitedNode<[Suit; 2]> {
    GenericNode::new(NEGATIVE_DOUBLE)
        .stage(Stage::CompetitiveSupport)
        .notes(format!(
            "{} HCP with three or more in both unbid suits, no maximum, over 1♣ to 2♦, 3 more over 2♥ to 3♦, and so on.",
            params.negative_double
        ))
        // Not opposite a weak two: the penalty double below.
        .available(first_answer().and(responding()).and(!weak_two()))
        .for_each_suit(SuitRole::Opponent)
        .with_suit(SuitRole::PartnerLast)
        .double()
        .when(|[theirs, ours]| {
            let unbid = Suit::ASC.into_iter().filter(|suit| *suit != theirs && *suit != ours);
            all(unbid.map(|suit| at_least(suit, 3)).collect())
        })
        .strength_priced(params.negative_double, Cost::Rank)
        .contested()
}

/// X opposite our weak two: penalties (agreed 2026-12-13)
///
/// A negative double asks partner to pick an unbid suit, but the weak two
/// has shown its suit and its strength, and a 5-4 weak two has little to
/// add.  So the double is penalty-ish: four or more of their suit, priced as
/// the negative double (17+ over 2♠, with the side's 6).  Opener passes
/// it: nothing is written after it.
#[must_use]
pub fn weak_two_penalty_double(params: &Params) -> SuitedNode {
    GenericNode::new(WEAK_TWO_PENALTY_DOUBLE)
        .stage(Stage::CompetitiveSupport)
        .notes(format!(
            "Opposite our weak two: four or more of their suit, for penalties; {} TP priced as the negative double, 6 more opposite a weak two.",
            params.negative_double
        ))
        .available(first_answer().and(responding()).and(weak_two()))
        .for_each_suit(SuitRole::Opponent)
        .within(SuitRole::Contract)
        .double()
        .when(|theirs| at_least(theirs, 4))
        .strength_priced(params.negative_double, Cost::Rank)
        .contested()
}

// ---------------------------------------------------------------------------
// Over the cue bid answering a double (2026-12-14), standard structure:
// (1♥) X (P) 2♥, strong and forcing (to game).  The doubler, cheapest first:
// a four-card unbid major (the cheaper with two); else a four-card unbid
// minor, cheapest, with a minimum; 2NT with their suit stopped and a
// minimum; 3NT with it stopped and extras; else their suit again (the cue
// back: strong, or nothing else to say).  The cue-bidder then raises a
// major to game with a fit and game values, passes a minimum answer
// without game values, bids 3NT with their suit stopped (by me, or by
// partner's 2NT), and otherwise plays 5 of a minor: 3NT is only reached with
// their suit stopped by one of us.

/// The doubler's extras over the cue bid: 16+ TP
const CUE_EXTRAS: u8 = 16;

fn extras() -> Pred {
    points(CUE_EXTRAS..)
}

/// The doubler answering the cue bid: four of an unbid major, cheapest
#[must_use]
pub fn cue_answer_major() -> SuitedNode {
    GenericNode::new(CUE_ANSWER_MAJOR)
        .stage(Stage::Messy)
        .notes("Over partner's cue bid: a four-card unbid major, cheapest (with both, the cheaper).")
        .available(after_double_cue_bid())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid_cheapest(SUIT)
        .when(|suit| at_least(suit, 4))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .contested()
}

/// The doubler answering the cue bid: four of an unbid minor, cheapest,
/// with a minimum
#[must_use]
pub fn cue_answer_minor() -> SuitedNode {
    GenericNode::new(CUE_ANSWER_MINOR)
        .stage(Stage::Messy)
        .notes(format!("Over partner's cue bid, no four-card major: a four-card unbid minor, cheapest, with a minimum (below {CUE_EXTRAS} TP)."))
        .available(after_double_cue_bid())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Minor)
        .bid_cheapest(SUIT)
        .when(|suit| all(vec![at_least(suit, 4), not(extras())]))
        .discriminate_suits(vec![SuitDiscriminator::cheapest()])
        .contested()
}

/// The doubler answering the cue bid: 2NT, their suit stopped, a minimum
#[must_use]
pub fn cue_answer_two_notrump() -> FixedNode {
    GenericNode::new(CUE_ANSWER_TWO_NT)
        .stage(Stage::Messy)
        .notes(format!("Over partner's cue bid: 2NT with their suit stopped and a minimum (below {CUE_EXTRAS} TP)."))
        .available(after_double_cue_bid().and(contract_below("2NT")))
        .bid(2, Strain::Notrump)
        .when(not(extras()))
        .stops_their_suits()
        .contested()
}

/// The doubler answering the cue bid: 3NT, their suit stopped, extras
#[must_use]
pub fn cue_answer_three_notrump() -> FixedNode {
    GenericNode::new(CUE_ANSWER_THREE_NT)
        .stage(Stage::Messy)
        .notes(format!("Over partner's cue bid: 3NT with their suit stopped and extras ({CUE_EXTRAS}+ TP)."))
        .available(after_double_cue_bid())
        .bid(3, Strain::Notrump)
        .when(extras())
        .stops_their_suits()
        .to_play(Goal::NotrumpGame)
        .contested()
}

/// The doubler answering the cue bid: their suit again, the cue back: a
/// strong hand, or nothing else to say
#[must_use]
pub fn cue_answer_cue_back() -> SuitedNode {
    GenericNode::new(CUE_ANSWER_CUE_BACK)
        .stage(Stage::Messy)
        .notes("Over partner's cue bid, nothing else clear (a strong hand, say): their suit again, cheapest.")
        .available(after_double_cue_bid())
        .for_each_suit(SuitRole::Contract)
        .bid_cheapest(SUIT)
        .when(|_| always())
        .artificial()
        .contested()
}

/// The doubler's answers to the cue bid, cheapest first
const CUE_ANSWERS: [&str; 5] = [CUE_ANSWER_MAJOR, CUE_ANSWER_MINOR, CUE_ANSWER_TWO_NT, CUE_ANSWER_THREE_NT, CUE_ANSWER_CUE_BACK];

/// The doubler's minimum answers, which the cue-bidder may pass
const CUE_MINIMUM_ANSWERS: [&str; 3] = [CUE_ANSWER_MAJOR, CUE_ANSWER_MINOR, CUE_ANSWER_TWO_NT];

/// The cue-bidder over the doubler's answer below game
fn after_cue_answer() -> Available {
    last_bid_was_any(Who::Partner, &[CUE_ANSWER_MAJOR, CUE_ANSWER_MINOR, CUE_ANSWER_TWO_NT, CUE_ANSWER_CUE_BACK])
}

/// The cue-bidder: game in partner's major, with a fit and game values
#[must_use]
pub fn cue_raise_to_game() -> SuitedNode {
    GenericNode::new(CUE_BIDDER_MAJOR_GAME)
        .stage(Stage::Messy)
        .notes("Over the doubler's major: game in it, with a fit and game values.")
        .available(last_bid_was(Who::Partner, CUE_ANSWER_MAJOR))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when(|suit| all(vec![fit(suit), game_values()]))
        .to_play(Goal::MajorGame)
        .contested()
}

/// The cue-bidder: pass a minimum answer without game values (opposite a
/// balancing double, say)
#[must_use]
pub fn cue_bidder_pass() -> FixedNode {
    GenericNode::new(CUE_BIDDER_PASS)
        .stage(Stage::Messy)
        .notes("Over the doubler's minimum answer, without game values: pass.")
        .available(last_bid_was_any(Who::Partner, &CUE_MINIMUM_ANSWERS[..]).and(contract_below("3NT")))
        .pass(PassKind::Authored)
        .when(not(game_values()))
        .contested()
}

/// The cue-bidder: 3NT over partner's 2NT, which stopped their suit
#[must_use]
pub fn cue_bidder_raises_notrump() -> FixedNode {
    GenericNode::new(CUE_BIDDER_NOTRUMP_RAISE)
        .stage(Stage::Messy)
        .notes("Over the doubler's 2NT (their suit stopped): 3NT.")
        .available(last_bid_was(Who::Partner, CUE_ANSWER_TWO_NT))
        .bid(3, Strain::Notrump)
        .when(always())
        .to_play(Goal::NotrumpGame)
        .contested()
}

/// The cue-bidder: 3NT with their suit stopped
#[must_use]
pub fn cue_bidder_notrump() -> FixedNode {
    GenericNode::new(CUE_BIDDER_NOTRUMP)
        .stage(Stage::Messy)
        .notes("Over the doubler's suit or cue back: 3NT with their suit stopped.")
        .available(after_cue_answer().and(contract_below("3NT")))
        .bid(3, Strain::Notrump)
        .when(always())
        .stops_their_suits()
        .to_play(Goal::NotrumpGame)
        .contested()
}

/// The cue-bidder, with no fit in partner's major and their suit not
/// stopped: 5 of a minor, seven or more between us shown or four of mine
#[must_use]
pub fn cue_bidder_minor_game() -> SuitedNode {
    GenericNode::new(CUE_BIDDER_MINOR_GAME)
        .stage(Stage::Messy)
        .notes("Over the doubler's answer, no major game and their suit not stopped: 5 of a minor: seven or more between us shown, else four of mine (the longer, then the higher).")
        .available(after_cue_answer().and(contract_below("5C")))
        .for_each_suit(SuitRole::NotOpponent)
        .within(SuitRole::Minor)
        .bid(5, SUIT)
        // Seven or more between us shown (partner's minor), else four of mine.
        .when(|suit| any(vec![partnership(PairFact::CombinedLength(suit, 7), Status::Proven), at_least(suit, 4)]))
        .discriminate_suits(longest_then_higher())
        .to_play(Goal::AnyGame)
        .contested()
}

/// The cue-bidder, with nothing else: game in the four-card unbid major the
/// cue bid promised (a 4-3 fit at worst), never 3NT without their suit stopped
#[must_use]
pub fn cue_bidder_my_major() -> SuitedNode {
    GenericNode::new(CUE_BIDDER_MY_MAJOR)
        .stage(Stage::Messy)
        .notes("Over the doubler's answer, nothing else (their suit not stopped, no minor game): 4 of my four-card unbid major.")
        .available(after_cue_answer())
        .for_each_suit(SuitRole::Unbid)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| at_least(suit, 4))
        .discriminate_suits(longest_then_higher())
        .to_play(Goal::MajorGame)
        .contested()
}

/// The cue-bidder's continuations, in order
const CUE_BIDDER: [&str; 6] = [CUE_BIDDER_MAJOR_GAME, CUE_BIDDER_PASS, CUE_BIDDER_NOTRUMP_RAISE, CUE_BIDDER_NOTRUMP, CUE_BIDDER_MINOR_GAME, CUE_BIDDER_MY_MAJOR];

// ---------------------------------------------------------------------------
// Over a cue raise

fn after_cue_raise() -> Available {
    last_bid_was(Who::Partner, CUE_RAISE)
}

/// Combined HCP for game
const GAME_HCP: u8 = 25;

/// An invitation's hands: game possible between us, from my hand and
/// partner's most, and not proven, from partner's least
pub fn inviting(hcp: u8) -> Pred {
    let between = |status| partnership(PairFact::CombinedPoints(hcp), status);
    all(vec![not(between(Status::Denied)), not(between(Status::Proven))])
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
    GenericNode::new(CUE_RAISE_DECLINE)
        .stage(Stage::Messy)
        .notes("Without game values: 3 of the suit partner raised.")
        .available(after_cue_raise())
        .for_each_suit(SuitRole::OwnLast)
        .bid(3, SUIT)
        .when(|_| not(game_values()))
        .declines(Goal::AnyGame)
        .contested()
}

/// 4 of our major: game values
#[must_use]
pub fn cue_raise_accept() -> SuitedNode {
    GenericNode::new(CUE_RAISE_ACCEPT)
        .stage(Stage::Messy)
        .notes("Game values: 4 of the major partner raised.")
        .available(after_cue_raise())
        .for_each_suit(SuitRole::OwnLast)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(|_| game_values())
        .accepts(Goal::MajorGame)
        .contested()
}

// Game values in a minor partner cue-raised: the generic notrump game (their
// suits stopped) or the minor game (28 proven); short of 28 and without a
// stopper, 5 of the minor below.  Later, control or cue bids may explore
// here (see the cue-bid work in notes/lines.md).

/// 5 of our minor: game values but no stopper for 3NT and 28 not proven
/// (2026-12-13)
///
/// Deleting the cue-raise 3NT left a hole: P P 1♠ (2♦) P (2♠) P ? with
/// 62.T8.AQJ954.AK5 has game values (so no decline) but neither the minor
/// game's 28 nor a spade stopper, and passed the cue bid.  5m rather than
/// 4m: nothing is written over 4m, so partner would pass it short of game.
#[must_use]
pub fn cue_raise_minor_game() -> SuitedNode {
    GenericNode::new(CUE_RAISE_MINOR_GAME)
        .stage(Stage::Messy)
        .notes("Game values, no stopper for 3NT: 5 of the minor partner raised.")
        .available(after_cue_raise())
        .for_each_suit(SuitRole::OwnLast)
        .within(SuitRole::Minor)
        .bid(5, SUIT)
        .when(|_| all(vec![game_values(), not(combined(MINOR_GAME_POINTS))]))
        .accepts(Goal::AnyGame)
        .contested()
}

// ---------------------------------------------------------------------------
// Opener reopens: 1x-(1y or 2y)-P-P-?
//
// Short in their suit (0-1), opener doubles: 9+ over a one-level overcall,
// 12+ over two, 3 more a level.  With 2+ of theirs: a six-card suit, a new
// four-card suit or notrump with their suit stopped, cheapest, at 12+ a
// one-level bid and 3 more a level.  Otherwise (long in theirs, say) pass.

/// Opener's first rebid once the opponents have bid and partner hasn't:
/// the balancing seat 1x (1y) P (P) ?, and since d* (2026-12-17) over
/// their raise 1x (1y) P (2y) ? or their bid after partner's pass
/// 1x (P) P (1y) ?, priced by d*
/// against the reopening index (1♦ (1♥) P (P) ?)
fn reopening() -> Available {
    role(Role::Opener)
        // Scope (2026-12-17): the balancing seat as before, then one suit
        // of theirs, raised or bid after partner's pass; other lines (two
        // suits of theirs, a double) wait, since the reopening double's
        // answers aren't written over two suits.
        .and(balancing().and(bid_count(2)).and(!complex()).or(line("1x 1y P 2y")).or(line("1x P P 1y")).or(line("1x P P 2y")))
        .and(!has_acted(Who::Partner))
        // Not our weak two (2026-12-18: no reopening there; its answers
        // aren't written opposite a 6-11 hand).
        .and(opening_level(1))
        .and(contract_at_most(2))
}

/// X: short in their suit, or 18+ with any shape (2026-12-13, as the
/// overcaller's strong double): after a suit to show, before notrump
#[must_use]
pub fn reopening_double(params: &Params) -> SuitedNode {
    let strong = params.reopening_strong;
    GenericNode::new(REOPENING_DOUBLE)
        .stage(Stage::Reopening)
        .notes(format!(
            "0-1 cards in their suit, or {strong}+ TP with any shape: {} TP over 1♥ to 2♦, 3 fewer over 1♦, 3 more over 2♥ to 3♦, and so on.",
            params.reopening_double
        ))
        .available(reopening())
        .for_each_suit(SuitRole::Opponent)
        .double()
        .when(move |theirs| any(vec![not(at_least(theirs, 2)), points(strong..)]))
        .strength_priced(params.reopening_double, Cost::Rank)
        .contested()
}

/// Opener's own suit again, cheapest: six or more
#[must_use]
pub fn reopening_own_suit(params: &Params) -> SuitedNode<[Suit; 2]> {
    GenericNode::new(REOPENING_OWN_SUIT)
        .stage(Stage::Reopening)
        .notes(format!(
            "Six or more cards in my suit and 2+ of theirs, cheapest: {} HCP at one level, 3 more a level.",
            params.reopening_bid
        ))
        .available(reopening())
        .for_each_suit(SuitRole::Own)
        .with_suit(SuitRole::Opponent)
        .bid_cheapest(SUIT)
        .when(|[own, theirs]| all(vec![at_least(own, 6), at_least(theirs, 2)]))
        .strength_priced(params.reopening_bid, Cost::Above(1))
        .contested()
}

/// A new suit, cheapest: five or more (2026-12-12: a second suit shown in
/// competition needs five)
#[must_use]
pub fn reopening_new_suit(params: &Params) -> SuitedNode<[Suit; 2]> {
    GenericNode::new(REOPENING_NEW_SUIT)
        .stage(Stage::Reopening)
        .notes(format!(
            "Five or more cards in a new suit and 2+ of theirs, cheapest: {} HCP at one level, 3 more a level.",
            params.reopening_bid
        ))
        .available(reopening())
        .for_each_suit(SuitRole::Unbid)
        // A lower suit: with five of a higher one, opener would have opened
        // it.  So one suit at most, nothing to choose.
        .within(SuitRole::BelowOpening)
        .with_suit(SuitRole::Opponent)
        .bid_cheapest(SUIT)
        .when(|[suit, theirs]| all(vec![at_least(suit, 5), at_least(theirs, 2)]))
        .strength_priced(params.reopening_bid, Cost::Above(1))
        .contested()
}

/// Notrump, cheapest, with their suit stopped
#[must_use]
pub fn reopening_notrump(params: &Params) -> SuitedNode {
    GenericNode::new(REOPENING_NOTRUMP)
        .stage(Stage::Reopening)
        .notes(format!("Their suit stopped, cheapest: {} HCP at one level, 3 more a level.", params.reopening_bid))
        .available(reopening().and(!weak_two()))
        .for_each_suit(SuitRole::Opponent)
        .bid_cheapest(Strain::Notrump)
        .when(|theirs| at_least(theirs, 2))
        .stops_their_suits()
        .strength_priced(params.reopening_bid, Cost::Above(1))
        .contested()
}

/// Every node here
#[must_use]
pub fn nodes(params: &Params) -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = ANSWERS.iter().flat_map(|answers| answers.nodes(params)).collect();
    nodes.extend([
        cue_raise(params).into(),
        competitive_jump_raise(params).into(),
        competitive_raise(params).into(),
        competitive_new_suit(params).into(),
        negative_double(params).into(),
        weak_two_penalty_double(params).into(),
        cue_raise_decline().into(),
        cue_raise_accept().into(),
        cue_raise_minor_game().into(),
        cue_answer_major().into(),
        cue_answer_minor().into(),
        cue_answer_two_notrump().into(),
        cue_answer_three_notrump().into(),
        cue_answer_cue_back().into(),
        cue_raise_to_game().into(),
        cue_bidder_pass().into(),
        cue_bidder_raises_notrump().into(),
        cue_bidder_notrump().into(),
        cue_bidder_minor_game().into(),
        cue_bidder_my_major().into(),
        competitive_minor_no_stopper().into(),
        reopening_double(params).into(),
        reopening_own_suit(params).into(),
        reopening_new_suit(params).into(),
        reopening_notrump(params).into(),
    ]);
    nodes.extend(notrumps(params));
    nodes
}


/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    let mut shared = vec![CUE_RAISE, COMPETITIVE_JUMP_RAISE, COMPETITIVE_RAISE, COMPETITIVE_NEW_SUIT, WEAK_TWO_PENALTY_DOUBLE];
    shared.extend(NOTRUMPS);
    shared.push(NEGATIVE_DOUBLE);
    shared.push(COMPETITIVE_MINOR_NO_STOPPER);

    let mut discriminators = vec![
        Discriminator::in_order(&[REOPENING_OWN_SUIT, REOPENING_NEW_SUIT, REOPENING_DOUBLE, REOPENING_NOTRUMP])
            .named("reopening: my six-card suit, a new suit, the double, notrump"),
        Discriminator::in_order(&shared).named("competition: fit, new suit, notrump, negative double"),
        Discriminator::in_order(&CUE_ANSWERS).named("over the cue: a major, a minimum minor, 2NT, 3NT, the cue back"),
        Discriminator::in_order(&CUE_BIDDER).named("cue-bidder: major game, pass a minimum, 3NT stopped, a minor game"),
        Discriminator::prefer("cue-raised minor: 3NT with the stopper, else 5m", &[NOTRUMP_GAME], &[CUE_RAISE_MINOR_GAME]),
    ];
    discriminators.extend(ANSWERS.iter().flat_map(Answers::discriminators));
    discriminators
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package(params: &Params) -> crate::system::author::Authored {
    crate::system::author::Authored::new(nodes(params), discriminators())
}
