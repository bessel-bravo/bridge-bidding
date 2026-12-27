//! Difference points: what partner probably holds, from what every seat has
//! shown (agreed 2026-12-17).
//!
//! Each seat's **d** is how far its shown total points sit from an even
//! share of the deck (10), read from its shown range [min, max]:
//! d = (min + max + c) / 3 - 10, where c is whichever of min and max is
//! closer to 10.  A bid or double whose range is wider than 14 (1♦ P 1♥,
//! 1♦ X) counts as min to min + 10; a pass is always read as shown (strong
//! hands shouldn't pass, so its maximum is real), except the pass of an
//! opening by the seat that could overcall, which reads as at most 11
//! ([`DECLINED_MAX`], 2026-12-22) though it shows up to 17.  A seat that hasn't had a turn has d = 0; a pass has had one
//! (a pass of 0-11 gives -2.67).
//!
//! My own d is exact and private: d_me = my TP - 10.  What's left for
//! partner, the **residual**, is shared with the opponents who haven't had a
//! turn: resid = -(d_me + d_lho + d_rho) / (unbid opponents + 1).  Then
//! **d\*** = half the residual and half partner's own d once partner has had a
//! turn, else the residual alone; partner's expected TP is 10 + d*.
//!
//! d* is linear in d_me: d* = base - slope × d_me.  Thresholds compare
//! positions at the same reference d_me as their stage's index hand
//! ([`Index`]), and move one for one against d* there ([`threshold_shift`]).

use super::view::{AuctionView, Stage, Who};
use contract_bridge::Suit;

/// The share of the deck each seat holds on average
pub const EVEN: f32 = 10.0;

/// The widest range read as shown: wider is wide or unbounded (6+ over 1♦,
/// a takeout double, a pass that strong hands make where nothing is
/// written) and counts as min to min + [`WIDE_AS`].  14, so the index hand's
/// 0-14 pass reads as shown.
pub const WIDEST: u8 = 14;

/// What a wide range counts as above its minimum
pub const WIDE_AS: u8 = 10;

/// What a seat that passed the opening on its right, and has only passed
/// since, counts as at most: 11, though it shows up to 17 (overcalls and
/// takeout doubles go to 17), since most of those hands are weak
pub const DECLINED_MAX: u8 = 11;

/// The most a pass may show and still read as declining to overcall: 17,
/// the top of the overcalls and takeout doubles
pub const DECLINED_FROM: u8 = 17;

/// For each seat in [`Who`] order from `me` (the seat calling at index `me`
/// mod 4 in `auction`): whether it declined to overcall, passing the
/// opening on its right and nothing but passing since
#[must_use]
pub fn declined_overcalls(auction: &[contract_bridge::auction::Call], me: usize) -> [bool; 4] {
    use contract_bridge::auction::Call;
    let opening = auction.iter().position(|call| *call != Call::Pass);
    core::array::from_fn(|offset| {
        let Some(opening) = opening else { return false };
        let seat = (me + offset) % 4;
        seat == (opening + 1) % 4
            && opening + 1 < auction.len()
            && auction.iter().enumerate().filter(|(index, _)| index % 4 == seat).all(|(_, call)| *call == Call::Pass)
    })
}

/// A seat's d from its shown total points range, after a bid or double
#[must_use]
pub fn d_of(range: (u8, u8)) -> f32 {
    d_read(range, true)
}

/// A seat's d: `cap` for a bid or double, whose wide range counts as min to
/// min + [`WIDE_AS`]; a pass's range is read as shown
#[must_use]
pub fn d_read((min, max): (u8, u8), cap: bool) -> f32 {
    let max = if cap && max.saturating_sub(min) > WIDEST { min + WIDE_AS } else { max };
    let (low, high) = (f32::from(min), f32::from(max));
    let closer = if (low - EVEN).abs() <= (high - EVEN).abs() { low } else { high };
    (low + high + closer) / 3.0 - EVEN
}

