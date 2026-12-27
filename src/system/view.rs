//! Everything public at a point in the auction, from the seat about to call.
//!
//! That's the calls themselves, and everything each seat's calls have proved
//! about its hand.  A generic node's availability reads this, which is how
//! `1♥ P` and `P 1♥ P` can share rules.  The caller's own hand isn't here: it's
//! private, and belongs in a node's `when`.

use crate::abstractions::knowledge::Status;
use crate::abstractions::state::{StateSet, Universe};
use crate::constraint::Pred;
use contract_bridge::auction::Call;
use contract_bridge::{Bid, Strain, Suit};

/// The multi's opening node: defenders read its pass or correct, and the
/// correction, as a natural weak two (see [`AuctionView::with_history`])
pub const MULTI: &str = "multi 2♦";

/// The caller's relationship to the auction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Nobody has bid
    Unopened,
    /// This player opened
    Opener,
    /// Partner opened
    Responder,
    /// An opponent opened, and this player acts first for our side: either
    /// they've already bid or doubled first, or neither of us has acted yet
    Overcaller,
    /// An opponent opened, and partner acted first for our side
    Advancer,
}

impl Role {
    /// Whether our side opened the bidding
    #[must_use]
    pub const fn opened(self) -> bool {
        matches!(self, Self::Opener | Self::Responder)
    }

    /// Whether the opponents opened the bidding
    #[must_use]
    pub const fn defending(self) -> bool {
        matches!(self, Self::Overcaller | Self::Advancer)
    }
}

/// Where the auction stands, from the seat about to call (agreed 2026-12-12)
///
/// Every position has exactly one stage, and every generic node declares
/// the one stage it's written for.  A double or redouble counts as having
/// bid, until the opponents bid over our double ([`read_interrupted`]);
/// passes don't.  The definitions are applied strictly; competitive
/// support is checked before the catch-all messy stage, so the advancer's
/// (1♥) 1♠ (2♥) ? is competitive support although three players have bid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stage {
    /// Nobody has bid
    Opening,
    /// Partner has bid, the opponents haven't, and this is my first bid
    Responding,
    /// An opponent has bid, our side hasn't
    Overcalling,
    /// I opened, partner hasn't bid, and the opponents have: 1♦ (1♠) P (P) ?
    Reopening,
    /// Both sides have bid, I haven't, and partner bid first for our side:
    /// the advancer (1♥) 1♠ (2♥) ? and the responder 1♥ (1♠) ? alike
    CompetitiveSupport,
    /// The opponents haven't bid, and both of us have: 1♥ P 1♠ P ?
    Continuation,
    /// Everything else: 1♥ P 1♠ (2♦) ?, or the overcaller's rebid
    Messy,
}

impl Stage {
    /// Every stage, in order
    pub const ALL: [Self; 7] = [
        Self::Opening,
        Self::Responding,
        Self::Overcalling,
        Self::Reopening,
        Self::CompetitiveSupport,
        Self::Continuation,
        Self::Messy,
    ];

    /// The stage of the seat about to call after these calls, read plainly
    /// (without the defenders' reading of the multi, which never moves a stage)
    ///
    /// Our side's interrupted doubles are read as passes
    /// ([`read_interrupted`]).
    #[must_use]
    pub fn after(auction: &[Call]) -> Self {
        let auction = &read_interrupted(auction);
        let actor = auction.len() % 4;
        let mut acted = [0; 4];
        let mut opener = None;
        for (index, call) in auction.iter().enumerate() {
            if *call == Call::Pass {
                continue;
            }
            let who = (index % 4 + 4 - actor) % 4;
            acted[who] += 1;
            if opener.is_none() && matches!(call, Call::Bid(_)) {
                opener = Some(who);
            }
        }
        Self::of(acted, opener == Some(0))
    }

