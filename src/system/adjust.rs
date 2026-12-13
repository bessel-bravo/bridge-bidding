//! Strength that moves with the auction: one default range, shifted by
//! public facts.
//!
//! Competitive nodes are highly generic: the same overcall serves 1♥-?, the
//! balancing seat and a weak two, at whatever level the suit has to be bid.
//! So a node states its default strength once (as if over a one-level suit
//! opening, in the direct seat, at its cheapest price), and two things move
//! its minimum, never its maximum:
//!
//! - **The situation** ([`Adjustment`]): public state, such as the balancing
//!   seat or a two-level opening.  The first that applies decides.
//! - **The price** ([`Cost`]): how high this bid, or partner's answer to it,
//!   has to go.  Each level costs [`Adjustments::hcp_per_level`].
//!
//! The shifted range is an ordinary `hcp` predicate, so what each bid proves
//! is still exact, at every position it's bid.

use super::available::Available;
use super::view::{AuctionView, Who};
use crate::abstractions::vocabulary::points;
use crate::constraint::{Pred, never};
use contract_bridge::Strain;
use contract_bridge::auction::Call;
use core::fmt;
use core::ops::{Bound, RangeBounds};

/// What a bid's level costs in strength
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    /// Nothing: the bid is only made at one level
    Free,
    /// Each level of the bid above this one: an overcall counts from 1, a
    /// raise from 2
    Above(u8),
    /// Each level above two that partner must bid to name the lowest unbid
    /// suit: a takeout double (1♥ and 1♦ cost nothing, 2♠ one level, 3♠ two)
    Advance,
    /// The rank of the contract so far, in steps of five strains that break
    /// at the majors: a double priced by what it doubles, stated at 1♥.
    ///
    /// | Contract     | Levels |
    /// |--------------|--------|
    /// | 1♣, 1♦       | -1     |
    /// | 1♥ .. 2♦     | 0      |
    /// | 2♥ .. 3♦     | 1      |
    /// | 3♥ .. 4♦     | 2      |
    /// | 4♥ .. 5♦     | 3      |
    /// | ...          | ...    |
    Rank,
}

impl Cost {
    /// How many levels this call costs here
    #[must_use]
    pub fn levels(self, view: &AuctionView<'_>, call: Call) -> i8 {
        let unsigned = |levels: u8| i8::try_from(levels).unwrap_or(i8::MAX);
        match (self, call) {
            (Self::Free, _) => 0,
            (Self::Above(base), Call::Bid(bid)) => unsigned(bid.level.get().saturating_sub(base)),
            (Self::Above(_), _) => 0,
            (Self::Rank, _) => view.contract.map_or(0, |contract| {
                // Strains from 1♣ = 0 upward, so 1♥ = 2 starts step 0.
                let strain = match contract.strain {
                    Strain::Clubs => 0,
                    Strain::Diamonds => 1,
                    Strain::Hearts => 2,
                    Strain::Spades => 3,
                    Strain::Notrump => 4,
                };
                let rank = (i16::from(contract.level.get()) - 1) * 5 + strain;
                i8::try_from((rank + 3).div_euclid(5) - 1).unwrap_or(i8::MAX)
            }),
            (Self::Advance, _) => {
                let lowest = view.unbid_suits().last().copied();
                match (lowest, view.contract) {
                    (Some(suit), Some(contract)) => {
                        let level = contract.level.get();
                        let cheapest = if Strain::from(suit) > contract.strain { level } else { level + 1 };
                        unsigned(cheapest.saturating_sub(2))
                    }
                    _ => 0,
                }
            }
        }
    }
}

/// A node's default strength, and what its level costs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strength {
    /// The default minimum
    pub min: u8,
    /// The maximum, which never moves
    pub max: Option<u8>,
    /// What the level costs
    pub cost: Cost,
    /// The whole range moves with the price, maximum too, and the situation
    /// doesn't move it: answers whose ranges are relative to the level,
    /// like a takeout double's
    pub band: bool,
    /// The situation moves the minimum too; off for answers priced only by
    /// their level, like a competitive raise
    pub situational: bool,
}

impl Strength {
    /// A default total points range, such as `8..=16` or `18..`
    #[must_use]
    pub fn new(range: impl RangeBounds<u8>, cost: Cost) -> Self {
        let min = match range.start_bound() {
            Bound::Included(&low) => low,
            Bound::Excluded(&low) => low + 1,
            Bound::Unbounded => 0,
        };
        let max = match range.end_bound() {
            Bound::Included(&high) => Some(high),
            Bound::Excluded(&high) => Some(high - 1),
            Bound::Unbounded => None,
        };
        Self { min, max, cost, band: false, situational: true }
    }

