//! Where a generic node is available: an inspectable test of public information.
//!
//! Availability is data rather than code, so it can be printed and explained
//! like a node's `when`.  It reads only what's public: the auction, and what
//! each seat's calls have proved.  The facts it asks about are the same
//! predicates `when` uses; here they're asked of what a seat has shown.

use super::line::Line;
use super::origin_includes;
use super::view::{AuctionView, Role, Stage, Who};
use crate::abstractions::knowledge::Status;
use crate::abstractions::vocabulary::at_least;
use crate::constraint::Pred;
use contract_bridge::Bid;
use contract_bridge::auction::Call;
use core::fmt;
use core::ops::Not;

/// A test of public information at a point in the auction
#[derive(Debug, Clone)]
pub enum Available {
    /// Nowhere
    Never,
    /// The caller has this role
    Role(Role),
    /// The auction is at this stage
    Stage(Stage),
    /// Exactly this many calls have been made
    CallCount(usize),
    /// The opening bid came from this generic node
    OpeningWas(String),
    /// The opening bid was this bid
    OpeningBid(Bid),
    /// A seat has made a bid
    HasBid(Who),
    /// A seat has called other than pass: bid, doubled or redoubled
    HasActed(Who),
    /// A seat passed before the opening bid: a passed hand
    PassedHand(Who),
    /// Exactly this many bids have been made, by anyone
    BidCount(usize),
    /// Our side has bid at least this many different suits between us
    OurSuitsAtLeast(usize),
    /// A pass now would end the auction
    Balancing,
    /// Players from both sides have acted (bid or doubled)
    Competitive,
    /// Three or more players have acted
    Complex,
    /// The opening bid was at this level
    OpeningLevel(u8),
    /// The contract so far is at this level or lower
    ContractAtMost(u8),
    /// The contract so far ranks below this bid
    ContractBelow(Bid),
    /// The opening bid was in a suit, and the opener showed at least this many cards in it
    NaturalOpening(u8),
    /// A seat's latest bid came from this generic node
    LastBidWas(Who, String),
    /// A seat's latest call other than pass came from this generic node
    LastCallWas(Who, String),
    /// Partner has just doubled, and the opponent after passed
    PartnerJustDoubled,
    /// The calls from the opening bid on follow this line
    Line(Line),
    /// The latest bid was the opponents': the contract is theirs
    TheirContract,
    /// An opponent has called other than pass since our side first did
    Interfered,
    /// The contract is our 3NT, bid as a game: natural, not artificial
    /// (a gambling 3NT, say, is artificial and doesn't count)
    OurNotrumpGame,
    /// Our side has made a game-forcing bid, and nobody has bid game since
    GameForced,
    /// My most total points and partner's fewest, as shown, reach this between us
    SlamPossible(u8),
    /// Partner's shown total points span at most this many above the fewest
    PartnerLimited(u8),
    /// The contract is partner's natural notrump bid
    PartnerNaturalNotrump,
    /// Both of us have shown 8+ cards in a major between us
    AgreedMajor,
    /// The contract is ours, at game or higher
    OurGame,
    /// The latest bid was declared artificial: not a contract to play
    LastBidArtificial,
    /// The latest bid forces partner to bid on, for a round or to game
    LastBidForcing,
    /// The latest call other than pass was partner's bid
    PartnerBidLast,
    /// Partner's latest bid invites
    PartnerInvited,
    /// The latest call other than pass was the opponents'
    TheyCalledLast,
    /// The bids so far, by anyone (passes and doubles left out), are one of
    /// these sequences
    BidsWere(Vec<Vec<Bid>>),
    /// The latest call was RHO's double of partner's bid: (1♣) 1♦ (X) ?
    RhoDoubledPartner,
    /// The opening is the multi's weak two, read by the defenders
    WeakTwoByAgreement,
    /// A seat has doubled, even a double since interrupted (read as a pass
    /// for the stage: see [`read_interrupted`](super::view::read_interrupted))
    HasDoubled(Who),
    /// A seat's calls give this status to a fact about its hand
    Shows {
        /// The seat
        who: Who,
        /// The fact
        fact: Pred,
        /// The status
        status: Status,
    },
    /// Every part holds
    All(Vec<Self>),
    /// Some part holds
    Any(Vec<Self>),
    /// The part doesn't hold
    Not(Box<Self>),
}