    /// The stage from who has bid or doubled (by [`Who`] order: me, LHO,
    /// partner, RHO) and whether I made the opening bid
    #[must_use]
    pub const fn of(acted: [usize; 4], i_opened: bool) -> Self {
        let (me, partner) = (acted[0] > 0, acted[2] > 0);
        let theirs = acted[1] + acted[3] > 0;
        match (me, partner, theirs) {
            (false, false, false) => Self::Opening,
            (false, true, false) => Self::Responding,
            (false, false, true) => Self::Overcalling,
            (true, false, true) if i_opened => Self::Reopening,
            (false, true, true) => Self::CompetitiveSupport,
            (true, true, false) => Self::Continuation,
            _ => Self::Messy,
        }
    }
}

/// The calls as the seat about to call reads them: each of our side's
/// doubles an opponent has since bid over, before our side bid again, as a
/// pass (agreed 2026-12-26)
///
/// A double counts as our side's action until it's interrupted: 1♥ X P ?
/// answers it, but 1♥ X 2♥ ? reads as 1♥ P 2♥ ?, so the doubler's partner
/// is back in the overcall menu, and 1♣ 1♠ X 2♠ ? as 1♣ 1♠ P 2♠ ?, opener
/// reopening.  What the double showed stays shown: d* reads it.  Only a bid
/// interrupts (redoubles: later).
#[must_use]
pub fn read_interrupted(auction: &[Call]) -> Vec<Call> {
    let ours = auction.len() % 2;
    let mut read = auction.to_vec();
    for (index, call) in auction.iter().enumerate() {
        if *call != Call::Double || index % 2 != ours {
            continue;
        }
        let next_bid = auction[index + 1..].iter().enumerate().find(|(_, call)| matches!(call, Call::Bid(_)));
        if let Some((offset, _)) = next_bid
            && (index + 1 + offset) % 2 != ours
        {
            read[index] = Call::Pass;
        }
    }
    read
}

/// A seat, relative to the player about to call
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// The player about to call
    Me,
    /// The opponent on the left
    Lho,
    /// Partner
    Partner,
    /// The opponent on the right
    Rho,
}

impl Who {
    /// Seats after the caller, in call order
    const fn offset(self) -> usize {
        match self {
            Self::Me => 0,
            Self::Lho => 1,
            Self::Partner => 2,
            Self::Rho => 3,
        }
    }

    /// This seat's partner
    #[must_use]
    pub const fn partner(self) -> Self {
        match self {
            Self::Me => Self::Partner,
            Self::Lho => Self::Rho,
            Self::Partner => Self::Me,
            Self::Rho => Self::Lho,
        }
    }
}

/// Everything public, from the point of view of the player to call
#[derive(Debug, Clone)]
pub struct AuctionView<'a> {
    /// The calls made so far
    pub calls: usize,
    /// The caller's role
    pub role: Role,
    /// Suits this player has bid, in order, without repeats
    pub own_suits: Vec<Suit>,
    /// Suits partner has bid
    pub partner_suits: Vec<Suit>,
    /// Suits the opponents have bid
    pub opponent_suits: Vec<Suit>,
    /// Partner's latest bid
    pub partner_last: Option<Bid>,
    /// My latest bid
    pub own_last: Option<Bid>,
    /// The opening bid, if anyone has bid
    pub opening: Option<Bid>,
    /// The latest bid by anyone: the contract so far
    pub contract: Option<Bid>,
    /// Where the opening bid is in the auction
    opening_index: Option<usize>,
    /// Bids (not passes, doubles or redoubles) made by each seat, by [`Who`] order
    bids: [usize; 4],
    /// Calls other than pass (bids, doubles, redoubles) made by each seat, by [`Who`] order
    acted: [usize; 4],
    /// Whether an opponent has called other than pass since our side first did
    interfered: bool,
    /// Passes since the latest call other than pass
    trailing_passes: usize,
    /// Where each seat's latest bid is in the auction, by [`Who`] order
    last_bid: [Option<usize>; 4],
    /// The generic node that made each call, where known
    history: Vec<Option<String>>,
    universe: &'a Universe,
    /// The hands each seat can hold, given its calls, in call order
    shown: &'a [StateSet; 4],
    /// The calls, as read: the multi's calls before its weak two may be
    /// read as passes
    auction: Vec<Call>,
    /// The calls with our side's interrupted doubles read as passes
    /// ([`read_interrupted`]): what the stage, the roles, who has acted
    /// and the lines read
    read: Vec<Call>,
    /// The opening is a weak two by agreement: the multi's 2♥ or 2♠
    weak_two_by_agreement: bool,
    /// Our side has made a game-forcing bid, and nobody has bid game since
    game_forced: bool,
    /// The latest bid was declared artificial (a transfer, say)
    last_bid_artificial: bool,
    /// The latest bid's node forces (one round or game)
    last_bid_forcing: bool,
    /// Partner's latest bid's node invites
    partner_invited: bool,
    /// Where the auction stands
    stage: Stage,
}