    /// A range whose minimum moves only with the price, not the situation
    #[must_use]
    pub fn priced(range: impl RangeBounds<u8>, cost: Cost) -> Self {
        Self { situational: false, ..Self::new(range, cost) }
    }

    /// A range that moves whole with the price, and ignores the situation
    #[must_use]
    pub fn band(range: impl RangeBounds<u8>, cost: Cost) -> Self {
        Self { band: true, situational: false, ..Self::new(range, cost) }
    }

    /// The minimum after shifting it this much
    #[must_use]
    pub fn shifted_min(&self, shift: i16) -> u8 {
        // A band from nothing stays from nothing: 0-8 over 1♥ is 0-11 over 2♠.
        if self.band && self.min == 0 {
            return 0;
        }
        u8::try_from((i16::from(self.min) + shift).max(0)).unwrap_or(u8::MAX)
    }

    /// The total points range after this shift, minimum and maximum, or none if empty
    #[must_use]
    pub fn range(&self, shift: i16) -> Option<(u8, Option<u8>)> {
        let min = self.shifted_min(shift);
        let moved = |max: u8| if self.band { u8::try_from((i16::from(max) + shift).max(0)).unwrap_or(u8::MAX) } else { max };
        match self.max.map(moved) {
            Some(max) if min > max => None,
            max => Some((min, max)),
        }
    }

    /// The hands strong enough after shifting the minimum this much
    #[must_use]
    pub fn hands(&self, shift: i16) -> Pred {
        match self.range(shift) {
            None => never(),
            Some((min, Some(max))) => points(min..=max),
            Some((min, None)) => points(min..),
        }
    }
}

impl fmt::Display for Strength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.max {
            Some(max) => write!(f, "{}-{max} TP", self.min)?,
            None => write!(f, "{}+ TP", self.min)?,
        }
        match self.cost {
            Cost::Free => Ok(()),
            Cost::Above(1) => f.write_str(", more for each level above one"),
            Cost::Above(base) => write!(f, ", more for each level above {base}"),
            Cost::Advance => f.write_str(", more when partner must answer above two"),
            Cost::Rank => f.write_str(" over 1♥ to 2♦: 3 fewer over 1♣/1♦, 3 more over 2♥ to 3♦, and so on"),
        }
    }
}

/// A named public situation that shifts every competitive minimum
#[derive(Debug, Clone)]
pub struct Adjustment {
    /// Name, for reports
    pub name: String,
    /// Where it applies: public information only
    pub available: Available,
    /// How much it moves each minimum
    pub shift: i8,
}

impl Adjustment {
    /// A situation and its shift
    #[must_use]
    pub fn new(name: impl Into<String>, available: Available, shift: i8) -> Self {
        Self {
            name: name.into(),
            available,
            shift,
        }
    }
}

/// A system's strength adjustments
#[derive(Debug, Clone)]
pub struct Adjustments {
    /// Situations, in order: the first that applies decides
    pub situations: Vec<Adjustment>,
    /// Sides, in order, the first that applies deciding: what partner's
    /// opening (or mine) is worth against the one-level opening every price
    /// is stated over.  Unlike a situation, a side moves every strength,
    /// answers priced only by their level included (agreed 2026-12-13: +6
    /// opposite our weak two, -6 for the weak two's own side)
    pub sides: Vec<Adjustment>,
    /// What each level of price costs
    pub hcp_per_level: u8,
    /// Pre-emptive bids are only made while the opponents may hold this
    /// much between them, from what their calls have shown
    pub preempt_needs: u8,
}

impl Default for Adjustments {
    fn default() -> Self {
        Self {
            situations: Vec::new(),
            sides: Vec::new(),
            hcp_per_level: 3,
            preempt_needs: 26,
        }
    }
}

impl Adjustments {
    /// The situation that applies here, if any
    #[must_use]
    pub fn situation(&self, view: &AuctionView<'_>) -> Option<&Adjustment> {
        self.situations.iter().find(|situation| situation.available.holds(view))
    }

    /// Whether a pre-empt makes sense here: the opponents may hold enough
    #[must_use]
    pub fn preempt_allowed(&self, view: &AuctionView<'_>) -> bool {
        u16::from(view.max_points(Who::Lho)) + u16::from(view.max_points(Who::Rho)) >= u16::from(self.preempt_needs)
    }