/// Each seat's shown range (by [`Who`] order: me, LHO, partner, RHO; `None`
/// where the seat hasn't had a turn) and what follows from them
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DStar {
    /// Shown TP ranges, by [`Who`] order; mine is ignored (d_me is private)
    pub ranges: [Option<(u8, u8)>; 4],
    /// Whether each seat's latest call was a pass (read as shown, uncapped)
    pub passed: [bool; 4],
    /// Whether each seat declined to overcall ([`declined_overcalls`]): read
    /// as at most [`DECLINED_MAX`]
    pub declined: [bool; 4],
}

/// Who order, as [`DStar::ranges`] holds the seats
pub const SEATS: [Who; 4] = [Who::Me, Who::Lho, Who::Partner, Who::Rho];

impl DStar {
    /// From each seat's shown range, `None` for a seat yet to call
    #[must_use]
    pub const fn new(ranges: [Option<(u8, u8)>; 4]) -> Self {
        Self { ranges, passed: [false; 4], declined: [false; 4] }
    }

    /// Marks which seats' latest call was a pass (their ranges read as shown)
    #[must_use]
    pub const fn with_passes(mut self, passed: [bool; 4]) -> Self {
        self.passed = passed;
        self
    }

    /// Marks which seats declined to overcall (read as at most [`DECLINED_MAX`])
    #[must_use]
    pub const fn with_declined(mut self, declined: [bool; 4]) -> Self {
        self.declined = declined;
        self
    }

    /// From what the auction has shown
    #[must_use]
    pub fn of(view: &AuctionView<'_>) -> Self {
        Self {
            passed: SEATS.map(|who| view.latest_call(who) == Some(contract_bridge::auction::Call::Pass)),
            declined: declined_overcalls(view.auction(), view.auction().len()),
            ..Self::new(SEATS.map(|who| if view.has_called(who) { Some(view.ranges(who).map_or((0, 0), |(points, _)| points)) } else { None }))
        }
    }

    /// Whether a seat's pass reads as declining to overcall: it passed the
    /// opening on its right, and its shown range stops at [`DECLINED_FROM`]
    /// (a pass of the multi shows anything, waiting, so it reads as shown)
    #[must_use]
    pub fn reads_declined(&self, who: Who) -> bool {
        let at = index(who);
        self.declined[at] && self.ranges[at].is_some_and(|(_, high)| high <= DECLINED_FROM)
    }

    /// A seat's d: 0 before its first turn
    #[must_use]
    pub fn d(&self, who: Who) -> f32 {
        let at = index(who);
        self.ranges[at].map_or(0.0, |(low, high)| {
            if self.reads_declined(who) { d_read((low, high.min(DECLINED_MAX).max(low)), false) } else { d_read((low, high), !self.passed[at]) }
        })
    }

    /// Whether partner has had a turn (bid or pass)
    #[must_use]
    pub const fn partner_turned(&self) -> bool {
        self.ranges[2].is_some()
    }

    /// The opponents who haven't had a turn yet
    #[must_use]
    pub fn unbid_opps(&self) -> u8 {
        u8::from(self.ranges[1].is_none()) + u8::from(self.ranges[3].is_none())
    }

    /// Partner's residual estimate, opposite my d
    #[must_use]
    pub fn resid(&self, d_me: f32) -> f32 {
        -(d_me + self.d(Who::Lho) + self.d(Who::Rho)) / f32::from(self.unbid_opps() + 1)
    }

    /// d*, opposite my d: partner's expected TP less 10
    #[must_use]
    pub fn value(&self, d_me: f32) -> f32 {
        if self.partner_turned() { 0.5 * self.resid(d_me) + 0.5 * self.d(Who::Partner) } else { self.resid(d_me) }
    }

    /// How much d* falls for each point of mine
    #[must_use]
    pub fn slope(&self) -> f32 {
        self.value(0.0) - self.value(1.0)
    }
}

const fn index(who: Who) -> usize {
    match who {
        Who::Me => 0,
        Who::Lho => 1,
        Who::Partner => 2,
        Who::Rho => 3,
    }
}

