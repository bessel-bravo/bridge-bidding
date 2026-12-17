//! Part scores by expectation: what partner probably holds, and whether a
//! hand competes.
//!
//! Games are bid on proof (combined total points and fits the auction has shown).
//! Part-score competition can't wait for proof, so it reads expectations,
//! against the tables in [`tricks`](crate::abstractions::tricks) (how high
//! to compete: [`compete_level`]):
//!
//! - [`partner_hcp`]: partner's expected TP, 10 + d* (difference points,
//!   [`dstar`](super::dstar), since 2026-12-17), within partner's shown range.
//! - [`partner_length`]: what partner probably holds in a suit (competing
//!   counts only the trumps partner has shown),
//!   from what every seat has shown: each of the other three seats starts
//!   at the middle of the range its calls have shown (counting no more than
//!   twice an even share, so a seat that's shown nothing starts near a
//!   quarter of the deck), then all three move
//!   evenly (each kept within its range) until they hold exactly what I
//!   can't see: 40 TP, or 13 cards in the suit, less mine.

use super::dstar::{DStar, EVEN};
use super::view::{AuctionView, Who};
use crate::abstractions::state::MAX_POINTS;
use crate::abstractions::tricks::{compete_level, round};
use crate::abstractions::vocabulary::{at_least, points};
use crate::constraint::{Pred, all, any, never, not};
use contract_bridge::auction::Call;
use contract_bridge::Suit;

/// What partner probably holds of something shared out among four seats
/// (HCP, or cards in a suit), from each seat's shown range
///
/// Each seat starts at the middle of its range (its top counted as no more
/// than twice an even share); all three then move by the same amount, each
/// kept within its range, until together they hold what I can't see.
/// Rounded.
#[must_use]
pub fn share(total: u8, mine: u8, partner: (u8, u8), others: [(u8, u8); 2]) -> u8 {
    let seats = [partner, others[0], others[1]];
    let unseen = f32::from(total.saturating_sub(mine));
    let typical_top = f32::from(total) / 2.0;
    let at = |shift: f32, (low, high): (u8, u8)| {
        let (low, high) = (f32::from(low), f32::from(high.max(low)));
        (f32::midpoint(low, high.min(typical_top.max(low))) + shift).clamp(low, high)
    };
    let held = |shift: f32| -> f32 { seats.iter().map(|seat| at(shift, *seat)).sum() };
    // The shift at which the three seats hold exactly what's unseen.
    let reach = f32::from(total);
    let (mut low, mut high) = (-reach, reach);
    for _ in 0..40 {
        let middle = f32::midpoint(low, high);
        if held(middle) < unseen { low = middle } else { high = middle }
    }
    round(at(f32::midpoint(low, high), partner)).unwrap_or(partner.0)
}

/// The HCP ranges of partner and the opponents, as shown
fn hcp_ranges(view: &AuctionView<'_>) -> [(u8, u8); 3] {
    [Who::Partner, Who::Lho, Who::Rho].map(|who| view.ranges(who).map_or((0, MAX_POINTS), |(hcp, _)| hcp))
}

/// The ranges of length in a suit of partner and the opponents, as shown
fn length_ranges(view: &AuctionView<'_>, suit: Suit) -> [(u8, u8); 3] {
    let index = Suit::ASC.iter().position(|s| *s == suit).expect("every suit");
    [Who::Partner, Who::Lho, Who::Rho].map(|who| view.ranges(who).map_or((0, 13), |(_, lengths)| lengths[index]))
}

/// The TP partner probably holds, opposite this many of mine: 10 + d*
/// (difference points, agreed 2026-12-17; it replaced [`share`] for
/// strength), rounded, within what partner has shown
#[must_use]
pub fn partner_hcp(view: &AuctionView<'_>, mine: u8) -> u8 {
    partner_expected(&DStar::of(view), hcp_ranges(view)[0], mine)
}

/// Partner's expected TP from d*, opposite this many of mine, kept within
/// partner's shown range
fn partner_expected(dstar: &DStar, (low, high): (u8, u8), mine: u8) -> u8 {
    let expected = EVEN + dstar.value(f32::from(mine) - EVEN);
    round(expected.clamp(f32::from(low), f32::from(high.max(low)))).unwrap_or(low)
}

/// The cards partner probably holds in a suit, opposite this many of mine
#[must_use]
pub fn partner_length(view: &AuctionView<'_>, suit: Suit, mine: u8) -> u8 {
    let [partner, lho, rho] = length_ranges(view, suit);
    share(13, mine, partner, [lho, rho])
}

/// The hands whose total points and partner's probable (see
/// [`partner_hcp`]) make between `low` and `high` (if any) combined TP
#[must_use]
pub fn expects_combined(view: &AuctionView<'_>, low: u8, high: Option<u8>) -> Pred {
    let [partner, _, _] = hcp_ranges(view);
    let dstar = DStar::of(view);
    let reaches = |mine: u8| {
        let combined = mine + partner_expected(&dstar, partner, mine);
        combined >= low && high.is_none_or(|high| combined <= high)
    };
    any(runs((0..=MAX_POINTS).filter(|mine| reaches(*mine))).into_iter().map(|(low, high)| points(low..=high)).collect())
}

