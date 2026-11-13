//! Part scores by expectation: how many tricks a partnership takes, and how
//! high to compete.
//!
//! Games are bid on proof (combined HCP and fits the auction has shown).
//! Part-score competition can't wait for proof, so it reads expectations:
//!
//! - [`expected_tricks`]: tricks taken in a suit contract, by trumps held
//!   between the hands and combined HCP (the table below), rounded.
//! - [`defensive_tricks`]: tricks we take defending their 8-card fit, by our
//!   trumps and combined HCP: for the penalty pass (TODO: use it there).
//! - [`compete_level`]: how high to compete in our fit (agreed 2026-11-13).
//!   At equal vulnerability we'd rather play our 8-card fit at the two level
//!   with 16-18 between us than let them play theirs.  Each of these moves
//!   that one level: vulnerable -1 (TODO: vulnerability isn't in the
//!   system yet, so it's taken as equal), each trump above 8 +1 (up to 10),
//!   each strength band above 16-18 +1 (19-21, 22-24, 25+).  Never below
//!   16-18 between us (TODO: sacrifices).  That's one level above where
//!   [`expected_tricks`] says we make, since they'd make theirs.
//! - [`partner_hcp`] and [`partner_length`]: what partner probably holds
//!   (competing uses the HCP; trumps count only what partner has shown),
//!   from what every seat has shown: each of the other three seats starts
//!   at the middle of the range its calls have shown (counting no more than
//!   twice an even share, so a seat that's shown nothing starts near a
//!   quarter of the deck), then all three move
//!   evenly (each kept within its range) until they hold exactly what I
//!   can't see: 40 HCP, or 13 cards in the suit, less mine.

use super::view::{AuctionView, Who};
use crate::abstractions::state::MAX_HCP;
use crate::abstractions::vocabulary::{at_least, hcp};
use crate::constraint::{Pred, all, any, never, not};
use contract_bridge::auction::Call;
use contract_bridge::Suit;

/// Expected tricks in a suit contract: rows by trumps between the hands (6 or
/// fewer, 7, 8, 9, 10, 11+), columns by combined HCP (0-11, 12-15, 16-18,
/// 19-21, 22-24, 25-28, 29+); `None` where it's rare
const TRICKS: [[Option<f32>; 7]; 6] = [
    [Some(1.3), Some(2.5), Some(3.6), Some(4.7), Some(5.9), Some(7.2), Some(8.9)],
    [Some(2.8), Some(4.5), Some(5.8), Some(7.1), Some(8.4), Some(9.6), Some(11.1)],
    [Some(4.4), Some(5.9), Some(7.1), Some(8.3), Some(9.3), Some(10.5), Some(11.7)],
    [Some(5.6), Some(7.1), Some(8.1), Some(9.1), Some(10.1), Some(11.0), Some(12.0)],
    [None, Some(7.8), Some(8.7), Some(9.6), Some(10.4), Some(11.2), None],
    [None, None, Some(9.3), Some(9.8), None, None, None],
];

/// The column of [`TRICKS`] for combined HCP
const fn tricks_column(hcp: u8) -> usize {
    match hcp {
        0..=11 => 0,
        12..=15 => 1,
        16..=18 => 2,
        19..=21 => 3,
        22..=24 => 4,
        25..=28 => 5,
        _ => 6,
    }
}

/// Tricks a partnership expects to take in its trump suit, rounded, or none
/// where the table has no entry (a 10-card fit with 11 HCP, say)
#[must_use]
pub fn expected_tricks(trumps: u8, hcp: u8) -> Option<u8> {
    let row = usize::from(trumps.clamp(6, 11) - 6);
    round(TRICKS[row][tricks_column(hcp)]?)
}

/// Tricks we take defending their 8-card fit: rows by our trumps (3 or
/// fewer, 4, 5+), columns by our combined HCP (16-18, 19-21, 22-24)
const DEFENCE: [[f32; 3]; 3] = [[7.3, 8.5, 9.5], [6.8, 8.0, 9.1], [6.2, 7.3, 8.2]];

/// Tricks we expect to take defending their 8-card fit, rounded, or none
/// outside the table's 16-24 HCP
///
/// Note the rows: more of their trumps means fewer tricks for us in the
/// table, since our length is shortness elsewhere.  TODO: use it for the
/// penalty pass and correcting away from a double, and let vulnerability
/// move it (5+ trumps vulnerable, 6+ not, perhaps).
#[must_use]
pub fn defensive_tricks(trumps: u8, hcp: u8) -> Option<u8> {
    let column = match hcp {
        16..=18 => 0,
        19..=21 => 1,
        22..=24 => 2,
        _ => return None,
    };
    let row = usize::from(trumps.clamp(3, 5) - 3);
    round(DEFENCE[row][column])
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tricks are 0-13")]
fn round(tricks: f32) -> Option<u8> {
    Some(tricks.round() as u8)
}

/// How many strength bands above 16-18 the partnership is: 16-18 is 0,
/// 19-21 is 1, 22-24 is 2, 25+ is 3, and below 16 none (don't compete)
#[must_use]
pub const fn band(hcp: u8) -> Option<u8> {
    match hcp {
        0..=15 => None,
        16..=18 => Some(0),
        19..=21 => Some(1),
        22..=24 => Some(2),
        _ => Some(3),
    }
}

/// The highest level to compete to in our fit, from the trumps and combined
/// HCP we expect, at equal vulnerability; none below 16 between us
#[must_use]
pub fn compete_level(trumps: u8, hcp: u8) -> Option<u8> {
    let steps = band(hcp)?;
    let level = 2 + i16::from(trumps.min(10)) - 8 + i16::from(steps);
    u8::try_from(level.max(0)).ok()
}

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
    [Who::Partner, Who::Lho, Who::Rho].map(|who| view.ranges(who).map_or((0, MAX_HCP), |(hcp, _)| hcp))
}