/// A stage's index hand: the auction its nodes' strengths are stated over,
/// the reference d_me, and d* there (from the compiled system; see the
/// `dstar` command and the test that keeps it current)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Index {
    /// The stage
    pub stage: Stage,
    /// The index auction, as calls written with spaces
    pub auction: &'static str,
    /// The index hand's d_me: 0 (10 TP), or 2 for the 12 TP opener
    pub d_me: f32,
    /// d* there, at that d_me
    pub value: f32,
}

/// The index hands: overcalling (1♦ ?), competitive support (1♦ (1♥) ?)
/// and opener's rebid (1♦ (1♥) P (P) ?), with d* as the compiled system
/// shows there
pub const INDEXES: [Index; 3] = [
    Index { stage: Stage::Overcalling, auction: "1D", d_me: 0.0, value: OVERCALL_INDEX },
    Index { stage: Stage::CompetitiveSupport, auction: "1D 1H", d_me: 0.0, value: SUPPORT_INDEX },
    Index { stage: Stage::Reopening, auction: "1D 1H P P", d_me: 2.0, value: REOPENING_INDEX },
];

/// d* at the overcalling index, 1♦ ?
pub const OVERCALL_INDEX: f32 = -2.5;
/// d* at the competitive support index, 1♦ (1♥) ?: the compiled overcall
/// shows 8-17 (d +1), not the 11-17 (+3) of the design notes' 1.75
pub const SUPPORT_INDEX: f32 = 2.25;
/// d* at the opener's rebid index, 1♦ (1♥) P (P) ?, for a 12 TP opener:
/// compiled, the overcall shows 8-17 (+1, not 11-17's +3), partner's pass
/// 0-11 and RHO's 0-15 (0, not 0-14's -0.67), so -2.83 rather than the
/// design notes' -3.5
pub const REOPENING_INDEX: f32 = -2.83;

/// The advancer's own index (agreed 2026-12-18): competitive support
/// opposite an overcall, 1♦ (1♥) P ?, so the advancer's raises and new
/// suits cost what they're written at there, not 3 more than the responder's
pub const ADVANCER: Index = Index { stage: Stage::CompetitiveSupport, auction: "1D 1H P", d_me: 0.0, value: ADVANCER_INDEX };

/// d* at the advancer's index, 1♦ (1♥) P ?: opener 12-21 (+5), the
/// overcall 8-17 (+1), responder's pass 0-11 (-2.67)
pub const ADVANCER_INDEX: f32 = -0.67;

/// The index hand for a stage, if d* prices it; the advancer has its own
#[must_use]
pub fn index_for(stage: Stage, advancer: bool) -> Option<&'static Index> {
    if advancer && stage == Stage::CompetitiveSupport {
        return Some(&ADVANCER);
    }
    INDEXES.iter().find(|index| index.stage == stage)
}

/// Whether the seat about to call is the advancer: the other side called
/// first, and partner made our side's first call
#[must_use]
pub fn advancing(auction: &[contract_bridge::auction::Call]) -> bool {
    let actor = auction.len() % 4;
    let mut calls = auction.iter().enumerate().filter(|(_, call)| **call != contract_bridge::auction::Call::Pass).map(|(index, _)| index % 4);
    let Some(first) = calls.next() else { return false };
    if first == actor || first == (actor + 2) % 4 {
        return false;
    }
    core::iter::once(first).chain(calls).find(|seat| *seat == actor || *seat == (actor + 2) % 4) == Some((actor + 2) % 4)
}

/// Δd*: how far d* here sits from its index hand's, both at the index's
/// reference d_me (so my own hand doesn't enter it); requirements move by
/// minus this, rounded
#[must_use]
pub fn delta(dstar: &DStar, index: &Index) -> f32 {
    dstar.value(index.d_me) - index.value
}

/// How far a requirement moves here against its stage's index hand: minus
/// the change in d* at the index's reference d_me, rounded (one for one)
#[must_use]
pub fn threshold_shift(view: &AuctionView<'_>) -> i16 {
    let Some(index) = index_for(view.stage(), view.role == super::view::Role::Advancer) else { return 0 };
    shift_against(&DStar::of(view), index)
}

