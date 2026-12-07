//! Tricks: what a partnership expects to take, and how high to compete.
//!
//! Facts of the game, not of any system:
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

/// Rounded to the nearest whole number
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tricks are 0-13")]
pub(crate) fn round(tricks: f32) -> Option<u8> {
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
}
