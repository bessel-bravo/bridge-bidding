//! Leo's standard system: the agreements so far, as a recipe of blocks.
//!
//! Which blocks, in what order (the order discriminators are tried in), and
//! the margins that are Leo's own.  The blocks themselves live in
//! [`blocks`](crate::blocks), so another system can take the same ones, or
//! swap some: natural weak twos for the multi, say.  TODO: Leo's numbers
//! (the notrump ranges, the overcall and double minimums) are still written
//! in the blocks; they're to become each block's parameters.

use crate::blocks::competitive::{first_answers, overcalls, part_scores};
use crate::blocks::constructive::{
    jumps, major_games, major_responses, minor_responses, notrump_games, openings, responses, two_over_one,
};
use crate::blocks::notrump::{continuations, stayman_transfers};
use crate::blocks::{games, weak_twos};
use crate::system::author::Authored;
use crate::system::goal::Margin;

/// The whole system: every generic node, and every discriminator
#[must_use]
pub fn authored() -> Authored {
    let leo = Authored {
        // Responder may pass one of a suit with 0-5: an opener of up to 21 can't hold 27.
        margin: games::margin(Margin::default().wider_for_passing(responses::first_response_to_one_of_a_suit(), 2)),
        ..Authored::default()
    }
    .with(openings::package())
    .with(responses::package())
    .with(major_responses::package())
    .with(minor_responses::package())
    .with(major_games::package())
    .with(notrump_games::package())
    .with(two_over_one::package())
    .with(continuations::package())
    .with(weak_twos::responses::package())
    .with(jumps::package())
    .with(overcalls::package())
    .with(first_answers::package())
    .with(part_scores::package())
    .with(weak_twos::openings::multi())
    .with(stayman_transfers::after(&continuations::stayman()));

    // The generic games end every line, below every other bid.
    let games = games::package(&leo);
    leo.with(games)
}
