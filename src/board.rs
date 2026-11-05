//! A board: everything [`contract_bridge`] leaves out of a bare [`Auction`].

use contract_bridge::auction::{Auction, Call, IllegalCall};
use contract_bridge::{AbsoluteVulnerability, Contract, FullDeal, Penalty, Seat};
use thiserror::Error;

/// A deal at the table, with its dealer, vulnerability, and auction so far
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    /// The seat making the first call
    pub dealer: Seat,
    /// The vulnerable sides
    pub vul: AbsoluteVulnerability,
    /// The four hands
    pub deal: FullDeal,
    /// The calls made so far
    pub auction: Auction,
}

/// An illegal call met while replaying a sequence of calls
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[error("call {number} ({call} by {seat}) is illegal: {source}")]
pub struct ReplayError {
    /// Position of the offending call in the auction, counting from 1
    pub number: usize,
    /// The seat making the call
    pub seat: Seat,
    /// The offending call
    pub call: Call,
    /// The law it breaks
    pub source: IllegalCall,
}

impl Board {
    /// Create a board with an empty auction
    #[must_use]
    pub fn new(dealer: Seat, vul: AbsoluteVulnerability, deal: FullDeal) -> Self {
        Self {
            dealer,
            vul,
            deal,
            auction: Auction::new(),
        }
    }

    /// The seat making the call at this position in the auction (from 0)
    #[must_use]
    pub const fn seat_at(&self, index: usize) -> Seat {
        Seat::ALL[(self.dealer as usize + index) % 4]
    }

    /// The seat to call next, or `None` once the auction has ended
    #[must_use]
    pub fn to_act(&self) -> Option<Seat> {
        (!self.auction.has_ended()).then(|| self.seat_at(self.auction.len()))
    }

    /// The declarer so far, or `None` if nobody has bid
    #[must_use]
    pub fn declarer(&self) -> Option<Seat> {
        self.auction.declarer().map(|index| self.seat_at(index))
    }

    /// The final contract, or `None` if the auction is unfinished or passed out
    #[must_use]
    pub fn contract(&self) -> Option<Contract> {
        if !self.auction.has_ended() {
            return None;
        }

        let mut penalty = Penalty::Undoubled;

        for call in self.auction.iter().rev() {
            match *call {
                Call::Pass => {}
                Call::Double => penalty = penalty.max(Penalty::Doubled),
                Call::Redouble => penalty = Penalty::Redoubled,
                Call::Bid(bid) => return Some(Contract { bid, penalty }),
            }
        }
        None
    }

    /// Append calls to the auction, stopping at the first illegal one
    ///
    /// # Errors
    ///
    /// When a call is illegal.  The calls before it stay in the auction.
    pub fn replay(&mut self, calls: &[Call]) -> Result<(), ReplayError> {
        for &call in calls {
            let index = self.auction.len();
            self.auction.try_push(call).map_err(|source| ReplayError {
                number: index + 1,
                seat: self.seat_at(index),
                call,
                source,
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEAL: &str = "N:AKQ2.KJ3.Q72.J54 JT98.AQT.AK.AKQT 765.98765.JT9.98 43.42.86543.7632";

    fn board(dealer: Seat, calls: &str) -> Result<Board, ReplayError> {
        let mut board = Board::new(dealer, AbsoluteVulnerability::NONE, DEAL.parse().unwrap());
        let calls: Vec<Call> = calls
            .split_whitespace()
            .map(|call| call.parse().unwrap())
            .collect();
        board.replay(&calls)?;
        Ok(board)
    }

    #[test]
    fn seat_to_act_rotates_from_the_dealer() {
        assert_eq!(board(Seat::West, "").unwrap().to_act(), Some(Seat::West));
        assert_eq!(board(Seat::West, "P").unwrap().to_act(), Some(Seat::North));
        assert_eq!(board(Seat::South, "P P P").unwrap().to_act(), Some(Seat::East));
    }

    #[test]
    fn nobody_acts_after_the_final_pass() {
        assert_eq!(board(Seat::East, "1C P P P").unwrap().to_act(), None);
        assert_eq!(board(Seat::East, "P P P P").unwrap().to_act(), None);
    }

    #[test]
    fn declarer_is_absolute_and_first_to_name_the_strain() {
        // E 1H, W 1S, E 2S: West named spades first.
        let board = board(Seat::East, "1H P 1S P 2S P P P").unwrap();
        assert_eq!(board.declarer(), Some(Seat::West));
    }

    #[test]
    fn contract_tracks_the_penalty() {
        let contract = |calls| board(Seat::North, calls).unwrap().contract().map(|c| c.to_string());
        assert_eq!(contract("1H P P P").as_deref(), Some("1♥"));
        assert_eq!(contract("1H X P P P").as_deref(), Some("1♥x"));
        assert_eq!(contract("1H X XX P P P").as_deref(), Some("1♥xx"));
        assert_eq!(contract("1H X 1S P P P").as_deref(), Some("1♠"));
    }

    #[test]
    fn no_contract_when_unfinished_or_passed_out() {
        assert_eq!(board(Seat::North, "1H P P").unwrap().contract(), None);
        assert_eq!(board(Seat::North, "P P P P").unwrap().contract(), None);
    }

    #[test]
    fn replay_names_the_illegal_call_and_keeps_what_came_before() {
        let mut board = Board::new(Seat::East, AbsoluteVulnerability::NONE, DEAL.parse().unwrap());
        let calls = ["1H", "P", "1C"].map(|call| call.parse().unwrap());
        let error = board.replay(&calls).unwrap_err();

        assert_eq!(error.number, 3);
        assert_eq!(error.seat, Seat::West);
        assert!(error.to_string().contains("Law 27"), "{error}");
        assert_eq!(board.auction.len(), 2);
    }
}
