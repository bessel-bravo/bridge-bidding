//! The generic game nodes: where every line toward game ends.
//!
//! Each reads only shown facts, so one node serves every auction:
//!
//! - Major game: 4M with a proven fit and game values.
//! - Notrump game: 3NT with game values; a major game with a proven fit
//!   comes first.
//! - Minor game: 5m with a proven fit and 28+ total points between us proven; a major
//!   game and 3NT come first, so it's reached past 3NT (after 4m, say), and
//!   never past our 3NT game (an artificial 3NT, such as a gambling one, can
//!   still be left).
//!
//! Game values come from combined total points, read against what partner has shown
//! (see [`Margin::game_bar`](crate::system::goal::Margin::game_bar)):
//!
//! - Mandatory: 25 proven, or 24 proven with 27 still possible.  So 10
//!   opposite a 15-17 1NT, and nothing opposite a decline.
//! - Accepting an invitation (partner's last bid `invites`): 24 proven.  So
//!   13 opposite an 11-12 invitation, 16 opposite an 8-9 one.
//! - Lower where the system says so ([`margin`]).
//!
//! None of these numbers is written in a node.
//!
//! Every other node outranks these ([`discriminators`]): a forcing, exploring,
//! inviting or signing-off bid comes first, so 3NT is what's left once
//! nothing explores a major any more.  In competition a proven major game
//! comes first instead, and is there as soon as I've acted (a double too)
//! or the opponents have: they take room, so get there.  The splinter and strong 2♣ only lower
//! the bar ([`margin`]), so they end here too.

use crate::system::view::Stage;
use crate::abstractions::knowledge::{PairFact, Status, fit, game_values};
use crate::constraint::{Pred, all, always, any, not, partnership};
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{at_least, shape, stopper};
use contract_bridge::Suit;
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode};
use crate::system::available::{Available, competitive, agreed_major, our_game, game_forced, interfered, their_contract, contract_below, has_acted, our_notrump_game, partner_limited, partner_natural_notrump, has_bid, last_bid_was, last_bid_was_any, opening_was, role};
use crate::system::goal::{Goal, Margin};
use crate::system::view::{Role, Who};
use contract_bridge::Strain;
use crate::blocks::constructive::openings::{ONE_NOTRUMP, STRONG_TWO_CLUBS, TWO_NOTRUMP};
use crate::blocks::constructive::major_responses::SPLINTER;
use crate::blocks::constructive::major_games::{
    BETTER_MINOR, FORCING_NOTRUMP_INVITE, MINOR_JUMP_REBID, MINOR_RAISE, MINOR_REVERSE, MINOR_SECOND_SUIT_JUMP, OPENER_SPLINTER,
    REVERSE,
};
use crate::blocks::competitive::overcalls::STRONG_DOUBLE_NOTRUMP;
use crate::blocks::competitive::first_answers::CUE_BIDS;
use crate::blocks::weak_twos::responses::{FIVE_FOUR_MAXIMUM, FIVE_FOUR_MINIMUM};
use crate::blocks::weak_twos::openings::MULTI_STRONG_REBID;
use crate::blocks::constructive::passed_hand::DRURY_THREE_M;
use crate::blocks::competitive::overcalls::STRONG_DOUBLE_MAJOR;
use crate::blocks::competitive::overcalls::STRONG_DOUBLE_MINOR;
use crate::blocks::constructive::invites::INVITE_IN_A_FIT;
use crate::blocks::constructive::notrump_games::TWO_SUITED_OPENER_INVITES;

/// The node 'Drury 2♦: invite'
pub const DRURY_TWO_DIAMONDS_INVITE: &str = "Drury 2♦: invite";
/// The node 'multi ask: minimum hearts'
pub const MULTI_ASK_MINIMUM_HEARTS: &str = "multi ask: minimum hearts";
/// The node 'multi ask: minimum spades'
pub const MULTI_ASK_MINIMUM_SPADES: &str = "multi ask: minimum spades";
/// The node 'multi ask: maximum hearts'
pub const MULTI_ASK_MAXIMUM_HEARTS: &str = "multi ask: maximum hearts";
/// The node 'multi ask: maximum spades'
pub const MULTI_ASK_MAXIMUM_SPADES: &str = "multi ask: maximum spades";
/// The node 'notrump small slam'
pub const NOTRUMP_SMALL_SLAM: &str = "notrump small slam";
/// The node 'notrump grand slam'
pub const NOTRUMP_GRAND_SLAM: &str = "notrump grand slam";

/// The node 'quantitative 4NT'
pub const QUANTITATIVE_FOUR_NT: &str = "quantitative 4NT";
/// The node 'quantitative 5NT'
pub const QUANTITATIVE_FIVE_NT: &str = "quantitative 5NT";

/// The node 'major game'
pub const MAJOR_GAME: &str = "major game";
/// The node 'notrump game'
pub const NOTRUMP_GAME: &str = "notrump game";