impl<'a> AuctionView<'a> {
    /// Read an auction from the seat about to call
    ///
    /// `shown` holds the hands each seat can hold given what its calls proved,
    /// indexed by call order from the dealer.
    #[must_use]
    pub fn new(auction: &[Call], universe: &'a Universe, shown: &'a [StateSet; 4]) -> Self {
        let actor = auction.len() % 4;
        let read = read_interrupted(auction);
        let mut view = Self {
            calls: auction.len(),
            role: Role::Unopened,
            own_suits: Vec::new(),
            partner_suits: Vec::new(),
            opponent_suits: Vec::new(),
            partner_last: None,
            own_last: None,
            opening: None,
            contract: None,
            opening_index: None,
            bids: [0; 4],
            acted: [0; 4],
            interfered: false,
            trailing_passes: read.iter().rev().take_while(|call| **call == Call::Pass).count(),
            last_bid: [None; 4],
            history: Vec::new(),
            universe,
            shown,
            auction: auction.to_vec(),
            read: read.clone(),
            weak_two_by_agreement: false,
            game_forced: false,
            last_bid_artificial: false,
            last_bid_forcing: false,
            partner_invited: false,
            stage: Stage::Opening,
        };

        // Which side has acted first, from the caller's: our side or theirs
        let mut ours_acted = false;
        for (index, call) in read.iter().enumerate() {
            if *call == Call::Pass {
                continue;
            }
            let seat = index % 4;
            let who = (seat + 4 - actor) % 4;
            let is_own = seat == actor;
            let is_partner = seat == (actor + 2) % 4;
            view.acted[who] += 1;
            if is_own || is_partner {
                if !ours_acted && view.role == Role::Overcaller && is_partner {
                    view.role = Role::Advancer;
                }
                ours_acted = true;
            } else if ours_acted {
                view.interfered = true;
            }

            let Call::Bid(bid) = call else { continue };
            view.bids[who] += 1;
            view.last_bid[who] = Some(index);
            view.contract = Some(*bid);
            if view.opening.is_none() {
                view.opening = Some(*bid);
                view.opening_index = Some(index);
            }

            if view.role == Role::Unopened {
                view.role = match (is_own, is_partner) {
                    (true, _) => Role::Opener,
                    (_, true) => Role::Responder,
                    _ => Role::Overcaller,
                };
            }
            if is_partner {
                view.partner_last = Some(*bid);
            }
            if is_own {
                view.own_last = Some(*bid);
            }

            let suits = match (is_own, is_partner) {
                (true, _) => &mut view.own_suits,
                (_, true) => &mut view.partner_suits,
                _ => &mut view.opponent_suits,
            };
            if let Some(suit) = bid.strain.suit()
                && !suits.contains(&suit)
            {
                suits.push(suit);
            }
        }
        view.stage = Stage::of(view.acted, view.opener() == Some(Who::Me));
        view
    }

    /// Record which generic node made each call, so availability can ask
    ///
    /// Defending against the multi, the opponents' latest 2♥ or 2♠ before
    /// our side acts (pass or correct, or the correction) is read as a
    /// natural weak two opened there, and their calls before it as passes:
    /// 2♦-P-2♥-? is 2♥-P-P-? and 2♦-P-2♥-P-P-? is 2♥-P-P-?.  Over the 2♦
    /// itself, and after an ask, nothing is read.
    #[must_use]
    pub fn with_history(mut self, history: Vec<Option<String>>) -> Self {
        self.history = history;
        let Some(start) = self.multi_weak_two() else { return self };
        let mut auction = self.auction.clone();
        auction[..start].fill(Call::Pass);
        let mut view = Self::new(&auction, self.universe, self.shown);
        view.auction = self.auction;
        view.history = self.history;
        view.weak_two_by_agreement = true;
        view
    }

