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
use contract_bridge::{Bid, Suit};

/// The caller's relationship to the auction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Nobody has bid
    Unopened,
    /// This player opened
    Opener,
    /// Partner opened
    Responder,
    /// An opponent opened
    Defender,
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
    /// The opening bid, if anyone has bid
    pub opening: Option<Bid>,
    /// The latest bid by anyone: the contract so far
    pub contract: Option<Bid>,
    /// Where the opening bid is in the auction
    opening_index: Option<usize>,
    /// Bids (not passes, doubles or redoubles) made by each seat, by [`Who`] order
    bids: [usize; 4],
    /// Where each seat's latest bid is in the auction, by [`Who`] order
    last_bid: [Option<usize>; 4],
    /// The generic node that made each call, where known
    history: Vec<Option<String>>,
    universe: &'a Universe,
    /// The hands each seat can hold, given its calls, in call order
    shown: &'a [StateSet; 4],
}

impl<'a> AuctionView<'a> {
    /// Read an auction from the seat about to call
    ///
    /// `shown` holds the hands each seat can hold given what its calls proved,
    /// indexed by call order from the dealer.
    #[must_use]
    pub fn new(auction: &[Call], universe: &'a Universe, shown: &'a [StateSet; 4]) -> Self {
        let actor = auction.len() % 4;
        let mut view = Self {
            calls: auction.len(),
            role: Role::Unopened,
            own_suits: Vec::new(),
            partner_suits: Vec::new(),
            opponent_suits: Vec::new(),
            partner_last: None,
            opening: None,
            contract: None,
            opening_index: None,
            bids: [0; 4],
            last_bid: [None; 4],
            history: Vec::new(),
            universe,
            shown,
        };

        for (index, call) in auction.iter().enumerate() {
            let Call::Bid(bid) = call else { continue };
            let seat = index % 4;
            view.bids[(seat + 4 - actor) % 4] += 1;
            view.last_bid[(seat + 4 - actor) % 4] = Some(index);
            view.contract = Some(*bid);
            if view.opening.is_none() {
                view.opening = Some(*bid);
                view.opening_index = Some(index);
            }
            let is_own = seat == actor;
            let is_partner = seat == (actor + 2) % 4;

            if view.role == Role::Unopened {
                view.role = match (is_own, is_partner) {
                    (true, _) => Role::Opener,
                    (_, true) => Role::Responder,
                    _ => Role::Defender,
                };
            }
            if is_partner {
                view.partner_last = Some(*bid);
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
        view
    }

    /// Record which generic node made each call, so availability can ask
    #[must_use]
    pub fn with_history(mut self, history: Vec<Option<String>>) -> Self {
        self.history = history;
        self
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

    /// How many bids a seat has made
    #[must_use]
    pub const fn bids_by(&self, who: Who) -> usize {
        self.bids[who.offset()]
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
    use crate::abstractions::vocabulary::{at_least, hcp};
    use crate::system::calls;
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
        assert_eq!(view("1H").role, Role::Defender);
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
        let diamonds = UNIVERSE.set_where(|state| state.hcp >= 12 && state.len(Suit::Diamonds) >= 4);
        let shown = [diamonds, UNIVERSE.all(), UNIVERSE.all(), UNIVERSE.all()];
        let view = AuctionView::new(&calls("1D P"), &UNIVERSE, &shown);

        assert!(view.proves(Who::Partner, &at_least(Suit::Diamonds, 4)));
        assert!(view.proves(Who::Partner, &hcp(12..)));
        assert_eq!(view.status(Who::Partner, &at_least(Suit::Diamonds, 5)), Status::Open);
        assert_eq!(view.status(Who::Partner, &hcp(..=11)), Status::Denied);
        assert_eq!(view.status(Who::Me, &hcp(12..)), Status::Open);
    }

    #[test]
    fn the_opening_and_who_has_bid_are_public() {
        let view = view("P 1H P 2H P").with_history(vec![
            None,
            Some("major opening".to_owned()),
            None,
            Some("single raise".to_owned()),
            None,
        ]);

        assert_eq!(view.role, Role::Opener);
        assert_eq!(view.opening.map(|bid| bid.to_string()).as_deref(), Some("1♥"));
        assert_eq!(view.opening_node(), Some("major opening"));
        assert_eq!(view.bids_by(Who::Me), 1);
        assert_eq!(view.bids_by(Who::Partner), 1);
        assert_eq!(view.bids_by(Who::Lho), 0);
        assert_eq!(view.bids_by(Who::Rho), 0);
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