/// The node 'minor game'
pub const MINOR_GAME: &str = "minor game";
/// The node 'major game: shapely': a 9+ fit and shortness, 22+
pub const SHAPELY_MAJOR_GAME: &str = "major game: shapely";
/// The node 'notrump game: stoppers unproven'
pub const NOTRUMP_GAME_UNPROVEN: &str = "notrump game: stoppers unproven";
/// The node 'major game: 5-2'
pub const CRAPPY_MAJOR_GAME: &str = "major game: 5-2";
/// The node 'minor escape: 4m', 3NT disproven
pub const MINOR_ESCAPE: &str = "minor escape: 4m";
/// The node 'notrump game: last resort', 3NT disproven and nothing else
pub const NOTRUMP_GAME_LAST_RESORT: &str = "notrump game: last resort";
/// The node 'major game' when responding to our 1NT or 2NT
pub const MAJOR_GAME_RESPONDING: &str = "major game (responding)";
/// The node 'minor game' when responding to our 1NT or 2NT
pub const MINOR_GAME_RESPONDING: &str = "minor game (responding)";
/// The node 'notrump game: stoppers unproven' when responding to our 1NT or 2NT
pub const NOTRUMP_GAME_UNPROVEN_RESPONDING: &str = "notrump game: stoppers unproven (responding)";

/// Combined total points proven for a minor game (agreed 2026-12-11)
pub const MINOR_GAME_POINTS: u8 = 28;


/// The generic game, notrump slam and quantitative nodes' names: every
/// other node comes first
pub const GAMES: [&str; 12] = [
    MAJOR_GAME,
    SHAPELY_MAJOR_GAME,
    NOTRUMP_GAME,
    MINOR_GAME,
    NOTRUMP_GAME_UNPROVEN,
    CRAPPY_MAJOR_GAME,
    MINOR_ESCAPE,
    NOTRUMP_GAME_LAST_RESORT,
    NOTRUMP_SMALL_SLAM,
    NOTRUMP_GRAND_SLAM,
    QUANTITATIVE_FOUR_NT,
    QUANTITATIVE_FIVE_NT,
];

/// Combined total points for 6NT
pub const SMALL_SLAM_POINTS: u8 = 34;
/// Combined total points for 7NT
pub const GRAND_SLAM_POINTS: u8 = 37;

/// The notrump slams, by total points alone: 6NT at 34 proven, 7NT at 37
/// (agreed 2026-11-13; 6NT back at 34 2026-12-12).  TODO: suited slams (tricks, key cards and controls) and
/// grand slams.
const SLAMS: [(&str, u8, u8); 2] =
    [(NOTRUMP_SMALL_SLAM, 6, SMALL_SLAM_POINTS), (NOTRUMP_GRAND_SLAM, 7, GRAND_SLAM_POINTS)];

/// The quantitative invitations: 4NT for 6NT, 5NT for 7NT
const QUANTITATIVE: [(&str, u8, u8); 2] =
    [(QUANTITATIVE_FOUR_NT, 4, SMALL_SLAM_POINTS), (QUANTITATIVE_FIVE_NT, 5, GRAND_SLAM_POINTS)];

/// Either partner, once partner has bid: the opening side, or the
/// overcalling side (a 1NT overcall's system on, say)
fn our_auction() -> Available {
    has_bid(Who::Partner)
}

/// 4M: a proven fit and game values
///
/// Not as a first response: there the raises, transfers and Jacoby show the
/// fit first, and 4 of a major can mean something else (a splinter).
#[must_use]
pub fn major_game() -> SuitedNode {
    GenericNode::new(MAJOR_GAME)
        .notes("A proven major fit and game values: game in it. With fits in both, the longer, then spades.")
        // Not straight over the cue bid answering a double: the doubler
        // shows the major first (2026-12-14).
        .available(our_auction().and(has_acted(Who::Me).or(competitive())).and(!last_bid_was_any(Who::Partner, &CUE_BIDS)))
        .for_each_suit(SuitRole::Major)
        .within(SuitRole::NotOpponent)
        .bid(4, SUIT)
        .when_seen(|view, suit, _| all(vec![any(vec![fit(suit), seven_in_one_hand(view, suit)]), game_values()]))
        .discriminate_suits(game_suits())
        .to_play(Goal::MajorGame)
        .contested()
}

/// Seven or more in the suit in one hand: mine, or partner's proven (a
/// pre-emptive 3M, say)
///
/// Not past a proven fit in the other major, which is the agreed strain
/// (the game suits' order only chooses between bids still on offer).
fn seven_in_one_hand(view: &crate::system::view::AuctionView<'_>, suit: Suit) -> Pred {
    let seven = if view.proves(Who::Partner, &at_least(suit, 7)) { always() } else { at_least(suit, 7) };
    let other = if suit == Suit::Hearts { Suit::Spades } else { Suit::Hearts };
    all(vec![seven, not(fit(other))])
}

