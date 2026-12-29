//! Leo's standard system: the agreements so far, as a recipe of blocks.
//!
//! Which blocks, in what order (the order discriminators are tried in), and
//! the margins that are Leo's own.  The blocks themselves live in
//! [`blocks`](crate::blocks), so another system can take the same ones, or
//! swap some: natural weak twos for the multi, say.  Each block's numbers
//! are its parameters (`Params`, or the constructive blocks' shared
//! [`Bands`]), whose defaults are Leo's.

use crate::blocks::competitive::{first_answers, overcalls, part_scores};
use crate::blocks::constructive::{
    development, escapes, invites, jumps, major_games, major_responses, minor_responses, notrump_games, openings, passed_hand, responses, strong_two_clubs,
    two_over_one,
};
use crate::blocks::constructive::strength::Bands;
use crate::blocks::notrump::{continuations, stayman_transfers};
use crate::blocks::{games, passes, preempts, slam, weak_twos};
use crate::system::author::Authored;
use crate::system::goal::Margin;

/// The whole system: every generic node, and every discriminator
#[must_use]
pub fn authored() -> Authored {
    // Leo's numbers: every block's defaults.
    let bands = Bands::default();
    let notrump = continuations::Params::default();
    let weak = weak_twos::openings::Params::default();

    let leo = Authored {
        // Responder may pass one of a suit with 0-5: an opener of up to 21 can't hold 27.
        margin: games::margin(Margin::default().wider_for_passing(responses::first_response_to_one_of_a_suit(), 2)),
        ..Authored::default()
    }
    // First, so its discriminator puts every bid before a plain pass.
    .with(passes::package())
    .with(openings::package(&openings::Params::default()))
    .with(responses::package(&bands))
    .with(major_responses::package(&bands))
    .with(minor_responses::package(&bands))
    .with(major_games::package(&bands))
    .with(notrump_games::package(&bands))
    .with(two_over_one::package(&bands))
    .with(development::package())
    .with(passed_hand::package(&bands))
    .with(strong_two_clubs::package())
    .with(continuations::package(&notrump))
    .with(weak_twos::responses::package(&weak))
    .with(preempts::package())
    .with(jumps::package(&bands))
    .with(invites::package())
    .with(overcalls::package(&overcalls::Params::default()))
    .with(first_answers::package(&first_answers::Params::default()))
    .with(part_scores::package())
    .with(crate::blocks::competitive::dont::package())
    .with(slam::package())
    .with(escapes::package())
    .with(weak_twos::openings::multi(&weak))
    .with(stayman_transfers::after(&continuations::stayman(&notrump)));

    // The generic games end every line, below every other bid.
    let games = games::package(&leo);
    leo.with(games)
}