/// As [`threshold_shift`], from the seats' ranges
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "a few points either way")]
pub fn shift_against(dstar: &DStar, index: &Index) -> i16 {
    (-delta(dstar, index)).round() as i16
}

/// The law of total tricks discount, non-vulnerable (TODO: vulnerability,
/// which isn't in the system yet: every seat is taken as non-vulnerable):
/// -3 to our requirements when the opponents have proven an 8-card fit
/// from their public bids, -6 for a 9-card fit.  Only for the overcaller
/// and opener's rebid.
#[must_use]
pub fn lott(view: &AuctionView<'_>) -> i16 {
    if !matches!(view.stage(), Stage::Overcalling | Stage::Reopening) {
        return 0;
    }
    lott_of(their_fit(view))
}

/// The discount for the opponents' proven fit
#[must_use]
pub const fn lott_of(fit: u8) -> i16 {
    match fit {
        0..=7 => 0,
        8 => -3,
        _ => -6,
    }
}

/// The longest fit the opponents have proven: their shown minimums added,
/// in the best suit
#[must_use]
pub fn their_fit(view: &AuctionView<'_>) -> u8 {
    let shortest = |who: Who, suit: usize| {
        if view.has_called(who) { view.ranges(who).map_or(0, |(_, lengths)| lengths[suit].0) } else { 0 }
    };
    (0..Suit::ASC.len()).map(|suit| shortest(Who::Lho, suit) + shortest(Who::Rho, suit)).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn d_reads_the_range_and_the_end_nearer_ten() {
        assert!(close(d_of((12, 21)), 5.0));
        assert!(close(d_of((0, 11)), -2.67));
        assert!(close(d_of((11, 17)), 3.0));
        assert!(close(d_of((0, 14)), -0.67));
        // Unbounded: 6+ reads as 6-16.
        assert!(close(d_of((6, 37)), d_of((6, 16))));
    }

    #[test]
    fn the_three_index_hands() {
        // 1♦ ?: opener 12-21 on the right, partner and LHO yet to call.
        let overcall = DStar::new([None, None, None, Some((12, 21))]);
        assert!(close(overcall.value(0.0), -2.5));
        // 1♦ (1♥) ?: partner opened, RHO overcalled 11-17, LHO yet to call.
        let support = DStar::new([None, None, Some((12, 21)), Some((11, 17))]);
        assert_eq!(support.unbid_opps(), 1);
        assert!(close(support.value(0.0), 1.75));
        assert!(close(support.slope(), 0.25));
        // 1♦ (1♥) P (P) ?, a 12 TP opener: partner passed 0-11, the
        // overcaller 11-17, RHO passed 0-14.
        let rebid = DStar::new([None, Some((11, 17)), Some((0, 11)), Some((0, 14))]);
        assert!(close(rebid.value(2.0), -3.5));
    }

    #[test]
    fn declining_to_overcall_reads_as_at_most_eleven() {
        use contract_bridge::auction::Call;
        let calls = |text: &str| text.split(' ').map(|call| call.parse::<Call>().expect("a call")).collect::<Vec<_>>();
        // 1♦ P 1♥ ?: partner (seat 1) passed the opening on its right.
        assert_eq!(declined_overcalls(&calls("1D P 1H"), 3), [false, false, true, false]);
        // 1♦ 1♥ P ?: responder's pass isn't declining an overcall.
        assert_eq!(declined_overcalls(&calls("1D 1H P"), 3), [false; 4]);
        // P 1♦ P 1♥ ?: the dealer's pass came before the opening.
        assert_eq!(declined_overcalls(&calls("P 1D P 1H"), 4), [false, false, true, false]);
        let star = DStar::new([None, Some((12, 21)), Some((0, 17)), Some((6, 16))])
            .with_passes([false, false, true, false])
            .with_declined([false, false, true, false]);
        assert!(close(star.d(Who::Partner), d_read((0, 11), false)));
        assert!(close(star.d(Who::Partner), -2.67));
    }

    #[test]
    fn the_law_discounts_their_fit() {
        assert_eq!(lott_of(7), 0);
        assert_eq!(lott_of(8), -3);
        assert_eq!(lott_of(9), -6);
    }
}