    /// Where the multi's weak two is, read by the defenders, if anywhere
    fn multi_weak_two(&self) -> Option<usize> {
        if !self.role.defending() || self.opening_node().is_none_or(|node| !crate::system::origin_includes(node, MULTI)) {
            return None;
        }
        let theirs = self.opening_index? % 2;
        let ours_first = self.auction.iter().enumerate().find(|(index, call)| index % 2 != theirs && **call != Call::Pass);
        let before = ours_first.map_or(self.auction.len(), |(index, _)| index);
        let (index, call) = self.auction[..before]
            .iter()
            .enumerate()
            .rev()
            .find(|(index, call)| index % 2 == theirs && matches!(call, Call::Bid(_)))?;
        let Call::Bid(bid) = call else { return None };
        (bid.level.get() == 2 && matches!(bid.strain, Strain::Hearts | Strain::Spades)).then_some(index)
    }

    /// Record whether our side is in a game-forcing auction (the compiler
    /// knows which nodes force game)
    #[must_use]
    pub const fn with_game_forced(mut self, forced: bool) -> Self {
        self.game_forced = forced;
        self
    }

    /// Whether our side has made a game-forcing bid, and nobody has bid
    /// game since
    #[must_use]
    pub const fn game_forced(&self) -> bool {
        self.game_forced
    }

    /// Record whether the latest bid was declared artificial (the compiler
    /// knows which nodes are)
    #[must_use]
    pub const fn with_last_bid_artificial(mut self, artificial: bool) -> Self {
        self.last_bid_artificial = artificial;
        self
    }

    /// Whether the latest bid was declared artificial: not a contract
    /// anyone means to play
    #[must_use]
    pub const fn last_bid_artificial(&self) -> bool {
        self.last_bid_artificial
    }

    /// Record whether the latest bid forces (the compiler knows which nodes do)
    #[must_use]
    pub const fn with_last_bid_forcing(mut self, forcing: bool) -> Self {
        self.last_bid_forcing = forcing;
        self
    }

    /// Record whether partner's latest bid's node invites
    #[must_use]
    pub const fn with_partner_invited(mut self, invited: bool) -> Self {
        self.partner_invited = invited;
        self
    }

    /// Whether partner's latest bid's node invites
    #[must_use]
    pub const fn partner_invited(&self) -> bool {
        self.partner_invited
    }

    /// Whether the latest bid forces partner to bid on, for a round or to game
    #[must_use]
    pub const fn last_bid_forcing(&self) -> bool {
        self.last_bid_forcing
    }

    /// The latest call other than pass, and who made it
    #[must_use]
    pub fn last_call(&self) -> Option<(Who, Call)> {
        let index = self.auction.iter().rposition(|call| *call != Call::Pass)?;
        let who = match (index % 4 + 4 - self.calls % 4) % 4 {
            0 => Who::Me,
            1 => Who::Lho,
            2 => Who::Partner,
            _ => Who::Rho,
        };
        Some((who, self.auction[index]))
    }

    /// Whether the opening is the multi's weak two, read by the defenders
    #[must_use]
    pub const fn weak_two_by_agreement(&self) -> bool {
        self.weak_two_by_agreement
    }

    /// The generic node that made the opening bid, if known
    #[must_use]
    pub fn opening_node(&self) -> Option<&str> {
        self.history.get(self.opening_index?)?.as_deref()
    }

    /// The generic node that made a seat's latest bid, if known
    #[must_use]
    pub fn last_bid_node(&self, who: Who) -> Option<&str> {
        self.history.get(self.last_bid[who.offset()]?)?.as_deref()
    }

