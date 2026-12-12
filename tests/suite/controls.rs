//! The controls layer: each suit's ace and king, controls (A=2, K=1), and
//! first- and second-round control.

use bridge_bidding::abstractions::state::{HandState, Layer, SuitControl, Universe};
use contract_bridge::{Hand, Suit};

fn state(hand: &str) -> HandState {
    HandState::of(hand.parse::<Hand>().unwrap()).unwrap()
}

#[test]
fn a_hand_counts_its_controls() {
    assert_eq!(state("AK32.K432.Q432.2").control_count(), Some(4));
    assert_eq!(state("QJ765.QJ2.QJ2.Q2").control_count(), Some(0));
    assert_eq!(state("AKQ2.AK3.AQ2.KJ2").control_count(), Some(9));
    // Forgotten in the base and in the key-card layers.
    assert_eq!(state("AK32.K432.Q432.2").base().control_count(), None);
    assert_eq!(state("AK32.K432.Q432.2").in_layer(Layer::KeyCards(Suit::Spades)).control_count(), None);
}

#[test]
fn first_and_second_round_control() {
    let hand = state("AK32.K432.Q432.2"); // spades ace, hearts king, a club singleton
    assert_eq!(hand.suit_control(Suit::Spades), Some(SuitControl::First));
    assert_eq!(hand.suit_control(Suit::Hearts), Some(SuitControl::Second));
    assert_eq!(hand.suit_control(Suit::Diamonds), Some(SuitControl::None));
    assert_eq!(hand.suit_control(Suit::Clubs), Some(SuitControl::Second));
    let void = state("AK3.K5432.Q5432."); // a club void: first round
    assert_eq!(void.suit_control(Suit::Clubs), Some(SuitControl::First));
}

#[test]
fn the_layer_refines_the_base_exactly() {
    let base = Universe::new();
    let controls = base.layer(Layer::Controls);
    assert_eq!(controls.layer_of(), Layer::Controls);
    assert!(controls.len() > base.len());
    for hand in ["AK32.K432.Q432.2", "QJ765.QJ2.QJ2.Q2", "AKQ2.AK3.AQ2.KJ2", "AK3.K5432.Q5432."] {
        let state = state(hand);
        let index = controls.index(&state).expect("every hand has a controls state");
        assert_eq!(controls.state(index).control_count(), state.control_count());
    }
    // Lifting everything and projecting it back gives everything.
    assert_eq!(base.project(&base.lift(&base.all(), Layer::Controls), Layer::Controls), base.all());
}

#[test]
fn the_deal_holds_each_ace_and_king_once() {
    let base = Universe::new();
    let layer = base.layer(Layer::Controls);
    // One seat holds the spade ace: no other does.
    let spade_ace = layer.set_where(|state| state.controls().is_some_and(|c| c.ace(Suit::Spades)));
    let mut knowledge = [spade_ace.clone(), layer.all(), layer.all(), layer.all()];
    layer.within_deal(&mut knowledge);
    assert!(!knowledge[1].intersects(&spade_ace));
}