/// Choosing the suit of a game (agreed 2026-12-29): the longest proven fit,
/// then the more even split (4-4 beats 5-3 beats 6-2), then the higher
#[must_use]
pub fn game_suits() -> Vec<crate::system::author::SuitDiscriminator> {
    use crate::system::author::SuitDiscriminator;
    vec![
        SuitDiscriminator::new("the longest fit", |a, b| {
            any((2..=13).map(|n| all(vec![combined_length(a, n), not(combined_length(b, n))])).collect())
        }),
        SuitDiscriminator::new("the more even split", |a, b| partnership(PairFact::MoreEvenFit(a, b), Status::Proven)),
        SuitDiscriminator::higher_ranking(),
    ]
}

/// Proven combined length in a suit
fn combined_length(suit: Suit, length: u8) -> Pred {
    partnership(PairFact::CombinedLength(suit, length), Status::Proven)
}

/// Responder's first call over our 1NT or 2NT opening
fn over_our_notrump() -> Available {
    role(Role::Responder).and(opening_was(ONE_NOTRUMP).or(opening_was(TWO_NOTRUMP)))
}

/// The generic game states beyond the plain ones: once I've bid, in
/// continuation and messy auctions (one copy each, [`STATE_STAGES`])
///
/// Never a pull from our own game (3NT to a 5-2 4M, say), and not in a
/// game-forcing auction they've bid into, which has its coded menu
/// (`competitive::part_scores`: own suit, minor fit, 3NT stopped, the
/// cheapest game).
fn continuation_game() -> Available {
    let forced_in_competition = crate::system::available::stage(Stage::Messy).and(game_forced()).and(competitive());
    // The relay's 3NT denies the other major's stopper: responder without
    // it goes on (2026-12-29).
    let pullable = last_bid_was(Who::Partner, crate::blocks::constructive::major_games::RELAY_THREE_NT);
    our_auction().and(has_acted(Who::Me)).and((!our_game()).or(pullable)).and(!forced_in_competition)
}

/// 4M with a 9+ fit and a singleton or void (mine, or partner's shown):
/// 22+ TP between us proven (agreed 2026-12-29)
#[must_use]
pub fn shapely_major_game() -> SuitedNode {
    GenericNode::new(SHAPELY_MAJOR_GAME)
        .notes(format!("A 9+ fit in the major and a singleton or void between us, {SHAPELY_POINTS}+ TP proven: game in it."))
        .available(continuation_game())
        .for_each_suit(SuitRole::Major)
        .within(SuitRole::NotOpponent)
        .bid(4, SUIT)
        .when_seen(|view, suit, _| {
            let sides: Vec<Suit> = Suit::ASC.into_iter().filter(|side| *side != suit).collect();
            let partner_short = sides.iter().any(|side| view.proves(Who::Partner, &not(at_least(*side, 2))));
            let short = if partner_short { always() } else { any(sides.iter().map(|side| not(at_least(*side, 2))).collect()) };
            all(vec![combined_length(suit, 9), short, combined(SHAPELY_POINTS)])
        })
        .discriminate_suits(game_suits())
        .shape_game()
        .to_play(Goal::MajorGame)
}

/// The shapely major game's points
pub const SHAPELY_POINTS: u8 = 22;

/// A major's stopper is disproven: partner has shown none, and I don't
/// cover it either
fn disproven(view: &crate::system::view::AuctionView<'_>, major: Suit) -> Pred {
    if view.proves(Who::Partner, &not(stopper(major))) { not(covered(major)) } else { crate::constraint::never() }
}

/// No major's stopper disproven
fn none_disproven(view: &crate::system::view::AuctionView<'_>) -> Pred {
    all(MAJORS.iter().map(|major| not(disproven(view, *major))).collect())
}

/// 3NT, stoppers neither proven nor disproven: game values (agreed
/// 2026-12-29), below the minor game
#[must_use]
pub fn notrump_game_unproven() -> FixedNode {
    GenericNode::new(NOTRUMP_GAME_UNPROVEN)
        .notes("Game values, the major stoppers neither proven nor disproven: 3NT, to play.")
        .available(continuation_game())
        .bid(3, Strain::Notrump)
        .when_seen(|view, _| all(vec![game_values(), none_disproven(view)]))
        .to_play(Goal::NotrumpGame)
}

/// 4M on a 5-2 (a 7-card) fit: game values, when 3NT is no better
#[must_use]
pub fn crappy_major_game() -> SuitedNode {
    GenericNode::new(CRAPPY_MAJOR_GAME)
        .notes("Game values and a 7-card major fit (5-2) between us: game in it, when nothing better is proven.")
        .available(continuation_game())
        .for_each_suit(SuitRole::Major)
        .within(SuitRole::NotOpponent)
        .bid(4, SUIT)
        .when_seen(|view, suit, _| {
            // Pulling our 3NT (the relay's): only with a stopper disproven.
            let pulling = if view.our_game() { any(MAJORS.iter().map(|major| disproven(view, *major)).collect()) } else { always() };
            all(vec![combined_length(suit, 7), game_values(), pulling])
        })
        .discriminate_suits(game_suits())
        .to_play(Goal::MajorGame)
}

