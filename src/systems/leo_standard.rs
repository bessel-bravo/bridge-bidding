//! Leo's standard system: the agreements so far.
//!
//! Each module holds generic nodes and the discriminators between them, as
//! plain functions, so another system can reuse any of them.

pub mod competition;
pub mod games;
pub mod jumps;
pub mod major_games;
pub mod major_responses;
pub mod minor_responses;
pub mod notrump_games;
pub mod notrump_responses;
pub mod opening;
pub mod overcalls;
pub mod part_scores;
pub mod passed_hand;
pub mod responses;
pub mod strength;
pub mod two_over_one;
pub mod weak_two_responses;

use super::conventions::{notrump, weak_twos};
use crate::system::adjust::Adjustments;
use crate::system::author::Authored;
use crate::system::goal::Margin;

/// The whole system: every generic node, and every discriminator
///
/// Conventions come as packages (`with`), so they swap: natural weak twos
/// for the multi, say.  TODO: Leo's own modules could be packages too, and
/// finer: a system can't yet take the raises from `major_responses` without
/// the splinters, except by listing nodes by hand.
#[must_use]
pub fn authored() -> Authored {
    let mut nodes = opening::nodes();
    nodes.extend(responses::nodes());
    nodes.extend(major_responses::nodes());
    nodes.extend(minor_responses::nodes());
    nodes.extend(major_games::nodes());
    nodes.extend(notrump_games::nodes());
    nodes.extend(two_over_one::nodes());
    nodes.extend(notrump_responses::nodes());
    nodes.extend(weak_two_responses::nodes());
    nodes.extend(jumps::nodes());
    nodes.extend(overcalls::nodes());
    nodes.extend(competition::nodes());
    nodes.extend(part_scores::nodes());
    nodes.extend(passed_hand::nodes());

    let mut discriminators = opening::discriminators();
    discriminators.extend(responses::discriminators());
    discriminators.extend(major_games::discriminators());
    discriminators.extend(notrump_games::discriminators());
    discriminators.extend(two_over_one::discriminators());
    discriminators.extend(notrump_responses::discriminators());
    discriminators.extend(weak_two_responses::discriminators());
    discriminators.extend(jumps::discriminators());
    discriminators.extend(overcalls::discriminators());
    discriminators.extend(competition::discriminators());
    discriminators.extend(part_scores::discriminators());
    discriminators.extend(passed_hand::discriminators());

    let mut authored = Authored {
        nodes,
        discriminators,
        // Responder may pass one of a suit with 0-5: an opener of up to 21 can't hold 27.
        margin: games::margin(Margin::default().wider_for_passing(responses::first_response_to_one_of_a_suit(), 2)),
        adjustments: Adjustments {
            situations: overcalls::adjustments(),
            ..Adjustments::default()
        },
    }
    .with(weak_twos::multi())
    .with(notrump::after(&notrump_responses::stayman()));

    // The generic games end every line, below every other bid.
    authored.nodes.extend(games::nodes());
    let contested: Vec<String> =
        authored.nodes.iter().filter(|node| node.is_contested()).map(|node| node.name.clone()).collect();
    let contested: Vec<&str> = contested.iter().map(String::as_str).collect();
    authored.discriminators.extend(games::discriminators(&contested));
    authored
}