impl Available {
    /// Every node name this test reads
    #[must_use]
    pub fn node_names(&self) -> Vec<&str> {
        match self {
            Self::OpeningWas(node) | Self::LastBidWas(_, node) | Self::LastCallWas(_, node) => vec![node.as_str()],
            Self::All(parts) | Self::Any(parts) => parts.iter().flat_map(Self::node_names).collect(),
            Self::Not(part) => part.node_names(),
            _ => Vec::new(),
        }
    }
}

/// The caller has this role
#[must_use]
pub const fn role(role: Role) -> Available {
    Available::Role(role)
}

/// The auction is at this stage (see [`Stage`])
#[must_use]
pub const fn stage(stage: Stage) -> Available {
    Available::Stage(stage)
}

/// Exactly this many calls have been made
#[must_use]
pub const fn call_count(calls: usize) -> Available {
    Available::CallCount(calls)
}

/// The opening bid came from this generic node: its proof held, and it was the bid made
#[must_use]
pub fn opening_was(node: &str) -> Available {
    Available::OpeningWas(node.to_owned())
}

/// The opening bid was this bid, such as `opening_bid("1C")`
///
/// # Panics
///
/// When the bid is malformed, which is a bug in the system using it.
#[must_use]
pub fn opening_bid(bid: &str) -> Available {
    Available::OpeningBid(bid.parse().expect("opening bids are well formed"))
}

/// A seat has made a bid
#[must_use]
pub const fn has_bid(who: Who) -> Available {
    Available::HasBid(who)
}

/// A seat has called other than pass: bid, doubled or redoubled
#[must_use]
pub const fn has_acted(who: Who) -> Available {
    Available::HasActed(who)
}

/// A seat passed before the opening bid: a passed hand, such as responder
/// after P-1♥-P
#[must_use]
pub const fn passed_hand(who: Who) -> Available {
    Available::PassedHand(who)
}

/// Exactly this many bids have been made, by anyone: `bid_count(1)` is
/// only the opening
#[must_use]
pub const fn bid_count(bids: usize) -> Available {
    Available::BidCount(bids)
}

/// A pass now would end the auction: the balancing seat
#[must_use]
pub const fn balancing() -> Available {
    Available::Balancing
}

/// Our side has bid at least this many different suits between us: with
/// three, a new suit is the fourth
#[must_use]
pub const fn our_suits_at_least(count: usize) -> Available {
    Available::OurSuitsAtLeast(count)
}

/// Players from both sides have acted (bid or doubled)
#[must_use]
pub const fn competitive() -> Available {
    Available::Competitive
}

/// Three or more players have acted (bid or doubled): the soup
#[must_use]
pub const fn complex() -> Available {
    Available::Complex
}

/// The opening bid was at this level
#[must_use]
pub const fn opening_level(level: u8) -> Available {
    Available::OpeningLevel(level)
}

/// The contract so far is at this level or lower
#[must_use]
pub const fn contract_at_most(level: u8) -> Available {
    Available::ContractAtMost(level)
}

/// The opening bid was in a suit, and the opener showed at least this many
/// cards in it: `natural_opening(2)` leaves out the multi and a strong 2♣
#[must_use]
pub const fn natural_opening(length: u8) -> Available {
    Available::NaturalOpening(length)
}

/// A seat's latest bid came from this generic node, such as
/// `last_bid_was(Who::Partner, "multi 2♦")`
#[must_use]
pub fn last_bid_was(who: Who, node: &str) -> Available {
    Available::LastBidWas(who, node.to_owned())
}

/// A seat's latest bid came from any of these generic nodes
///
/// # Panics
///
/// When `nodes` is empty.
#[must_use]
pub fn last_bid_was_any(who: Who, nodes: &[&str]) -> Available {
    nodes.iter().map(|node| last_bid_was(who, node)).reduce(Available::or).expect("at least one node")
}

