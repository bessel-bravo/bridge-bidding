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
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher};
use crate::system::available::{Available, competitive, agreed_major, our_game, game_forced, interfered, their_contract, contract_below, has_acted, our_notrump_game, last_bid_artificial, partner_limited, partner_natural_notrump, has_bid, last_bid_was, last_bid_was_any, opening_was, role};
use crate::system::goal::{Goal, Margin};
use crate::system::view::{Role, Who};
use contract_bridge::Strain;
use crate::blocks::constructive::openings::{STRONG_TWO_CLUBS, TWO_NOTRUMP};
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

/// Combined total points proven for a minor game (agreed 2026-12-11)
pub const MINOR_GAME_POINTS: u8 = 28;

/// The node 'notrump game: show a stopper'
pub const NOTRUMP_SHOW_STOPPER: &str = "notrump game: show a stopper";
/// The node 'notrump game: no stopper, 4m'
pub const NOTRUMP_NO_STOPPER: &str = "notrump game: no stopper, 4m";

/// The generic game, notrump slam and quantitative nodes' names, and the
/// stopper bids on the way to 3NT: every other node comes first
pub const GAMES: [&str; 9] = [
    MAJOR_GAME,
    NOTRUMP_GAME,
    MINOR_GAME,
    NOTRUMP_SMALL_SLAM,
    NOTRUMP_GRAND_SLAM,
    QUANTITATIVE_FOUR_NT,
    QUANTITATIVE_FIVE_NT,
    NOTRUMP_SHOW_STOPPER,
    NOTRUMP_NO_STOPPER,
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
        .when(|suit| all(vec![fit(suit), game_values()]))
        .discriminate_suits(longest_then_higher())
        .to_play(Goal::MajorGame)
        .contested()
}