    /// A seat's latest call, pass included
    #[must_use]
    pub fn latest_call(&self, who: Who) -> Option<Call> {
        let seat = (self.calls + who.offset()) % 4;
        (0..self.auction.len()).rev().find(|index| index % 4 == seat).map(|index| self.auction[index])
    }

    /// The generic node that made a seat's latest call other than pass
    /// (a double, say), if known
    #[must_use]
    pub fn last_call_node(&self, who: Who) -> Option<&str> {
        let seat = (self.calls + who.offset()) % 4;
        let index = (0..self.auction.len()).rev().find(|index| index % 4 == seat && self.auction[*index] != Call::Pass)?;
        self.history.get(index)?.as_deref()
    }

    /// Whether partner has just doubled, and the opponent after passed: I'm
    /// answering the double
    #[must_use]
    pub fn partner_just_doubled(&self) -> bool {
        matches!(self.auction.as_slice(), [.., Call::Double, Call::Pass])
    }

    /// Whether a seat has doubled, interrupted doubles included
    #[must_use]
    pub fn doubled(&self, who: Who) -> bool {
        let seat = (self.calls + who.offset()) % 4;
        self.auction.iter().enumerate().any(|(index, call)| index % 4 == seat && *call == Call::Double)
    }

    /// How many bids a seat has made
    #[must_use]
    pub const fn bids_by(&self, who: Who) -> usize {
        self.bids[who.offset()]
    }

    /// How many calls other than pass a seat has made: bids, doubles and redoubles
    #[must_use]
    pub const fn acted_by(&self, who: Who) -> usize {
        self.acted[who.offset()]
    }

    /// Whether a seat passed before the opening bid: a passed hand
    #[must_use]
    pub fn passed_before_opening(&self, who: Who) -> bool {
        // A seat's first call is at its offset from the dealer.
        let seat = (self.calls + who.offset()) % 4;
        self.opening_index.is_some_and(|opening| seat < opening)
    }

    /// How many bids have been made in all
    #[must_use]
    pub fn bid_count(&self) -> usize {
        self.bids.iter().sum()
    }

    /// Whether an opponent has called other than pass since our side first did
    ///
    /// Uncontested nodes stop here: the opening side's after an overcall or a
    /// double, and the overcalling side's (a notrump overcall's "system on")
    /// once the opening side bids again.
    #[must_use]
    pub const fn interfered(&self) -> bool {
        self.interfered
    }

    /// Where the auction stands: see [`Stage`]
    #[must_use]
    pub const fn stage(&self) -> Stage {
        self.stage
    }

    /// The calls so far
    #[must_use]
    pub fn auction(&self) -> &[Call] {
        &self.auction
    }

    /// Whether players from both sides have acted (bid or doubled)
    #[must_use]
    pub const fn competitive(&self) -> bool {
        let ours = self.acted[0] + self.acted[2];
        let theirs = self.acted[1] + self.acted[3];
        ours > 0 && theirs > 0
    }

    /// Whether three or more players have acted (bid or doubled): the soup,
    /// where nothing is written yet unless a system is on
    #[must_use]
    pub fn complex(&self) -> bool {
        self.acted.iter().filter(|&&calls| calls > 0).count() >= 3
    }

    /// The most total points a seat can hold, given what its calls have proved
    #[must_use]
    pub fn max_points(&self, who: Who) -> u8 {
        self.universe.ranges(self.shown(who)).map_or(0, |(hcp, _)| hcp.1)
    }

    /// The seat that made the opening bid, if anyone has bid
    #[must_use]
    pub fn opener(&self) -> Option<Who> {
        let index = self.opening_index?;
        let offset = (index + 4 - self.calls % 4) % 4;
        [Who::Me, Who::Lho, Who::Partner, Who::Rho].into_iter().find(|who| who.offset() == offset)
    }

    /// Whether a pass now would end the auction: the balancing seat
    #[must_use]
    pub fn pass_ends_auction(&self) -> bool {
        self.opening.is_some() && self.trailing_passes >= 2
    }