    /// How far a node's minimum moves for this call here: situation and price
    #[must_use]
    pub fn shift(&self, view: &AuctionView<'_>, strength: &Strength, call: Call) -> i16 {
        let situation = if !strength.situational { 0 } else { self.situation(view).map_or(0, |situation| i16::from(situation.shift)) };
        let side = self.sides.iter().find(|side| side.available.holds(view)).map_or(0, |side| i16::from(side.shift));
        situation + side + i16::from(strength.cost.levels(view, call)) * i16::from(self.hcp_per_level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstractions::state::{StateSet, Universe};
    use crate::system::available::balancing;
    use crate::system::calls;

    fn levels(auction: &str, cost: Cost, call: &str) -> i8 {
        let universe = Universe::new();
        let shown: [StateSet; 4] = core::array::from_fn(|_| universe.all());
        let view = AuctionView::new(&calls(auction), &universe, &shown);
        cost.levels(&view, call.parse().expect("a call"))
    }

    #[test]
    fn a_takeout_double_costs_partners_answer_above_two() {
        assert_eq!(levels("1C", Cost::Advance, "X"), 0);
        assert_eq!(levels("1D", Cost::Advance, "X"), 0);
        assert_eq!(levels("1S", Cost::Advance, "X"), 0);
        assert_eq!(levels("2S", Cost::Advance, "X"), 1);
        assert_eq!(levels("3S", Cost::Advance, "X"), 2);
    }

    #[test]
    fn an_overcall_costs_its_level_above_one() {
        assert_eq!(levels("1H", Cost::Above(1), "1S"), 0);
        assert_eq!(levels("1H", Cost::Above(1), "2C"), 1);
        assert_eq!(levels("2S 3H P", Cost::Above(2), "4H"), 2);
        assert_eq!(levels("1H", Cost::Free, "2C"), 0);
    }

    #[test]
    fn a_double_costs_the_rank_of_what_it_doubles() {
        assert_eq!(levels("1C", Cost::Rank, "X"), -1);
        assert_eq!(levels("1D", Cost::Rank, "X"), -1);
        assert_eq!(levels("1H", Cost::Rank, "X"), 0);
        assert_eq!(levels("1S", Cost::Rank, "X"), 0);
        assert_eq!(levels("2D", Cost::Rank, "X"), 0);
        assert_eq!(levels("2H", Cost::Rank, "X"), 1);
        assert_eq!(levels("3D", Cost::Rank, "X"), 1);
        assert_eq!(levels("3H", Cost::Rank, "X"), 2);
        assert_eq!(levels("4H", Cost::Rank, "X"), 3);
        assert_eq!(levels("1C 1H P P", Cost::Rank, "X"), 0);
        assert_eq!(levels("1S 2H P P", Cost::Rank, "X"), 1);
    }

    #[test]
    fn situations_and_price_move_only_the_minimum() {
        let universe = Universe::new();
        let shown: [StateSet; 4] = core::array::from_fn(|_| universe.all());
        let adjustments = Adjustments {
            situations: vec![Adjustment::new("balancing", balancing(), -3)],
            ..Adjustments::default()
        };
        let overcall = Strength::new(8..=16, Cost::Above(1));
        let direct = AuctionView::new(&calls("1H"), &universe, &shown);
        let balancing = AuctionView::new(&calls("1H P P"), &universe, &shown);
        let two_clubs = "2C".parse().expect("a call");

        assert_eq!(adjustments.shift(&direct, &overcall, two_clubs), 3);
        assert_eq!(adjustments.shift(&balancing, &overcall, two_clubs), 0);
        assert_eq!(overcall.shifted_min(-9), 0);
        assert_eq!(overcall.hands(9).set(&universe).count(), 0);
        assert_eq!(overcall.to_string(), "8-16 TP, more for each level above one");

        // A band moves whole, and the situation doesn't touch it.
        let jump = Strength::band(9..=11, Cost::Advance);
        let two_spades = AuctionView::new(&calls("2S X P"), &universe, &shown);
        let shift = adjustments.shift(&two_spades, &jump, "X".parse().expect("a call"));
        assert_eq!(shift, 3);
        assert_eq!(jump.hands(shift).set(&universe), crate::abstractions::vocabulary::points(12..=14).set(&universe));
    }
}