/// 4m: game values, 3NT disproven (a major nobody stops), and a 7+ minor
/// fit (agreed 2026-12-29: ideally 8+); partner bids 5m with the points
#[must_use]
pub fn minor_escape() -> SuitedNode {
    GenericNode::new(MINOR_ESCAPE)
        .notes("Game values, but a major neither of us stops: 4 of our minor (7+ between us). Partner bids 5 with the points for it.")
        .available(continuation_game().and(contract_below("4D")))
        .for_each_suit(SuitRole::Minor)
        .within(SuitRole::NotOpponent)
        .bid(4, SUIT)
        .when_seen(|view, suit, _| {
            let any_disproven = any(MAJORS.iter().map(|major| disproven(view, *major)).collect());
            all(vec![game_values(), combined_length(suit, 7), any_disproven])
        })
        .discriminate_suits(game_suits())
}

/// 3NT as a last resort: game values with a stopper disproven and no other
/// game to bid, rather than stop short of game
#[must_use]
pub fn notrump_game_last_resort() -> FixedNode {
    GenericNode::new(NOTRUMP_GAME_LAST_RESORT)
        .notes("Game values, a major stopper disproven, and no other game: 3NT anyway.")
        .available(continuation_game())
        .bid(3, Strain::Notrump)
        .when(game_values())
        .to_play(Goal::NotrumpGame)
}

/// 3NT, stoppers proven: game values, every major covered between us or
/// both hands balanced ([`notrump_safe`]); in competition their suits
/// stopped (the contested copies)
///
/// The notrump game states (agreed 2026-12-29, `notes/3nt.md`): this one,
/// then (below the minor game) stoppers unproven, then a last resort.
#[must_use]
pub fn notrump_game() -> FixedNode {
    GenericNode::new(NOTRUMP_GAME)
        .notes("Game values, once nothing else explores and there's no major game to bid: 3NT, to play.")
        // Partner's double counts: 3NT answers a takeout or negative double
        // (their suits stopped), as the competitive 3NT did.
        .available(has_acted(Who::Partner))
        .bid(3, Strain::Notrump)
        .when_seen(|view, _| all(vec![game_values(), notrump_safe(view)]))
        .to_play(Goal::NotrumpGame)
}

/// A major is covered for notrump by this hand (agreed 2026-12-12): a
/// stopper in it (A, Kx, Qxx), four or more cards, or five or more between
/// us proven (my cards and partner's shown)
#[must_use]
pub fn covered(major: Suit) -> Pred {
    any(vec![
        stopper(major),
        at_least(major, 4),
        partnership(PairFact::CombinedLength(major, 5), Status::Proven),
    ])
}

/// Whether 3NT is safe, given what partner has shown (agreed 2026-12-14):
/// both hands balanced (mine, and partner's proven), or every suspect major
/// covered between us.  A major is suspect unless partner has shown four or
/// a stopper in it; otherwise I must cover it ([`covered`]).
#[must_use]
pub fn notrump_safe(view: &crate::system::view::AuctionView<'_>) -> Pred {
    // Uncontested only: after interference, their suits need stopping
    // instead (the contested copies), and the majors aren't asked.
    if view.interfered() || view.competitive() {
        return always();
    }
    let partner_covers = |major: Suit| view.proves(Who::Partner, &stopper(major));
    let majors = all(MAJORS.iter().filter(|major| !partner_covers(**major)).map(|major| covered(*major)).collect());
    if view.proves(Who::Partner, &shape(ShapeClass::Balanced)) {
        any(vec![shape(ShapeClass::Balanced), majors])
    } else {
        majors
    }
}

/// The majors, for notrump cover
const MAJORS: [Suit; 2] = [Suit::Hearts, Suit::Spades];

/// 5m: a proven minor fit and 28+ total points between us proven
///
/// After a major game and 3NT: in practice where 3NT has been passed by (the
/// minor escapes at the 4 level, say).
#[must_use]
pub fn minor_game() -> SuitedNode {
    GenericNode::new(MINOR_GAME)
        .notes(format!("A proven 9+ minor fit and game values, or an 8+ fit and {MINOR_GAME_POINTS}+ TP between us proven: game in it. With fits in both, the longer, then diamonds."))
        // A fallback for when we can't get to 3NT, never a pull from it, nor
        // from game in an agreed major.
        .available(
            our_auction()
                .and(has_acted(Who::Me).or(competitive()))
                .and(!our_notrump_game())
                .and(!(our_game().and(agreed_major()))),
        )
        .for_each_suit(SuitRole::Minor)
        .within(SuitRole::NotOpponent)
        .bid(5, SUIT)
        .when(|suit| any(vec![all(vec![combined_length(suit, 9), game_values()]), all(vec![fit(suit), combined(MINOR_GAME_POINTS)])]))
        .discriminate_suits(game_suits())
        .to_play(Goal::AnyGame)
}

/// 6NT or 7NT: the combined total points proven
fn notrump_slam(name: &str, level: u8, hcp: u8) -> FixedNode {
    GenericNode::new(name)
        .notes(format!("{hcp}+ TP between us proven: {level}NT, whatever the shape. TODO: suited slams."))
        // Only by points, before 4NT (after a key-card ask the slam is placed
        // there), or answering a quantitative invitation.
        .available(
            our_auction().and(
                contract_below("4NT")
                    .or(last_bid_was_any(Who::Partner, &[QUANTITATIVE_FOUR_NT, QUANTITATIVE_FIVE_NT])),
            ),
        )
        .bid(level, Strain::Notrump)
        .when(combined(hcp))
}

