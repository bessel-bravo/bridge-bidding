//! Opener after responder's jumps and limit raises: narrow ranges and
//! well-defined hands, so opener places the contract at once.
//!
//! - Pre-emptive major (5-7, 6+): 4M with two-card support and 19+ (game is
//!   then 24+), 3NT with 19+ and less; else pass.
//! - Minor jump raise (6-10, 5+ support): 3NT with 18+; else pass.
//! - Invitational jump (11-12, 6+): with 13+, 4 of a major opener holds six
//!   of, else 3NT; with 12, pass.
//! - Jump raise of a major (6-10, 4+ support): 4M with 15+.
//! - Splinter (10-12, 4+ support): 4M, which shape makes good from 22.

use super::major_games::after;
use crate::abstractions::knowledge::fit;
use crate::abstractions::vocabulary::{at_least, hcp};
use crate::constraint::{all, always};
use crate::system::author::{Discriminator, FixedNode, GenericNode, SUIT, SuitRole, SuitedNode};
use crate::system::goal::Goal;
use crate::system::view::Role;
use contract_bridge::Strain;

const MAJOR: Goal = Goal::MajorGame;
const NOTRUMP: Goal = Goal::NotrumpGame;

/// Over the pre-emptive major: 4M with a fit and 19+
#[must_use]
pub fn preempt_game() -> SuitedNode {
    GenericNode::new("pre-empt: game in the fit")
        .notes("19+ HCP with two or more of partner's major.")
        .available(after(Role::Opener, &["pre-emptive major"]))
        .for_each_suit(SuitRole::PartnerLast)
        .bid(4, SUIT)
        .when(|suit| all(vec![hcp(19..), fit(suit)]))
        .to_play(MAJOR)
}

/// Over the pre-emptive major: 3NT with 19+ and no fit
#[must_use]
pub fn preempt_notrump() -> FixedNode {
    GenericNode::new("pre-empt: 3NT")
        .notes("19+ HCP without two of partner's major.")
        .available(after(Role::Opener, &["pre-emptive major"]))
        .bid(3, Strain::Notrump)
        .when(hcp(19..))
        .to_play(NOTRUMP)
}

/// Over the minor jump raise: 3NT with 18+
#[must_use]
pub fn minor_raise_notrump() -> FixedNode {
    GenericNode::new("minor jump raise: 3NT")
        .notes("18+ HCP: 24+ opposite 6-10.")
        .available(after(Role::Opener, &["minor jump raise"]))
        .bid(3, Strain::Notrump)
        .when(hcp(18..))
        .to_play(NOTRUMP)
}

/// Over the invitational jump: 4 of my major with six, 13+
#[must_use]
pub fn invitational_jump_major() -> SuitedNode {
    GenericNode::new("invitational jump: 4M")
        .notes("13+ HCP with six cards in my major.")
        .available(after(Role::Opener, &["invitational jump"]))
        .for_each_suit(SuitRole::Own)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| all(vec![hcp(13..), at_least(suit, 6)]))
        .accepts(MAJOR)
}

/// Over the invitational jump into a major: game in partner's major with a fit
#[must_use]
pub fn invitational_jump_raise() -> SuitedNode {
    GenericNode::new("invitational jump: raise")
        .notes("13+ HCP with a fit in partner's major.")
        .available(after(Role::Opener, &["invitational jump"]))
        .for_each_suit(SuitRole::PartnerLast)
        .within(SuitRole::Major)
        .bid(4, SUIT)
        .when(|suit| all(vec![hcp(13..), fit(suit)]))
        .accepts(MAJOR)
}

/// Over the invitational jump: 3NT with 13+
#[must_use]
pub fn invitational_jump_notrump() -> FixedNode {
    GenericNode::new("invitational jump: 3NT")
        .notes("13+ HCP: 24+ opposite 11-12.")
        .available(after(Role::Opener, &["invitational jump"]))
        .bid(3, Strain::Notrump)
        .when(hcp(13..))
        .accepts(NOTRUMP)
}

/// Over the jump raise of a major: 4M with 15+
#[must_use]
pub fn jump_raise_game() -> SuitedNode {
    GenericNode::new("jump raise: game")
        .notes("15+ HCP: game is open opposite 6-10 with a fit.")
        .available(after(Role::Opener, &["jump raise"]))
        .for_each_suit(SuitRole::Own)
        .bid(4, SUIT)
        .when(|_| hcp(15..))
        .accepts(MAJOR)
}

/// Over the splinter: 4M
#[must_use]
pub fn splinter_game() -> SuitedNode {
    GenericNode::new("splinter: game")
        .notes("Game in the fit: the shortness makes 22+ enough. Slam tries are to come.")
        .available(after(Role::Opener, &["splinter"]))
        .for_each_suit(SuitRole::Own)
        .bid(4, SUIT)
        .when(|_| always())
        .to_play(MAJOR)
}

/// Every node in these lines
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    vec![
        preempt_game().into(),
        preempt_notrump().into(),
        minor_raise_notrump().into(),
        invitational_jump_major().into(),
        invitational_jump_raise().into(),
        invitational_jump_notrump().into(),
        jump_raise_game().into(),
        splinter_game().into(),
    ]
}

/// The choices between these nodes
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::prefer("pre-empt: the fit before 3NT", &["pre-empt: game in the fit"], &["pre-empt: 3NT"]),
        Discriminator::in_order(&["invitational jump: raise", "invitational jump: 4M", "invitational jump: 3NT"])
            .named("invitational jump: partner's major, then mine, then 3NT"),
    ]
}