/// 3NT: game values, once nothing else explores and no major game applies
#[must_use]
pub fn notrump_game() -> FixedNode {
    GenericNode::new(NOTRUMP_GAME)
        .notes("Game values, once nothing else explores and there's no major game to bid: 3NT.")
        // Partner's double counts: 3NT answers a takeout or negative double
        // (their suits stopped), as the competitive 3NT did.
        .available(has_acted(Who::Partner))
        .bid(3, Strain::Notrump)
        .when_seen(|view, _| all(vec![game_values_or_stopper_shown(view), notrump_safe(view)]))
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

/// Game values, 3NT not safe yet, and a suspect major I stop that partner
/// hasn't: bid it, cheapest, below 3NT (agreed 2026-12-14)
///
/// Partner bids 3NT with the other suspect major covered (the generic
/// notrump game, which now reads my shown stopper), else 4m.
#[must_use]
pub fn show_stopper() -> SuitedNode {
    GenericNode::new(NOTRUMP_SHOW_STOPPER)
        .stage(Stage::Continuation)
        .notes("Game values, but 3NT not yet safe: a stopper in this major, which partner hasn't shown, and another major nobody covers. Partner bids 3NT with that one, else 4 of a minor.")
        // After my first bid, at the 2 level or higher, in a game-forcing
        // auction, so partner knows game is on (2026-12-14).
        .available(game_forced().and(our_auction()).and(has_bid(Who::Me)).and(!interfered()).and(!competitive()).and(after_natural()).and(!contract_below("2C")).and(contract_below("3NT")).and(!agreed_major()))
        .for_each_suit(SuitRole::Major)
        // Below 3NT: a 4-level major passes it.
        .within(SuitRole::CheapestAtMost(3))
        .bid_cheapest(SUIT)
        .when_seen(|view, suit, _| {
            // Not a suit partner stops, nor one I've bid (4+: covered).
            if view.proves(Who::Partner, &stopper(suit)) || view.own_suits.contains(&suit) {
                return crate::constraint::never();
            }
            all(vec![game_values(), stopper(suit), not(notrump_safe(view))])
        })
        // One at most: stopping both suspect majors makes 3NT safe.
        .forcing(crate::system::author::Forcing::OneRound)
        .artificial()
}

/// Game values, 3NT not safe and no stopper to show: 4 of a minor, the
/// longest (agreed 2026-12-14: ending in 4m at 25-26 is acceptable; partner
/// bids 5m with a fit and 28)
#[must_use]
pub fn no_stopper() -> SuitedNode {
    GenericNode::new(NOTRUMP_NO_STOPPER)
        .stage(Stage::Continuation)
        .notes("Game values, but 3NT not safe and no stopper to show: 4 of my longer minor. Partner bids 5 with a fit and 28.")
        // Not with a major agreed: the stopper hunt is for no fit (2026-12-18).
        .available(our_auction().and(has_bid(Who::Me)).and(!interfered()).and(!competitive()).and(contract_below("4D")).and(!agreed_major()))
        .for_each_suit(SuitRole::Minor)
        .bid(4, SUIT)
        .when_seen(|view, _, _| all(vec![game_values_or_stopper_shown(view), not(notrump_safe(view))]))
        .discriminate_suits(longest_then_higher())
}

/// Whether partner's last bid showed a stopper on the way to 3NT
fn partner_showed_stopper(view: &crate::system::view::AuctionView<'_>) -> bool {
    view.last_bid_node(Who::Partner).is_some_and(|origin| crate::system::origin_includes(origin, NOTRUMP_SHOW_STOPPER))
}

/// Game values, or (over partner's stopper, which forces to game) nothing
fn game_values_or_stopper_shown(view: &crate::system::view::AuctionView<'_>) -> Pred {
    if partner_showed_stopper(view) { always() } else { game_values() }
}

/// Partner's last bid was natural, or we're forced to game: not inside a
/// convention short of game (answering Stayman, say), where the
/// convention's own answers come first
fn after_natural() -> Available {
    (!last_bid_artificial()).or(game_forced())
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
        .notes(format!("A proven minor fit and {MINOR_GAME_POINTS}+ TP between us proven: game in it. With fits in both, the longer, then diamonds."))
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
        .when(|suit| all(vec![fit(suit), combined(MINOR_GAME_POINTS)]))
        .discriminate_suits(longest_then_higher())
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
    nodes
        .into_iter()
        .zip(STAGES)
        .flat_map(|(node, stages)| node.per_stage(stages))
        .chain([GenericNode::from(show_stopper()), GenericNode::from(no_stopper())])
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
        Discriminator::prefer("a major game before 3NT", &[MAJOR_GAME], &[NOTRUMP_GAME]),
        Discriminator::prefer(
            "a game, slam or slam try before hunting stoppers",
            &[MAJOR_GAME, NOTRUMP_GAME, MINOR_GAME, NOTRUMP_SMALL_SLAM, NOTRUMP_GRAND_SLAM, QUANTITATIVE_FOUR_NT, QUANTITATIVE_FIVE_NT],
            &[NOTRUMP_SHOW_STOPPER, NOTRUMP_NO_STOPPER],
        ),
        Discriminator::prefer("show a stopper before 4m", &[NOTRUMP_SHOW_STOPPER], &[NOTRUMP_NO_STOPPER]),
        Discriminator::prefer("a major game or 3NT before a minor game", &[MAJOR_GAME, NOTRUMP_GAME], &[MINOR_GAME]),
        Discriminator::in_order(&[NOTRUMP_GRAND_SLAM, NOTRUMP_SMALL_SLAM]).named("7NT before 6NT"),
        Discriminator::prefer(
            "a notrump slam (or 5NT, which proves one) before game",
            &[NOTRUMP_GRAND_SLAM, NOTRUMP_SMALL_SLAM, QUANTITATIVE_FIVE_NT],
            &[MAJOR_GAME, NOTRUMP_GAME, MINOR_GAME],
        ),
        Discriminator::prefer(
            "5NT, inviting 7NT, before settling for 6NT",
            &[QUANTITATIVE_FIVE_NT],
            &[NOTRUMP_SMALL_SLAM],
        ),
        Discriminator::prefer("a major game before 4NT, quantitative", &[MAJOR_GAME], &[QUANTITATIVE_FOUR_NT]),
        Discriminator::prefer(
            "4NT, quantitative, before 3NT or a minor game",
            &[QUANTITATIVE_FOUR_NT],
            &[NOTRUMP_GAME, MINOR_GAME],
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