/// A seat's latest call other than pass (a double, say) came from this
/// generic node, such as `last_call_was(Who::Partner, "negative double")`
#[must_use]
pub fn last_call_was(who: Who, node: &str) -> Available {
    Available::LastCallWas(who, node.to_owned())
}

/// Partner has just doubled, and the opponent after passed: I'm answering
/// the double
#[must_use]
pub const fn partner_just_doubled() -> Available {
    Available::PartnerJustDoubled
}

/// A seat's calls have proved this fact about its hand
#[must_use]
pub const fn shows(who: Who, fact: Pred) -> Available {
    Available::Shows {
        who,
        fact,
        status: Status::Proven,
    }
}

/// This player has this role, and partner's latest bid came from one of these nodes
///
/// # Panics
///
/// With no nodes.
#[must_use]
pub fn after(me: Role, nodes: &[&str]) -> Available {
    let last = nodes
        .iter()
        .map(|node| last_bid_was(Who::Partner, node))
        .reduce(Available::or)
        .expect("at least one node");
    role(me).and(last)
}

/// The calls from the opening bid on follow this line, such as `1M P 2M`
/// (see [`Line`])
#[must_use]
pub fn line(line: &str) -> Available {
    Available::Line(Line::new(line))
}

/// The contract so far ranks below this bid, such as `3NT`
#[must_use]
pub fn contract_below(bid: &str) -> Available {
    Available::ContractBelow(bid.parse().expect("bids are well formed"))
}

/// The contract is our 3NT, bid as a game: the latest bid was ours, 3NT,
/// and not artificial
#[must_use]
pub const fn our_notrump_game() -> Available {
    Available::OurNotrumpGame
}

/// The latest bid was the opponents'
#[must_use]
pub const fn their_contract() -> Available {
    Available::TheirContract
}

/// An opponent has called other than pass since our side first did (see
/// [`AuctionView::interfered`](super::view::AuctionView::interfered))
#[must_use]
pub const fn interfered() -> Available {
    Available::Interfered
}

/// The contract is ours, at game or higher
#[must_use]
pub const fn our_game() -> Available {
    Available::OurGame
}

/// Both of us have shown 8+ cards in a major between us
#[must_use]
pub const fn agreed_major() -> Available {
    Available::AgreedMajor
}

/// My most total points and partner's fewest, as shown, reach this between us
#[must_use]
pub const fn slam_possible(hcp: u8) -> Available {
    Available::SlamPossible(hcp)
}

/// Partner's shown total points span at most this many above the fewest
#[must_use]
pub const fn partner_limited(width: u8) -> Available {
    Available::PartnerLimited(width)
}

/// The contract is partner's natural notrump bid: the latest bid, not artificial
#[must_use]
pub const fn partner_natural_notrump() -> Available {
    Available::PartnerNaturalNotrump
}

/// Our side has made a game-forcing bid, and nobody has bid game since
#[must_use]
pub const fn game_forced() -> Available {
    Available::GameForced
}

/// The bids so far, by anyone (passes and doubles left out), are one of
/// these, each written as bids separated by spaces (`2C 2D 2NT`)
///
/// # Panics
///
/// If a bid is malformed: these are written in the system.
#[must_use]
pub fn bids_were(sequences: &[&str]) -> Available {
    let parse = |sequence: &str| -> Vec<Bid> {
        sequence.split_whitespace().map(|bid| bid.parse().expect("bids are well formed")).collect()
    };
    Available::BidsWere(sequences.iter().map(|sequence| parse(sequence)).collect())
}

/// The latest call was RHO's double of partner's bid: (1♣) 1♦ (X) ?
#[must_use]
pub const fn rho_doubled_partner() -> Available {
    Available::RhoDoubledPartner
}

/// A seat has doubled, even a double the opponents have since bid over
#[must_use]
pub const fn has_doubled(who: Who) -> Available {
    Available::HasDoubled(who)
}

/// The opening is the multi's weak two, read by the defenders (2♦-P-2♥-?)
#[must_use]
pub const fn weak_two_by_agreement() -> Available {
    Available::WeakTwoByAgreement
}

