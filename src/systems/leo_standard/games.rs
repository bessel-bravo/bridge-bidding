//! The generic game nodes: where every line toward game ends.
//!
//! Each reads only shown facts, so one node serves every auction:
//!
//! - Major game: 4M with a proven fit and game values.
//! - Notrump game: 3NT with game values; a major game with a proven fit
//!   comes first.
//!
//! Game values come from combined HCP, read against what partner has shown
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

use crate::abstractions::knowledge::{PairFact, Status, fit, game_values};
use crate::constraint::{Pred, all, partnership};
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode, longest_then_higher};
use crate::system::available::{Available, competitive, has_acted, has_bid, last_bid_was, opening_was, role};
use crate::system::goal::{Goal, Margin};
use crate::system::view::{Role, Who};
use contract_bridge::Strain;

/// The generic game and notrump slam nodes' names
pub const GAMES: [&str; 4] = ["major game", "notrump game", "notrump small slam", "notrump grand slam"];

/// The notrump slams, by HCP alone: 6NT at 34 proven, 7NT at 37 (agreed
/// 2026-11-13).  TODO: quantitative invitations; suited slams (tricks, key
/// cards and controls) and grand slams.
const SLAMS: [(&str, u8, u8); 2] = [("notrump small slam", 6, 34), ("notrump grand slam", 7, 37)];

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
    GenericNode::new("major game")
        .notes("A proven major fit and game values: game in it. With fits in both, the longer, then spades.")
        .available(our_auction().and(has_acted(Who::Me).or(competitive())))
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
    GenericNode::new("notrump game")
        .notes("Game values, once nothing else explores and there's no major game to bid: 3NT.")
        .available(our_auction())
        .bid(3, Strain::Notrump)
        .when(game_values())
        .to_play(Goal::NotrumpGame)
}

/// 6NT or 7NT: the combined HCP proven
fn notrump_slam(name: &str, level: u8, hcp: u8) -> FixedNode {
    GenericNode::new(name)
        .notes(format!("{hcp}+ HCP between us proven: {level}NT, whatever the shape. TODO: suited slams."))
        .available(our_auction())
        .bid(level, Strain::Notrump)
        .when(combined(hcp))
}

fn combined(hcp: u8) -> Pred {
    partnership(PairFact::CombinedHcp(hcp), Status::Proven)
}

/// The generic game and notrump slam nodes
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = vec![major_game().into(), notrump_game().into()];
    nodes.extend(SLAMS.iter().map(|(name, level, hcp)| GenericNode::from(notrump_slam(name, *level, *hcp))));
    nodes
}

/// Every other node outranks the generic games, except that in competition
/// a proven major game comes before every competitive bid: the opponents
/// take room, so get there (`contested` names the competitive nodes)
#[must_use]
pub fn discriminators(contested: &[&str]) -> Vec<Discriminator> {
    let contested: Vec<&str> = contested.iter().copied().filter(|node| !GAMES.contains(node)).collect();
    vec![
        Discriminator::prefer("in competition, a proven notrump slam first", &["notrump grand slam", "notrump small slam"], &contested),
        Discriminator::prefer("in competition, a proven major game first", &["major game"], &contested),
        Discriminator::prefer(
            "game values: 3NT before the strong double's rebid",
            &["notrump game"],
            &["strong double: major", "strong double: minor", "strong double: notrump"],
        ),
        Discriminator::last("any other bid before a generic game", &GAMES),
        Discriminator::prefer("a major game before 3NT", &["major game"], &["notrump game"]),
        Discriminator::in_order(&["notrump grand slam", "notrump small slam"]).named("7NT before 6NT"),
        Discriminator::prefer(
            "a notrump slam before game",
            &["notrump grand slam", "notrump small slam"],
            &["major game", "notrump game"],
        ),
    ]
}

/// Opener's 15-17 invitations
const OPENER_INVITES: [&str; 5] =
    ["opener invites in a fit", "Drury 2♦: invite", "1M-1NT: invite", "1m-1y: second suit jump", "1m-1y: jump in the minor"];

/// Where game values need less than the usual bars, as combined HCP proven
///
/// - Accepting opener's 15-17 invitation with 8: 23, which shape will make
///   good (agreed 2026-11-11).
/// - After a splinter: 22, since the shortness is worth the rest.
/// - After Drury 3M (10-11 with 4+): 24, so opener bids game with 14; there's
///   no room to invite.
/// - After strong 2♣: 22, so responder with anything bids 3NT.  TODO: work
///   on this later; 2♣ is where slam lives.
/// - After a 2NT opening, and after the weak twos' 2NT asks are answered: 24,
///   since there's no room left to invite (Leo: 4+ opposite 2NT is game).
///
/// Keyed on the bids' nodes, since their facts (15-17 and a fit, say) don't
/// say "invited" or "short".
#[must_use]
pub fn margin(margin: Margin) -> Margin {
    let invited = OPENER_INVITES.iter().map(|node| last_bid_was(Who::Partner, node)).reduce(Available::or).expect("invitations");
    margin
        .wider_for_bidding(role(Role::Responder).and(invited), 23)
        .wider_for_bidding(last_bid_was(Who::Partner, "splinter"), 22)
        .wider_for_bidding(last_bid_was(Who::Partner, "Drury: 3M"), 24)
        .wider_for_bidding(last_bid_was(Who::Partner, "strong 2♣"), 22)
        .wider_for_bidding(opening_was("2NT opening"), 24)
        .wider_for_bidding(last_bid_was(Who::Partner, "multi strong rebid"), 24)
        .wider_for_bidding(ASK_ANSWERS.iter().map(|node| last_bid_was(Who::Partner, node)).reduce(Available::or).expect("answers"), 24)
}

/// Answers to the weak twos' 2NT asks
const ASK_ANSWERS: [&str; 6] = [
    "multi ask: minimum hearts",
    "multi ask: minimum spades",
    "multi ask: maximum hearts",
    "multi ask: maximum spades",
    "five-four ask: minimum",
    "five-four ask: maximum",
];