    /// Whether a seat has had a turn (any call, a pass included)
    #[must_use]
    pub const fn has_called(&self, who: Who) -> bool {
        let actor = self.calls % 4;
        self.calls > (actor + who.offset()) % 4
    }

    /// The hands a seat can hold, given what its calls have proved
    #[must_use]
    pub fn shown(&self, who: Who) -> &StateSet {
        &self.shown[(self.calls + who.offset()) % 4]
    }

    /// What a seat's calls say about a fact about its hand
    #[must_use]
    pub fn status(&self, who: Who, fact: &Pred) -> Status {
        let fact = fact.resolve(self.shown(who.partner()), self.universe);
        Status::of(self.shown(who), &fact.set(self.universe))
    }

    /// Whether a seat's calls have proved a fact about its hand
    #[must_use]
    pub fn proves(&self, who: Who, fact: &Pred) -> bool {
        self.status(who, fact) == Status::Proven
    }

    /// The calls from the opening bid on, as read (the multi's weak two
    /// read as the opening, our interrupted doubles as passes), or none
    /// before anyone bids
    #[must_use]
    pub fn from_opening(&self) -> &[Call] {
        self.opening_index.map_or(&[], |index| &self.read[index..])
    }

    /// Whether the contract is our 3NT, bid as a game: ours, exactly 3NT, and
    /// not from an artificial node (a gambling 3NT is artificial)
    #[must_use]
    pub fn our_notrump_game(&self) -> bool {
        let Some(contract) = self.contract else { return false };
        contract.strain == Strain::Notrump && contract.level.get() == 3 && !self.their_contract() && !self.last_bid_artificial()
    }

    /// Whether the contract is partner's natural notrump bid: the latest bid,
    /// partner's, in notrump, and not artificial
    #[must_use]
    pub fn partner_natural_notrump(&self) -> bool {
        let latest = [Who::Me, Who::Lho, Who::Partner, Who::Rho]
            .into_iter()
            .filter_map(|who| self.last_bid[who.offset()].map(|index| (index, who)))
            .max_by_key(|(index, _)| *index);
        matches!(latest, Some((_, Who::Partner)))
            && self.contract.is_some_and(|contract| contract.strain == Strain::Notrump)
            && !self.last_bid_artificial()
    }

    /// Whether the latest bid was the opponents'
    #[must_use]
    pub fn their_contract(&self) -> bool {
        let latest = [Who::Me, Who::Lho, Who::Partner, Who::Rho]
            .into_iter()
            .filter_map(|who| self.last_bid[who.offset()].map(|index| (index, who)))
            .max_by_key(|(index, _)| *index);
        matches!(latest, Some((_, Who::Lho | Who::Rho)))
    }

    /// What a seat's calls pin down: its total points range and its length range in
    /// each suit ([`Suit::ASC`] order), or none if no hand fits them
    #[must_use]
    pub fn ranges(&self, who: Who) -> Option<crate::abstractions::state::Ranges> {
        self.universe.ranges(self.shown(who))
    }

    /// Whether the contract is our side's, at game or higher: 3NT, 4 of a
    /// major, 5 of a minor, or a slam
    #[must_use]
    pub fn our_game(&self) -> bool {
        let Some(contract) = self.contract else { return false };
        let game = match contract.strain {
            Strain::Notrump => 3,
            Strain::Hearts | Strain::Spades => 4,
            Strain::Clubs | Strain::Diamonds => 5,
        };
        !self.their_contract() && contract.level.get() >= game
    }

    /// The major both partners have shown 8+ cards in between them: with
    /// both, the longer, then spades
    #[must_use]
    pub fn agreed_major(&self) -> Option<Suit> {
        // Only the fewest cards each partner shows count: not the whole ranges.
        let shown = |suit: Suit| {
            Some(self.universe.shortest(self.shown(Who::Me), suit)? + self.universe.shortest(self.shown(Who::Partner), suit)?)
        };
        [Suit::Spades, Suit::Hearts]
            .into_iter()
            .map(|suit| Some((suit, shown(suit)?)))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .filter(|(_, shown)| *shown >= 8)
            .max_by_key(|(suit, shown)| (*shown, *suit == Suit::Spades))
            .map(|(suit, _)| suit)
    }