/// The latest bid was declared artificial: not a contract to play
#[must_use]
pub const fn last_bid_artificial() -> Available {
    Available::LastBidArtificial
}

/// The latest bid forces partner to bid on, for a round or to game
#[must_use]
pub const fn last_bid_forcing() -> Available {
    Available::LastBidForcing
}

/// Partner's latest bid invites
#[must_use]
pub const fn partner_invited() -> Available {
    Available::PartnerInvited
}

/// The latest call other than pass was partner's bid
#[must_use]
pub const fn partner_bid_last() -> Available {
    Available::PartnerBidLast
}

/// The latest call other than pass was the opponents' (a bid, double or redouble)
#[must_use]
pub const fn they_called_last() -> Available {
    Available::TheyCalledLast
}

/// A seat's calls give this status to a fact about its hand
#[must_use]
pub const fn shows_status(who: Who, fact: Pred, status: Status) -> Available {
    Available::Shows { who, fact, status }
}

impl Available {
    /// Whether this holds at this point in the auction
    #[must_use]
    pub fn holds(&self, view: &AuctionView<'_>) -> bool {
        match self {
            Self::Never => false,
            Self::Role(role) => view.role == *role,
            Self::Stage(stage) => view.stage() == *stage,
            Self::CallCount(calls) => view.calls == *calls,
            Self::OpeningWas(node) => view.opening_node().is_some_and(|origin| origin_includes(origin, node)),
            Self::OpeningBid(bid) => view.opening == Some(*bid),
            Self::HasBid(who) => view.bids_by(*who) > 0,
            Self::HasActed(who) => view.acted_by(*who) > 0,
            Self::PassedHand(who) => view.passed_before_opening(*who),
            Self::BidCount(bids) => view.bid_count() == *bids,
            Self::OurSuitsAtLeast(count) => {
                let mut suits: Vec<_> = view.own_suits.iter().chain(&view.partner_suits).collect();
                suits.sort_unstable();
                suits.dedup();
                suits.len() >= *count
            }
            Self::Balancing => view.pass_ends_auction(),
            Self::Competitive => view.competitive(),
            Self::Complex => view.complex(),
            Self::OpeningLevel(level) => view.opening.is_some_and(|bid| bid.level.get() == *level),
            Self::ContractAtMost(level) => view.contract.is_some_and(|bid| bid.level.get() <= *level),
            Self::ContractBelow(below) => view.contract.is_some_and(|bid| bid < *below),
            Self::NaturalOpening(length) if view.weak_two_by_agreement() => *length <= 6,
            Self::NaturalOpening(length) => {
                let suit = view.opening.and_then(|bid| bid.strain.suit());
                match (suit, view.opener()) {
                    (Some(suit), Some(opener)) => view.proves(opener, &at_least(suit, *length)),
                    _ => false,
                }
            }
            Self::LastBidWas(who, node) => {
                view.last_bid_node(*who).is_some_and(|origin| origin_includes(origin, node))
            }
            Self::LastCallWas(who, node) => {
                view.last_call_node(*who).is_some_and(|origin| origin_includes(origin, node))
            }
            Self::PartnerJustDoubled => view.partner_just_doubled(),
            Self::Line(line) => line.matches(view.from_opening()),
            Self::TheirContract => view.their_contract(),
            Self::Interfered => view.interfered(),
            Self::OurNotrumpGame => view.our_notrump_game(),
            Self::GameForced => view.game_forced(),
            Self::AgreedMajor => view.agreed_major().is_some(),
            Self::OurGame => view.our_game(),
            Self::SlamPossible(hcp) => {
                let (Some((mine, _)), Some((partners, _))) = (view.ranges(Who::Me), view.ranges(Who::Partner)) else { return false };
                mine.1 + partners.0 >= *hcp
            }
            Self::PartnerLimited(width) => {
                view.ranges(Who::Partner).is_some_and(|((fewest, most), _)| most - fewest <= *width)
            }
            Self::PartnerNaturalNotrump => view.partner_natural_notrump(),
            Self::LastBidArtificial => view.last_bid_artificial(),
            Self::LastBidForcing => view.last_bid_forcing(),
            Self::PartnerBidLast => matches!(view.last_call(), Some((Who::Partner, Call::Bid(_)))),
            Self::PartnerInvited => view.partner_invited(),
            Self::TheyCalledLast => matches!(view.last_call(), Some((Who::Lho | Who::Rho, _))),
            Self::BidsWere(sequences) => {
                let bids: Vec<Bid> =
                    view.auction().iter().filter_map(|call| if let Call::Bid(bid) = call { Some(*bid) } else { None }).collect();
                sequences.contains(&bids)
            }
            Self::WeakTwoByAgreement => view.weak_two_by_agreement(),
            Self::HasDoubled(who) => view.doubled(*who),
            Self::RhoDoubledPartner => {
                let auction = view.auction();
                auction.len() >= 2
                    && auction[auction.len() - 1] == Call::Double
                    && matches!(auction[auction.len() - 2], Call::Bid(_))
            }
            Self::Shows { who, fact, status } => view.status(*who, fact) == *status,
            Self::All(parts) => parts.iter().all(|part| part.holds(view)),
            Self::Any(parts) => parts.iter().any(|part| part.holds(view)),
            Self::Not(part) => !part.holds(view),
        }
    }

