//! What the test binaries share: the universe and Leo's system, compiled and
//! checked once per binary, and the helpers reading it.
//!
//! Compiling takes most of a test's time, so a helper never compiles: it
//! reads [`CONTEXT`].  A test changing the system builds its own.

#![allow(dead_code)]

use bridge_bidding::abstractions::state::{HandState, Universe};
use bridge_bidding::prove::Context;
use bridge_bidding::system::author::Authored;
use bridge_bidding::system::calls;
use bridge_bidding::system::compile::Compiled;
use bridge_bidding::systems::leo_standard as mine;
use std::sync::LazyLock;

/// Every hand state
pub static UNIVERSE: LazyLock<Universe> = LazyLock::new(Universe::new);

/// Leo's system as authored
pub static MINE: LazyLock<Authored> = LazyLock::new(mine::authored);

/// Leo's system compiled and checked
pub static CONTEXT: LazyLock<Context<'static>> = LazyLock::new(|| Context::cached("leo_standard", &MINE, &UNIVERSE));

/// Leo's system compiled
pub fn compiled() -> &'static Compiled {
    &CONTEXT.compiled
}

/// The call Leo's system makes with this hand (PBN, spades first) after this auction
pub fn choose(auction: &str, hand: &str) -> String {
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    compiled().system.choose(&calls(auction), &state).unwrap().call.to_string()
}

/// The node naming the call Leo's system makes with this hand after this auction
pub fn chosen_node(auction: &str, hand: &str) -> String {
    let state = HandState::of(hand.parse().unwrap()).unwrap();
    compiled().system.choose(&calls(auction), &state).unwrap().origin.clone().unwrap_or_default()
}

/// Whether Leo's system has rules after this auction
pub fn has_rules(auction: &str) -> bool {
    compiled().system.positions.iter().any(|position| position.auction == calls(auction))
}

#[allow(unused_imports)]
pub use bridge_bidding::prove::fits::check_unacceptable_in;
#[allow(unused_imports)]
pub use bridge_bidding::prove::goals::check_goals_in;
#[allow(unused_imports)]
pub use bridge_bidding::prove::{
    assert_proves_in, check_artificial_in, check_forcing_in, check_pass_or_correct_in, falls_back_to_pass_in,
};