/// The hands that would compete with this call in this suit: a proven fit
/// (8+ trumps, mine plus what partner has shown), and the trumps and the
/// combined total points we expect (mine plus partner's probable) reach its
/// level
///
/// Exact over this hand's states: one HCP range per length held (8+ as 8).
#[must_use]
pub fn competes(view: &AuctionView<'_>, suit: Suit, call: Call) -> Pred {
    competes_with(view, suit, call, 0, false)
}

/// As [`competes`], for rebidding my own six-card or longer suit: my six
/// count as a fit (6-0 is acceptable), and the trumps are mine plus what
/// partner has shown
#[must_use]
pub fn rebids_own_suit(view: &AuctionView<'_>, suit: Suit, call: Call) -> Pred {
    competes_with(view, suit, call, 0, true)
}

/// The combined total points we must expect to compete to game by
/// expectation
pub const COMPETITIVE_GAME_POINTS: u8 = 22;

/// As [`competes`], for a game: also 22+ combined TP expected
#[must_use]
pub fn competes_to_game(view: &AuctionView<'_>, suit: Suit, call: Call) -> Pred {
    competes_with(view, suit, call, COMPETITIVE_GAME_POINTS, false)
}

/// As [`competes`], with at least this many combined TP expected; `alone`:
/// six of my own are a fit
fn competes_with(view: &AuctionView<'_>, suit: Suit, call: Call, minimum: u8, alone: bool) -> Pred {
    let Call::Bid(bid) = call else { return never() };
    let level = bid.level.get();
    let [partner, _, _] = hcp_ranges(view);
    let dstar = DStar::of(view);
    let lengths = length_ranges(view, suit);
    let reaches = |length: u8, points: u8| {
        let trumps = length + lengths[0].0;
        // A proven fit first: points never stand in for trumps.
        if trumps < 8 && !(alone && length >= 6) {
            return false;
        }
        let combined = points + partner_expected(&dstar, partner, points);
        if combined < minimum {
            return false;
        }
        compete_level(trumps, combined).is_some_and(|most| most >= level)
    };

    // Lengths are known in bands up to 8+, which counts as eight.
    let mut ways = Vec::new();
    for length in if alone { 6..=8 } else { 0..=8 } {
        let exactly = match length {
            0 => not(at_least(suit, 1)),
            8 => at_least(suit, 8),
            _ => all(vec![at_least(suit, length), not(at_least(suit, length + 1))]),
        };
        for (low, high) in runs((0..=MAX_POINTS).filter(|points| reaches(length, *points))) {
            ways.push(all(vec![exactly.clone(), points(low..=high)]));
        }
    }
    any(ways)
}

/// Consecutive values as inclusive ranges
fn runs(values: impl Iterator<Item = u8>) -> Vec<(u8, u8)> {
    let mut runs: Vec<(u8, u8)> = Vec::new();
    for value in values {
        match runs.last_mut() {
            Some((_, high)) if *high + 1 == value => *high = value,
            _ => runs.push((value, value)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_i_cant_see_spreads_evenly_within_each_range() {
        // Nothing shown anywhere: 30 among three.
        assert_eq!(share(40, 10, (0, 37), [(0, 37), (0, 37)]), 10);
        // 1♥ P 2♥ P P, me 10: opener 12-14 (13), responder 6-10 (8),
        // partner 0-17 (8.5): 29.5, so each half a point more.
        assert_eq!(share(40, 10, (0, 17), [(12, 14), (6, 10)]), 9);
        // Me 0: opener 14 and responder 10 at most, so partner 16.
        assert_eq!(share(40, 0, (0, 17), [(12, 14), (6, 10)]), 16);
        // 1♦ 1♠ 2♦ P P, the overcaller with 8: opener 12-21 (16.5) and
        // responder 8-9 leave partner, who passed with 0-12, about 6.
        assert_eq!(share(40, 8, (0, 12), [(12, 21), (8, 9)]), 6);
        // Never past partner's maximum.
        assert_eq!(share(40, 0, (0, 5), [(12, 14), (6, 9)]), 5);
        // Suits: six hearts, nobody else showing any: seven among three.
        assert_eq!(share(13, 6, (0, 13), [(0, 8), (0, 8)]), 2);
        // Four spades, opener five or more, responder three: one left.
        assert_eq!(share(13, 4, (0, 13), [(5, 10), (3, 3)]), 1);
    }

    #[test]
    fn runs_group_consecutive_values() {
        assert_eq!(runs([1, 2, 3, 5, 7, 8].into_iter()), vec![(1, 3), (5, 5), (7, 8)]);
    }
}