/// The ranges of length in a suit of partner and the opponents, as shown
fn length_ranges(view: &AuctionView<'_>, suit: Suit) -> [(u8, u8); 3] {
    let index = Suit::ASC.iter().position(|s| *s == suit).expect("every suit");
    [Who::Partner, Who::Lho, Who::Rho].map(|who| view.ranges(who).map_or((0, 13), |(_, lengths)| lengths[index]))
}

/// The HCP partner probably holds, opposite this many of mine
#[must_use]
pub fn partner_hcp(view: &AuctionView<'_>, mine: u8) -> u8 {
    let [partner, lho, rho] = hcp_ranges(view);
    share(40, mine, partner, [lho, rho])
}

/// The cards partner probably holds in a suit, opposite this many of mine
#[must_use]
pub fn partner_length(view: &AuctionView<'_>, suit: Suit, mine: u8) -> u8 {
    let [partner, lho, rho] = length_ranges(view, suit);
    share(13, mine, partner, [lho, rho])
}

/// The hands that would compete with this call in this suit: the trumps
/// (mine, plus what partner has shown) and the combined HCP we expect
/// (mine plus partner's probable) reach its level
///
/// Exact over this hand's states: one HCP range per length held (8+ as 8).
#[must_use]
pub fn competes(view: &AuctionView<'_>, suit: Suit, call: Call) -> Pred {
    let Call::Bid(bid) = call else { return never() };
    let level = bid.level.get();
    let [partner, lho, rho] = hcp_ranges(view);
    let lengths = length_ranges(view, suit);
    let reaches = |length: u8, points: u8| {
        let trumps = length + lengths[0].0;
        let combined = points + share(40, points, partner, [lho, rho]);
        compete_level(trumps, combined).is_some_and(|most| most >= level)
    };

    // Lengths are known in bands up to 8+, which counts as eight.
    let mut ways = Vec::new();
    for length in 0..=8 {
        let exactly = match length {
            0 => not(at_least(suit, 1)),
            8 => at_least(suit, 8),
            _ => all(vec![at_least(suit, length), not(at_least(suit, length + 1))]),
        };
        for (low, high) in runs((0..=MAX_HCP).filter(|points| reaches(length, *points))) {
            ways.push(all(vec![exactly.clone(), hcp(low..=high)]));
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
    fn the_tricks_table_rounds() {
        assert_eq!(expected_tricks(8, 17), Some(7)); // 7.1
        assert_eq!(expected_tricks(8, 20), Some(8)); // 8.3
        assert_eq!(expected_tricks(9, 23), Some(10)); // 10.1
        assert_eq!(expected_tricks(5, 26), Some(7)); // 7.2, the ≤6 row
        assert_eq!(expected_tricks(10, 5), None); // rare
        assert_eq!(expected_tricks(12, 17), Some(9)); // 9.3, the 11+ row
        assert_eq!(defensive_tricks(2, 17), Some(7));
        assert_eq!(defensive_tricks(5, 20), Some(7));
        assert_eq!(defensive_tricks(4, 30), None);
    }

    #[test]
    fn compete_one_level_above_the_tricks_we_make() {
        assert_eq!(compete_level(8, 17), Some(2));
        assert_eq!(compete_level(9, 17), Some(3));
        assert_eq!(compete_level(8, 20), Some(3));
        assert_eq!(compete_level(7, 17), Some(1));
        assert_eq!(compete_level(11, 17), Some(4)); // trumps count up to 10
        assert_eq!(compete_level(9, 15), None); // never below 16-18
        // Where the table has an entry, that's one above what we make, but
        // for 10 trumps and 22-24, which the table makes 10 (one below LoTT).
        for trumps in 7..=10 {
            for hcp in [17, 20, 23] {
                let made = expected_tricks(trumps, hcp).expect("in the table") - 6;
                let compete = compete_level(trumps, hcp).expect("16+");
                if (trumps, hcp) == (10, 23) {
                    assert_eq!(compete, made + 2);
                } else {
                    assert_eq!(compete, made + 1, "{trumps} trumps, {hcp} HCP");
                }
            }
        }
    }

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