/// How wide partner's shown range may be for a quantitative invitation:
/// 15-17, 20-21, 12-14, 18-19 and 22-24
const QUANTITATIVE_PARTNER_WIDTH: u8 = 3;

/// 4NT or 5NT, quantitative: the slam's points possible between us, but not
/// proven; with no major agreed (there 4NT asks for key cards)
///
/// 5NT also needs 6NT's points proven, so partner can always bid 6NT.
/// Partner accepts with the generic slam, once the points are proven, and
/// declines a 4NT by passing.  No shape gate: every suited slam line comes
/// first.
///
/// Only over the notrump system (1NT, 2NT) and 1m-1M-1NT (agreed
/// 2026-12-12).  TODO: maybe extend to 1x-1y-2NT (18-21, wider than 3):
/// 15 bids 4NT (opener passes with 18, 6NT with 19-21), 16-17 bid 6NT,
/// 18 bids 5NT (opener 7NT with 19+), 19+ bids 7NT.
fn quantitative(name: &str, level: u8, hcp: u8) -> FixedNode {
    let floor = if level == 5 { combined(SMALL_SLAM_POINTS) } else { always() };
    let below = if level == 5 { "5NT" } else { "4NT" };
    GenericNode::new(name)
        .notes(format!("{hcp}+ TP between us possible but not proven, no major agreed: invites {}NT.", level + 2))
        // Only directly over partner's natural notrump, limited to 3 wide
        // (1NT, 2NT, 1m-1M-1NT, 1x-1y-2NT, 2♣-2♦-2NT; 2026-12-12): never
        // after fourth suit forcing, over a suit rebid, or opposite an
        // unlimited hand.
        .available(
            our_auction()
                .and(contract_below(below))
                .and(!agreed_major())
                .and(partner_natural_notrump())
                .and(partner_limited(QUANTITATIVE_PARTNER_WIDTH)),
        )
        .bid(level, Strain::Notrump)
        .when(all(vec![floor, partnership(PairFact::CombinedPoints(hcp), Status::Open)]))
}

fn combined(hcp: u8) -> Pred {
    partnership(PairFact::CombinedPoints(hcp), Status::Proven)
}

/// The generic game and notrump slam nodes
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = vec![major_game().into(), minor_game().into(), notrump_game().into()];
    nodes.extend(SLAMS.iter().map(|(name, level, hcp)| GenericNode::from(notrump_slam(name, *level, *hcp))));
    nodes.extend(QUANTITATIVE.iter().map(|(name, level, hcp)| GenericNode::from(quantitative(name, *level, *hcp))));
    // Responding to our 1NT or 2NT (agreed 2026-12-29): the game states
    // reach back there too, unlike other first responses.
    let responding = [
        GenericNode::from(major_game()).restaged(Stage::Responding, MAJOR_GAME_RESPONDING, over_our_notrump()),
        GenericNode::from(minor_game()).restaged(Stage::Responding, MINOR_GAME_RESPONDING, over_our_notrump()),
        GenericNode::from(notrump_game_unproven()).restaged(Stage::Responding, NOTRUMP_GAME_UNPROVEN_RESPONDING, over_our_notrump()),
    ];
    let states: Vec<GenericNode> = [
        GenericNode::from(shapely_major_game()),
        notrump_game_unproven().into(),
        crappy_major_game().into(),
        minor_escape().into(),
        notrump_game_last_resort().into(),
    ]
    .into_iter()
    .zip(STATE_STAGES)
    .flat_map(|(node, stages)| node.per_stage(stages))
    // In competition, 3NT needs their suits stopped.
    .map(|node| match node.name.as_str() {
        NOTRUMP_GAME_UNPROVEN_MESSY | NOTRUMP_GAME_LAST_RESORT_MESSY => {
            node.contested_with_their_suits_stopped(our_auction())
        }
        _ => node,
    })
    .collect();
    nodes
        .into_iter()
        .zip(STAGES)
        .flat_map(|(node, stages)| node.per_stage(stages))
        .chain(states)
        .chain(responding)
        .flat_map(|node| match node.name.as_str() {
            NOTRUMP_GAME_COMPETITIVE => {
                // As partner's bid left it, where they haven't interfered
                // (over our 1NT overcall, say).
                let plain = node.clone().and_available(has_bid(Who::Partner));
                // Their suits stopped, after interference or answering
                // partner's double; not over a bare takeout double (1♦ X ?),
                // where the competitive 3NT was never written.
                let theirs = has_bid(Who::Lho).or(has_bid(Who::Rho));
                let mut stopped = node
                    .contested_with_their_suits_stopped(theirs.and(interfered().or(!has_bid(Who::Partner))));
                NOTRUMP_GAME_COMPETITIVE_STOPPED.clone_into(&mut stopped.name);
                vec![plain, stopped]
            }
            NOTRUMP_GAME_MESSY => vec![node.contested_with_their_suits_stopped((!interfered()).or(their_contract().and(!game_forced())))],
            _ => vec![node],
        })
        .collect()
}