    /// Both this and the other hold
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        match self {
            Self::All(mut parts) => {
                parts.push(other);
                Self::All(parts)
            }
            first => Self::All(vec![first, other]),
        }
    }

    /// This or the other holds
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        match self {
            Self::Any(mut parts) => {
                parts.push(other);
                Self::Any(parts)
            }
            first => Self::Any(vec![first, other]),
        }
    }
}

impl Not for Available {
    type Output = Self;

    fn not(self) -> Self {
        Self::Not(Box::new(self))
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unopened => "nobody has bid",
            Self::Opener => "opener",
            Self::Responder => "responder",
            Self::Overcaller => "overcaller",
            Self::Advancer => "advancer",
        })
    }
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Opening => "opening",
            Self::Responding => "responding",
            Self::Overcalling => "overcalling",
            Self::Reopening => "reopening",
            Self::CompetitiveSupport => "competitive support",
            Self::Continuation => "continuation",
            Self::Messy => "messy",
        })
    }
}

impl fmt::Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Me => "I",
            Self::Lho => "LHO",
            Self::Partner => "partner",
            Self::Rho => "RHO",
        })
    }
}

fn join(f: &mut fmt::Formatter<'_>, parts: &[Available], separator: &str) -> fmt::Result {
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            f.write_str(separator)?;
        }
        match part {
            Available::All(_) | Available::Any(_) => write!(f, "({part})")?,
            _ => write!(f, "{part}")?,
        }
    }
    Ok(())
}

