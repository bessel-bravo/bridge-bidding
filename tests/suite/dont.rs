//! DONT over their suitless bids, and our defence (agreed 2026-12-29,
//! `notes/dont.md`)

use crate::common::*;

#[test]
fn the_overcalls() {
    assert_eq!(choose("1N", "AQ32.KQJ32.32.32"), "2♥"); // hearts and spades
    assert_eq!(choose("1N", "32.32.KQ32.AKJ32"), "2♣"); // clubs and a higher suit
    assert_eq!(choose("1N", "32.AKQJ32.K2.432"), "X"); // one suit, 11+
    assert_eq!(choose("1N", "KQJ432.32.32.Q32"), "2♠"); // six spades, 8-10
}

#[test]
fn the_advancer_relays_asks_or_prefers() {
    assert_eq!(choose("1N X P", "432.432.432.Q432"), "2♣"); // the relay
    assert_eq!(choose("1N X P", "A32.K32.K432.Q32"), "2NT"); // 12+: the ask
    assert_eq!(choose("1N 2C P", "Q432.Q432.Q432.2"), "2♦"); // which second suit?
    assert_eq!(choose("1N 2C P", "432.432.32.Q5432"), "P"); // clubs will do
}

#[test]
fn the_overcaller_passes_or_corrects() {
    assert_eq!(choose("1N X P 2C P", "32.AKQJ32.K2.432"), "2♥");
    assert_eq!(choose("1N X P 2C P", "32.32.K32.AKQJ32"), "P");
    assert_eq!(choose("1N 2C P 2D P", "32.32.KQ32.AKJ32"), "P"); // diamonds second
    assert_eq!(choose("1N 2C P 2D P", "32.KQ32.2.AKJ432"), "2♥"); // hearts second
}

#[test]
fn our_defence_is_the_competitive_menu() {
    assert_eq!(choose("1N 2D", "KJ32.KJ32.2.QJ32"), "X"); // takeout
    assert_eq!(choose("1N 2D", "KJ32.KQJ32.2.J32"), "2♥"); // a new suit
}