// The copies offered after interference need every suit of theirs stopped
// (2026-12-12): the notrump game in competitive support, a second copy
// after interference (every natural 3NT there, 2026-12-13: it replaced the
// first answers' competitive 3NT; where they haven't interfered, as over
// our 1NT overcall, the plain copy needs no stopper), and in
// the messy auction over their natural contract (as before where they
// haven't interfered).

/// Each generic node's stages, in [`nodes`] order
const STAGES: [&[(Stage, &str)]; 7] = [
        &[(Stage::Continuation, MAJOR_GAME), (Stage::CompetitiveSupport, MAJOR_GAME_COMPETITIVE), (Stage::Messy, MAJOR_GAME_MESSY)],
        &[(Stage::Continuation, MINOR_GAME), (Stage::CompetitiveSupport, MINOR_GAME_COMPETITIVE), (Stage::Messy, MINOR_GAME_MESSY)],
        &[(Stage::Continuation, NOTRUMP_GAME), (Stage::Responding, NOTRUMP_GAME_RESPONDING), (Stage::CompetitiveSupport, NOTRUMP_GAME_COMPETITIVE), (Stage::Messy, NOTRUMP_GAME_MESSY)],
        &[(Stage::Continuation, NOTRUMP_SMALL_SLAM), (Stage::Responding, NOTRUMP_SMALL_SLAM_RESPONDING), (Stage::CompetitiveSupport, NOTRUMP_SMALL_SLAM_COMPETITIVE), (Stage::Messy, NOTRUMP_SMALL_SLAM_MESSY)],
        &[(Stage::Continuation, NOTRUMP_GRAND_SLAM), (Stage::Responding, NOTRUMP_GRAND_SLAM_RESPONDING), (Stage::CompetitiveSupport, NOTRUMP_GRAND_SLAM_COMPETITIVE), (Stage::Messy, NOTRUMP_GRAND_SLAM_MESSY)],
        &[(Stage::Continuation, QUANTITATIVE_FOUR_NT), (Stage::Responding, QUANTITATIVE_FOUR_NT_RESPONDING), (Stage::CompetitiveSupport, QUANTITATIVE_FOUR_NT_COMPETITIVE), (Stage::Messy, QUANTITATIVE_FOUR_NT_MESSY)],
        &[(Stage::Continuation, QUANTITATIVE_FIVE_NT), (Stage::Responding, QUANTITATIVE_FIVE_NT_RESPONDING), (Stage::CompetitiveSupport, QUANTITATIVE_FIVE_NT_COMPETITIVE), (Stage::Messy, QUANTITATIVE_FIVE_NT_MESSY)],
];

/// The game states' stages, in [`nodes`] order (agreed 2026-12-29): never
/// in competitive support, where I haven't bid yet
const STATE_STAGES: [&[(Stage, &str)]; 5] = [
    &[(Stage::Continuation, SHAPELY_MAJOR_GAME), (Stage::Messy, SHAPELY_MAJOR_GAME_MESSY)],
    &[(Stage::Continuation, NOTRUMP_GAME_UNPROVEN), (Stage::Messy, NOTRUMP_GAME_UNPROVEN_MESSY)],
    &[(Stage::Continuation, CRAPPY_MAJOR_GAME), (Stage::Messy, CRAPPY_MAJOR_GAME_MESSY)],
    &[(Stage::Continuation, MINOR_ESCAPE), (Stage::Messy, MINOR_ESCAPE_MESSY)],
    &[(Stage::Continuation, NOTRUMP_GAME_LAST_RESORT), (Stage::Messy, NOTRUMP_GAME_LAST_RESORT_MESSY)],
];
/// The node 'major game: shapely' when messy
pub const SHAPELY_MAJOR_GAME_MESSY: &str = "major game: shapely (messy)";
/// The node 'notrump game: stoppers unproven' when messy
pub const NOTRUMP_GAME_UNPROVEN_MESSY: &str = "notrump game: stoppers unproven (messy)";
/// The node 'major game: 5-2' when messy
pub const CRAPPY_MAJOR_GAME_MESSY: &str = "major game: 5-2 (messy)";
/// The node 'minor escape: 4m' when messy
pub const MINOR_ESCAPE_MESSY: &str = "minor escape: 4m (messy)";
/// The node 'notrump game: last resort' when messy
pub const NOTRUMP_GAME_LAST_RESORT_MESSY: &str = "notrump game: last resort (messy)";