impl fmt::Display for Available {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Never => f.write_str("nowhere"),
            Self::Role(role) => write!(f, "{role}"),
            Self::Stage(stage) => write!(f, "{stage}"),
            Self::CallCount(calls) => write!(f, "after {calls} calls"),
            Self::OpeningWas(node) => write!(f, "the opening was a {node}"),
            Self::OpeningBid(bid) => write!(f, "the opening was {bid}"),
            Self::HasBid(Who::Me) => f.write_str("I have bid"),
            Self::HasBid(who) => write!(f, "{who} has bid"),
            Self::HasActed(Who::Me) => f.write_str("I have acted"),
            Self::HasActed(who) => write!(f, "{who} has acted"),
            Self::PassedHand(Who::Me) => f.write_str("I'm a passed hand"),
            Self::PassedHand(who) => write!(f, "{who} is a passed hand"),
            Self::BidCount(1) => f.write_str("only the opening has been bid"),
            Self::BidCount(bids) => write!(f, "after {bids} bids"),
            Self::OurSuitsAtLeast(count) => write!(f, "our side has bid {count}+ suits"),
            Self::Balancing => f.write_str("in the balancing seat"),
            Self::Competitive => f.write_str("both sides have acted"),
            Self::Complex => f.write_str("three players have acted"),
            Self::OpeningLevel(level) => write!(f, "the opening was at the {level} level"),
            Self::ContractAtMost(level) => write!(f, "the contract is at the {level} level or lower"),
            Self::ContractBelow(bid) => write!(f, "the contract is below {bid}"),
            Self::NaturalOpening(length) => write!(f, "the opening showed {length}+ in its suit"),
            Self::LastBidWas(Who::Me, node) => write!(f, "my last bid was a {node}"),
            Self::LastBidWas(who, node) => write!(f, "{who}'s last bid was a {node}"),
            Self::LastCallWas(Who::Me, node) => write!(f, "my last call was a {node}"),
            Self::LastCallWas(who, node) => write!(f, "{who}'s last call was a {node}"),
            Self::PartnerJustDoubled => f.write_str("partner just doubled"),
            Self::Line(line) => write!(f, "the auction is {line}"),
            Self::TheirContract => f.write_str("the contract is theirs"),
            Self::Interfered => f.write_str("interfered"),
            Self::OurNotrumpGame => f.write_str("the contract is our 3NT game"),
            Self::GameForced => f.write_str("we're forced to game"),
            Self::SlamPossible(hcp) => write!(f, "{hcp} TP between us is possible"),
            Self::PartnerLimited(width) => write!(f, "partner's points shown within {width}"),
            Self::PartnerNaturalNotrump => f.write_str("the contract is partner's natural notrump"),
            Self::AgreedMajor => f.write_str("we've agreed a major"),
            Self::OurGame => f.write_str("we've bid game"),
            Self::LastBidArtificial => f.write_str("the latest bid was artificial"),
            Self::LastBidForcing => f.write_str("the latest bid forces"),
            Self::PartnerBidLast => f.write_str("partner bid last"),
            Self::PartnerInvited => f.write_str("partner invited"),
            Self::TheyCalledLast => f.write_str("the opponents called last"),
            Self::BidsWere(sequences) => {
                let text: Vec<String> = sequences
                    .iter()
                    .map(|bids| bids.iter().map(ToString::to_string).collect::<Vec<_>>().join("-"))
                    .collect();
                write!(f, "the bids were {}", text.join(" or "))
            }
            Self::RhoDoubledPartner => f.write_str("RHO doubled partner's bid"),
            Self::WeakTwoByAgreement => f.write_str("the multi's weak two, read as an opening"),
            Self::HasDoubled(who) => write!(f, "{who} has doubled"),
            Self::Shows { who, fact, status: Status::Proven } => write!(f, "{who} showed {fact}"),
            Self::Shows { who, fact, status } => write!(f, "{who}'s {fact} is {status}"),
            Self::All(parts) => join(f, parts, " and "),
            Self::Any(parts) => join(f, parts, " or "),
            Self::Not(part) => write!(f, "not ({part})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstractions::state::{StateSet, Universe};
    use crate::abstractions::vocabulary::at_least;
    use crate::system::calls;
    use contract_bridge::Suit;

    #[test]
    fn reads_role_calls_and_proofs() {
        let universe = Universe::new();
        let diamonds = universe.set_where(|state| state.len(Suit::Diamonds) >= 4);
        let shown: [StateSet; 4] = [diamonds, universe.all(), universe.all(), universe.all()];
        let view = AuctionView::new(&calls("1D P"), &universe, &shown);

        let raise = role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 4)));
        assert!(raise.holds(&view));
        assert!(!(!raise.clone()).holds(&view));
        assert!(!role(Role::Opener).or(call_count(0)).holds(&view));
        assert!(call_count(2).holds(&view));
        assert!(!Available::Never.holds(&view));
        assert!(shows_status(Who::Partner, at_least(Suit::Diamonds, 5), Status::Open).holds(&view));
    }

    #[test]
    fn prints_what_it_tests() {
        let raise = role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 4)));
        assert_eq!(raise.to_string(), "responder and partner showed ♦ 4+");
        assert_eq!((!call_count(0)).to_string(), "not (after 0 calls)");
    }
}