    /// The values a seat's possible hands give something, such as partner's
    /// possible key cards
    #[must_use]
    pub fn values(&self, who: Who, of: impl Fn(&crate::abstractions::state::HandState) -> Option<u8>) -> Vec<u8> {
        let mut values: Vec<u8> = self.universe.iter(self.shown(who)).filter_map(of).collect();
        values.sort_unstable();
        values.dedup();
        values
    }

    /// Suits nobody has bid, highest first
    #[must_use]
    pub fn unbid_suits(&self) -> Vec<Suit> {
        let bid = [&self.own_suits, &self.partner_suits, &self.opponent_suits];
        Suit::DESC
            .into_iter()
            .filter(|suit| !bid.iter().any(|suits| suits.contains(suit)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstractions::vocabulary::{at_least, points};
    use crate::system::calls;
    use crate::blocks::constructive::major_responses::SINGLE_RAISE;
    use crate::blocks::constructive::openings::MAJOR_OPENING;
    use std::sync::LazyLock;

    static UNIVERSE: LazyLock<Universe> = LazyLock::new(Universe::new);
    static NOTHING_SHOWN: LazyLock<[StateSet; 4]> = LazyLock::new(|| core::array::from_fn(|_| UNIVERSE.all()));

    fn view(auction: &str) -> AuctionView<'static> {
        AuctionView::new(&calls(auction), &UNIVERSE, &NOTHING_SHOWN)
    }

    #[test]
    fn roles_follow_who_opened() {
        assert_eq!(view("").role, Role::Unopened);
        assert_eq!(view("P P").role, Role::Unopened);
        assert_eq!(view("1H").role, Role::Overcaller);
        assert_eq!(view("1H P P").role, Role::Overcaller);
        assert_eq!(view("1H 1S P").role, Role::Advancer);
        assert_eq!(view("1H X P").role, Role::Advancer);
        assert_eq!(view("1H 1S P P 2H").role, Role::Overcaller);
        assert_eq!(view("1H P").role, Role::Responder);
        assert_eq!(view("1H P 1S P").role, Role::Opener);
        assert_eq!(view("1H 1S").role, Role::Responder);
        assert_eq!(view("P 1H P").role, Role::Responder);
    }

    #[test]
    fn the_same_situation_looks_the_same_from_any_seat() {
        let (first, second) = (view("1H P"), view("P 1H P"));
        assert_eq!(first.role, second.role);
        assert_eq!(first.partner_suits, second.partner_suits);
        assert_eq!(first.partner_last, second.partner_last);
    }

    #[test]
    fn suits_are_sorted_by_who_bid_them() {
        // The caller is the one who bid 2D, so partner opened.
        let view = view("1H 1S 2D 2S 3D P");
        assert_eq!(view.role, Role::Responder);
        assert_eq!(view.own_suits, [Suit::Diamonds]);
        assert_eq!(view.partner_suits, [Suit::Hearts, Suit::Diamonds]);
        assert_eq!(view.opponent_suits, [Suit::Spades]);
        assert_eq!(view.unbid_suits(), [Suit::Clubs]);
    }

    #[test]
    fn proofs_are_read_from_the_callers_seat() {
        // After 1D P, the dealer has shown 4+ diamonds and 12+; the caller is
        // the dealer's partner.
        let diamonds = UNIVERSE.set_where(|state| state.points() >= 12 && state.len(Suit::Diamonds) >= 4);
        let shown = [diamonds, UNIVERSE.all(), UNIVERSE.all(), UNIVERSE.all()];
        let view = AuctionView::new(&calls("1D P"), &UNIVERSE, &shown);

        assert!(view.proves(Who::Partner, &at_least(Suit::Diamonds, 4)));
        assert!(view.proves(Who::Partner, &points(12..)));
        assert_eq!(view.status(Who::Partner, &at_least(Suit::Diamonds, 5)), Status::Open);
        assert_eq!(view.status(Who::Partner, &points(..=11)), Status::Denied);
        assert_eq!(view.status(Who::Me, &points(12..)), Status::Open);
    }

    #[test]
    fn the_opening_and_who_has_bid_are_public() {
        let view = view("P 1H P 2H P").with_history(vec![
            None,
            Some(MAJOR_OPENING.to_owned()),
            None,
            Some(SINGLE_RAISE.to_owned()),
            None,
        ]);

        assert_eq!(view.role, Role::Opener);
        assert_eq!(view.opening.map(|bid| bid.to_string()).as_deref(), Some("1♥"));
        assert_eq!(view.opening_node(), Some(MAJOR_OPENING));
        assert_eq!(view.bids_by(Who::Me), 1);
        assert_eq!(view.bids_by(Who::Partner), 1);
        assert_eq!(view.bids_by(Who::Lho), 0);
        assert_eq!(view.bids_by(Who::Rho), 0);
    }

    #[test]
    fn interference_is_from_our_side_first_acting() {
        assert!(!view("1H P").interfered());
        assert!(view("1H 1S").interfered());
        assert!(view("1H X").interfered());
        // The opening isn't interference for the side that hasn't acted yet.
        assert!(!view("1H").interfered());
        assert!(!view("1H 1N P").interfered());
        assert!(view("1H 1N 2H").interfered());
    }

    #[test]
    fn the_balancing_seat_and_the_opener_are_public() {
        assert!(view("1H P P").pass_ends_auction());
        assert!(!view("1H P").pass_ends_auction());
        assert!(!view("P P").pass_ends_auction());
        assert_eq!(view("1H").opener(), Some(Who::Rho));
        assert_eq!(view("1H P P").opener(), Some(Who::Lho));
        assert_eq!(view("1H P").opener(), Some(Who::Partner));
        assert_eq!(view("").opener(), None);
        assert_eq!(view("1H X P").acted_by(Who::Partner), 1);
        assert_eq!(view("1H X P").bids_by(Who::Partner), 0);
        assert_eq!(view("1H 1S P").bid_count(), 2);
    }

    #[test]
    fn competitive_is_both_sides_and_complex_is_three_players() {
        assert!(!view("1H P 1S").competitive());
        assert!(view("1H 1S").competitive());
        assert!(view("1H X P").competitive());
        assert!(!view("1H 1S P").complex());
        assert!(view("1H 1S 2H").complex());
        assert!(view("1H X XX").complex());
    }

    #[test]
    fn every_position_has_one_stage() {
        let cases = [
            ("", Stage::Opening),
            ("P P", Stage::Opening),
            ("1H P", Stage::Responding),
            ("P 1H P", Stage::Responding),
            ("1H", Stage::Overcalling),
            ("1H P P", Stage::Overcalling),
            ("1D 1S P P", Stage::Reopening),
            ("1D 1S P 2S", Stage::Reopening),
            ("2H 2S P P", Stage::Reopening),
            ("1D X P P", Stage::Reopening),
            ("1H 1S 2H", Stage::CompetitiveSupport),
            ("1H 1S", Stage::CompetitiveSupport),
            ("1H X", Stage::CompetitiveSupport),
            ("1H 1S P P 2H P", Stage::CompetitiveSupport),
            ("1H P 1S P", Stage::Continuation),
            ("1H P 1S P 2D P", Stage::Continuation),
            ("1H P 1S 2D", Stage::Messy),
            ("1H 1S 2H P", Stage::Messy),
            ("1H 1S 2H P P", Stage::Messy),
            ("1H 1S P 2S P", Stage::Messy),
        ];
        for (auction, stage) in cases {
            assert_eq!(view(auction).stage(), stage, "{auction}");
        }
    }

    #[test]
    fn who_partners_whom() {
        for who in [Who::Me, Who::Lho, Who::Partner, Who::Rho] {
            assert_eq!(who.partner().partner(), who);
            assert_ne!(who.partner(), who);
        }
    }

    #[test]
    fn notrump_is_not_a_suit() {
        let view = view("1N P");
        assert_eq!(view.partner_suits, []);
        assert_eq!(view.unbid_suits(), Suit::DESC);
    }
}