// The generic games in each stage beyond continuation: copies of the same
// menu, each available only in its stage (see `Stage`).
/// The node 'major game' when competitive support
pub const MAJOR_GAME_COMPETITIVE: &str = "major game (competitive support)";
/// The node 'major game' when messy
pub const MAJOR_GAME_MESSY: &str = "major game (messy)";
/// The node 'minor game' when competitive support
pub const MINOR_GAME_COMPETITIVE: &str = "minor game (competitive support)";
/// The node 'minor game' when messy
pub const MINOR_GAME_MESSY: &str = "minor game (messy)";
/// The node 'notrump game' when responding
pub const NOTRUMP_GAME_RESPONDING: &str = "notrump game (responding)";
/// The node 'notrump game' when competitive support
pub const NOTRUMP_GAME_COMPETITIVE: &str = "notrump game (competitive support)";
/// The node 'notrump game' when competitive support, after interference:
/// their suits stopped
pub const NOTRUMP_GAME_COMPETITIVE_STOPPED: &str = "notrump game (competitive support, their suits stopped)";
/// The node 'notrump game' when messy
pub const NOTRUMP_GAME_MESSY: &str = "notrump game (messy)";
/// The node 'notrump small slam' when responding
pub const NOTRUMP_SMALL_SLAM_RESPONDING: &str = "notrump small slam (responding)";
/// The node 'notrump small slam' when competitive support
pub const NOTRUMP_SMALL_SLAM_COMPETITIVE: &str = "notrump small slam (competitive support)";
/// The node 'notrump small slam' when messy
pub const NOTRUMP_SMALL_SLAM_MESSY: &str = "notrump small slam (messy)";
/// The node 'notrump grand slam' when responding
pub const NOTRUMP_GRAND_SLAM_RESPONDING: &str = "notrump grand slam (responding)";
/// The node 'notrump grand slam' when competitive support
pub const NOTRUMP_GRAND_SLAM_COMPETITIVE: &str = "notrump grand slam (competitive support)";
/// The node 'notrump grand slam' when messy
pub const NOTRUMP_GRAND_SLAM_MESSY: &str = "notrump grand slam (messy)";
/// The node 'quantitative 4NT' when responding
pub const QUANTITATIVE_FOUR_NT_RESPONDING: &str = "quantitative 4NT (responding)";
/// The node 'quantitative 4NT' when competitive support
pub const QUANTITATIVE_FOUR_NT_COMPETITIVE: &str = "quantitative 4NT (competitive support)";
/// The node 'quantitative 4NT' when messy
pub const QUANTITATIVE_FOUR_NT_MESSY: &str = "quantitative 4NT (messy)";
/// The node 'quantitative 5NT' when responding
pub const QUANTITATIVE_FIVE_NT_RESPONDING: &str = "quantitative 5NT (responding)";
/// The node 'quantitative 5NT' when competitive support
pub const QUANTITATIVE_FIVE_NT_COMPETITIVE: &str = "quantitative 5NT (competitive support)";
/// The node 'quantitative 5NT' when messy
pub const QUANTITATIVE_FIVE_NT_MESSY: &str = "quantitative 5NT (messy)";


/// The generic games, ending every line below every other bid of a system's
/// nodes: in competition a proven major game or notrump slam comes before
/// the contested ones, so this package takes the rest of the system
#[must_use]
pub fn package(system: &crate::system::author::Authored) -> crate::system::author::Authored {
    let contested: Vec<&str> =
        system.nodes.iter().filter(|node| node.is_contested()).map(|node| node.name.as_str()).collect();
    crate::system::author::Authored::new(nodes(), discriminators(&contested))
}

/// Every other node outranks the generic games, except that in competition
/// a proven major game comes before every competitive bid: the opponents
/// take room, so get there (`contested` names the competitive nodes)
#[must_use]
pub fn discriminators(contested: &[&str]) -> Vec<Discriminator> {
    let contested: Vec<&str> = contested.iter().copied().filter(|node| !GAMES.contains(node)).collect();
    vec![
        Discriminator::prefer("in competition, a proven notrump slam first (5NT proves 6NT)", &[NOTRUMP_GRAND_SLAM, NOTRUMP_SMALL_SLAM, QUANTITATIVE_FIVE_NT],&contested),
        Discriminator::prefer("in competition, a proven major game first", &[MAJOR_GAME], &contested),
        Discriminator::prefer(
            "game values: 3NT (or a quantitative invitation) before the strong double's rebid",
            &[NOTRUMP_GAME, QUANTITATIVE_FOUR_NT, QUANTITATIVE_FIVE_NT],
            &[STRONG_DOUBLE_MAJOR, STRONG_DOUBLE_MINOR, STRONG_DOUBLE_NOTRUMP],
        ),
        Discriminator::last("any other bid before a generic game", &GAMES),
        // The game states, best first (agreed 2026-12-29, `notes/3nt.md`).
        Discriminator::in_order(&[
            MAJOR_GAME,
            SHAPELY_MAJOR_GAME,
            NOTRUMP_GAME,
            MINOR_GAME,
            NOTRUMP_GAME_UNPROVEN,
            CRAPPY_MAJOR_GAME,
            MINOR_ESCAPE,
            NOTRUMP_GAME_LAST_RESORT,
        ])
        .named("game states: major, shapely major, stopped 3NT, minor, unproven 3NT, 5-2 major, 4m, 3NT anyway"),
        Discriminator::in_order(&[NOTRUMP_GRAND_SLAM, NOTRUMP_SMALL_SLAM]).named("7NT before 6NT"),
        Discriminator::prefer(
            "a notrump slam (or 5NT, which proves one) before game",
            &[NOTRUMP_GRAND_SLAM, NOTRUMP_SMALL_SLAM, QUANTITATIVE_FIVE_NT],
            &[MAJOR_GAME, NOTRUMP_GAME, MINOR_GAME, SHAPELY_MAJOR_GAME, NOTRUMP_GAME_UNPROVEN, CRAPPY_MAJOR_GAME, MINOR_ESCAPE, NOTRUMP_GAME_LAST_RESORT],
        ),
        Discriminator::prefer(
            "5NT, inviting 7NT, before settling for 6NT",
            &[QUANTITATIVE_FIVE_NT],
            &[NOTRUMP_SMALL_SLAM],
        ),
        Discriminator::prefer("a major game before 4NT, quantitative", &[MAJOR_GAME, SHAPELY_MAJOR_GAME], &[QUANTITATIVE_FOUR_NT]),
        Discriminator::prefer(
            "4NT, quantitative, before 3NT or a minor game",
            &[QUANTITATIVE_FOUR_NT],
            &[NOTRUMP_GAME, MINOR_GAME, NOTRUMP_GAME_UNPROVEN, CRAPPY_MAJOR_GAME, MINOR_ESCAPE, NOTRUMP_GAME_LAST_RESORT],
        ),
    ]
}

/// Opener's 15-17 invitations
const OPENER_INVITES: [&str; 8] =
    [TWO_SUITED_OPENER_INVITES, INVITE_IN_A_FIT, DRURY_TWO_DIAMONDS_INVITE, FORCING_NOTRUMP_INVITE, MINOR_SECOND_SUIT_JUMP, MINOR_JUMP_REBID, REVERSE, MINOR_REVERSE];

/// Where game values need less than the usual bars, as combined total points proven
///
/// - Accepting opener's 15-17 invitation with 8: 23, which shape will make
///   good (agreed 2026-11-11).
/// - Accepting 1M-1NT-2m-3m (9-10) with 15: 24, by 3NT for now.
/// - After a splinter: 22, since the shortness is worth the rest.
/// - After a strong 2♣ opening, all the way: 22, so the 2♣ opener's game
///   force reaches game opposite anything (and 2♣-2♦-2NT, 24+, can't be
///   passed).  TODO: slam bidding after 2♣ (cue bids, responder's controls).
/// - After 1M-1NT-2m, no game on 24 proven with more possible: 12 invites.
/// - After a 2NT opening, and after the weak twos' 2NT asks are answered: 24,
///   since there's no room left to invite (Leo: 4+ opposite 2NT is game).
///
/// Keyed on the bids' nodes, since their facts (15-17 and a fit, say) don't
/// say "invited" or "short".
#[must_use]
pub fn margin(margin: Margin) -> Margin {
    let invited = last_bid_was_any(Who::Partner, &OPENER_INVITES);
    margin
        .wider_for_bidding(role(Role::Responder).and(invited), 23)
        .wider_for_bidding(last_bid_was(Who::Partner, SPLINTER), 22)
        .wider_for_bidding(last_bid_was(Who::Partner, OPENER_SPLINTER), 22)
        // After Drury 3M (10-11, 4+) there's no room to invite: game with 14.
        .wider_for_bidding(last_bid_was(Who::Partner, DRURY_THREE_M), 24)
        // 1M-1NT-2m-3m (9-10): opener bids 3NT with 15+ (agreed 2026-12-10).
        .wider_for_bidding(role(Role::Opener).and(last_bid_was(Who::Partner, MINOR_RAISE)), 24)
        .wider_for_bidding(opening_was(STRONG_TWO_CLUBS), 22)
        .wider_for_bidding(opening_was(TWO_NOTRUMP), 24)
        .wider_for_bidding(last_bid_was(Who::Partner, MULTI_STRONG_REBID), 24)
        .wider_for_bidding(last_bid_was_any(Who::Partner, &ASK_ANSWERS), 24)
        // 1m-1M-1NT-3m-3M: opener accepted without a stopper, so game with
        // the invitation's 11 (the generic game states place it, 2026-12-29).
        .wider_for_bidding(last_bid_was(Who::Partner, crate::blocks::constructive::notrump_games::THREE_M_INVITE_NO_STOPPER), 24)
        // 1M-1NT-2m (12-17, mostly 12-14): 12 with a fit invites with 3M
        // rather than bid game on 24 (agreed 2026-12-22).
        .without_room(role(Role::Responder).and(last_bid_was(Who::Partner, BETTER_MINOR)))
}

/// Answers to the weak twos' 2NT asks
const ASK_ANSWERS: [&str; 6] = [
    MULTI_ASK_MINIMUM_HEARTS,
    MULTI_ASK_MINIMUM_SPADES,
    MULTI_ASK_MAXIMUM_HEARTS,
    MULTI_ASK_MAXIMUM_SPADES,
    FIVE_FOUR_MINIMUM,
    FIVE_FOUR_MAXIMUM,
];
