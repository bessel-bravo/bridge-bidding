//! What a pass means (agreed 2026-12-08): every pass is named, and none is
//! a default.
//!
//! A pass is one of four kinds ([`PassKind`]):
//!
//! - **Authored**: passed on purpose where the system has nothing better
//!   yet, saying why (no defence to notrump yet, say).  The placeholders
//!   live with the blocks they wait on; this block has the generic one,
//!   **no development coded**: partner's natural bid, and nothing written
//!   after it; and over the opponents, with nothing written, their
//!   contract at 3NT or higher, our side silent after the first round, or
//!   our contract doubled.
//! - **To play**: partner's natural, non-forcing bid (or nobody has
//!   opened), and we'd rather play it than pay for the development on offer.
//! - **Too weak**: strength alone decides, and we can't afford any bid on
//!   offer: opening, a first response, a first overcall, or accepting
//!   partner's invitation (2026-12-12; these were "to play" and "can't
//!   compete").
//! - **Can't compete**: the opponents called last, and we can't afford the
//!   competing bids on offer.
//! - **Punitive**: partner doubled their contract and we defend it (the
//!   penalty passes, with the first answers).
//!
//! A pass to play or not competing declines bids on offer, so it only names
//! a pass beside other bids; where nothing is on offer, an authored pass
//! must say why.  A pass no node names is unauthored, and reported
//! (`cargo run -- passes`).

use crate::system::view::Stage;
use crate::constraint::always;
use crate::system::author::{Authored, Discriminator, FixedNode, GenericNode, PassKind};
use crate::system::available::{
    Available, contract_below, game_forced, has_acted, last_bid_artificial, last_bid_forcing, partner_bid_last,
    partner_invited, role, their_contract, they_called_last,
};
use crate::system::view::{Role, Who};

/// The pass to play
pub const TO_PLAY: &str = "to play";
/// Not competing
pub const CANT_COMPETE: &str = "can't compete";
/// Too weak for any bid on offer: to open, respond, overcall or accept
pub const TOO_WEAK: &str = "too weak";
/// Partner's natural bid, with nothing written after it
pub const NO_DEVELOPMENT: &str = "no development coded";
/// Their contract at 3NT or higher, with nothing written
pub const NO_COMPETING_HIGH: &str = "no competing at 3NT or higher yet";
/// Defending, our side silent, after the first round
pub const SILENT_DEFENDERS: &str = "silent defenders: nothing coded";
/// Our contract doubled, with nothing written
pub const NO_RESCUE: &str = "doubled: no rescue coded";

/// Partner's last bid can be played: natural, not forcing, and not below
/// game in a game-forcing auction
fn partner_bid_to_play() -> Available {
    partner_bid_last().and(!last_bid_artificial()).and(!last_bid_forcing()).and(!game_forced())
}

/// Where strength alone decides whether to bid (2026-12-12): opening,
/// a first response to partner's natural bid, accepting partner's
/// invitation, and a first overcall
fn strength_decides() -> Available {
    role(Role::Unopened)
        .or(partner_bid_to_play().and(!has_acted(Who::Me)))
        .or(partner_bid_to_play().and(partner_invited()))
        .or(they_called_last().and(role(Role::Overcaller)).and(!has_acted(Who::Me)).and(!has_acted(Who::Partner)))
}

/// Too weak for any bid on offer, where strength alone decides: not enough
/// to open, respond, overcall, or accept partner's invitation
#[must_use]
pub fn too_weak() -> FixedNode {
    GenericNode::new(TOO_WEAK)
        .notes("Can't afford any bid on offer: too weak to open, respond, overcall, or accept partner's invitation.")
        .available(strength_decides())
        .pass(PassKind::TooWeak)
        .when(always())
        .contested()
        .label()
}

/// Partner's natural, non-forcing bid: play it
#[must_use]
pub fn to_play() -> FixedNode {
    GenericNode::new(TO_PLAY)
        .notes("Partner's natural, non-forcing bid: play it rather than pay for more.")
        .available(partner_bid_to_play().and(!strength_decides()))
        .pass(PassKind::ToPlay)
        .when(always())
        .contested()
        .label()
}

/// The opponents called last: we can't afford to compete
#[must_use]
pub fn cant_compete() -> FixedNode {
    GenericNode::new(CANT_COMPETE)
        .notes("The opponents called last, and we can't afford the competing bids on offer.")
        .available(they_called_last().and(!strength_decides()))
        .pass(PassKind::CantCompete)
        .when(always())
        .contested()
        .label()
}

/// Partner's natural, non-forcing bid, and nothing written after it
///
/// TODO: development, wherever this names a pass.
#[must_use]
pub fn no_development() -> FixedNode {
    GenericNode::new(NO_DEVELOPMENT)
        .notes("Partner's natural, non-forcing bid, and nothing written after it: pass. TODO: development.")
        .available(partner_bid_to_play())
        .pass(PassKind::Authored)
        .when(always())
        .contested()
        .nothing_else()
}

/// Their contract at 3NT or higher, and nothing written: pass
///
/// TODO: competing (or sacrificing, or doubling) over their games.
#[must_use]
pub fn no_competing_high() -> FixedNode {
    GenericNode::new(NO_COMPETING_HIGH)
        .notes("Their contract at 3NT or higher, and nothing written: pass. TODO: competing over their games.")
        .available(they_called_last().and(their_contract()).and(!contract_below("3NT")))
        .pass(PassKind::Authored)
        .when(always())
        .contested()
        .nothing_else()
}

/// Defending with our side silent, their contract below 3NT, and nothing
/// written (the overcalls are over their opening): pass
///
/// TODO: coming in later, over their constructive auction.
#[must_use]
pub fn silent_defenders() -> FixedNode {
    GenericNode::new(SILENT_DEFENDERS)
        .stage(Stage::Overcalling)
        .notes("Defending, our side silent, and nothing written over their auction so far: pass. TODO: coming in later.")
        .available(
            they_called_last()
                .and(their_contract())
                .and(contract_below("3NT"))
                .and(role(Role::Overcaller).or(role(Role::Advancer)))
                .and(!has_acted(Who::Me))
                .and(!has_acted(Who::Partner)),
        )
        .pass(PassKind::Authored)
        .when(always())
        .contested()
        .nothing_else()
}

/// Our contract doubled, and nothing written: pass, and play it doubled
///
/// TODO: rescues, and redoubles.
#[must_use]
pub fn no_rescue() -> FixedNode {
    GenericNode::new(NO_RESCUE)
        .notes("They've doubled our contract, and nothing is written: pass, and play it doubled. TODO: rescues.")
        .available(they_called_last().and(!their_contract()))
        .pass(PassKind::Authored)
        .when(always())
        .contested()
        .nothing_else()
}

/// Every node here
#[must_use]
pub fn nodes() -> Vec<GenericNode> {
    let mut nodes = vec![GenericNode::from(silent_defenders())];
    nodes.extend(GenericNode::from(to_play()).per_stage(&[(Stage::Continuation, TO_PLAY), (Stage::Messy, TO_PLAY_MESSY)]));
    nodes.extend(GenericNode::from(too_weak()).per_stage(&[(Stage::Opening, TOO_WEAK), (Stage::Responding, TOO_WEAK_RESPONDING), (Stage::Overcalling, TOO_WEAK_OVERCALLING), (Stage::CompetitiveSupport, TOO_WEAK_COMPETITIVE), (Stage::Continuation, TOO_WEAK_CONTINUATION), (Stage::Messy, TOO_WEAK_MESSY)]));
    nodes.extend(GenericNode::from(cant_compete()).per_stage(&[(Stage::Reopening, CANT_COMPETE), (Stage::CompetitiveSupport, CANT_COMPETE_COMPETITIVE), (Stage::Messy, CANT_COMPETE_MESSY)]));
    nodes.extend(GenericNode::from(no_development()).per_stage(&[(Stage::Responding, NO_DEVELOPMENT), (Stage::CompetitiveSupport, NO_DEVELOPMENT_COMPETITIVE), (Stage::Continuation, NO_DEVELOPMENT_CONTINUATION), (Stage::Messy, NO_DEVELOPMENT_MESSY)]));
    nodes.extend(GenericNode::from(no_competing_high()).per_stage(&[(Stage::Overcalling, NO_COMPETING_HIGH), (Stage::Reopening, NO_COMPETING_HIGH_REOPENING), (Stage::CompetitiveSupport, NO_COMPETING_HIGH_COMPETITIVE), (Stage::Messy, NO_COMPETING_HIGH_MESSY)]));
    nodes.extend(GenericNode::from(no_rescue()).per_stage(&[(Stage::Reopening, NO_RESCUE), (Stage::CompetitiveSupport, NO_RESCUE_COMPETITIVE), (Stage::Messy, NO_RESCUE_MESSY)]));
    nodes
}

// The catch-all passes in each stage beyond their first: copies of the
// same menu, each available only in its stage (see `Stage`).
/// The node 'to play' when messy
pub const TO_PLAY_MESSY: &str = "to play (messy)";
/// The node 'too weak' when responding
pub const TOO_WEAK_RESPONDING: &str = "too weak (responding)";
/// The node 'too weak' when overcalling
pub const TOO_WEAK_OVERCALLING: &str = "too weak (overcalling)";
/// The node 'too weak' when competitive support
pub const TOO_WEAK_COMPETITIVE: &str = "too weak (competitive support)";
/// The node 'too weak' when continuation
pub const TOO_WEAK_CONTINUATION: &str = "too weak (continuation)";
/// The node 'too weak' when messy
pub const TOO_WEAK_MESSY: &str = "too weak (messy)";
/// The node 'can't compete' when competitive support
pub const CANT_COMPETE_COMPETITIVE: &str = "can't compete (competitive support)";
/// The node 'can't compete' when messy
pub const CANT_COMPETE_MESSY: &str = "can't compete (messy)";
/// The node 'no development coded' when competitive support
pub const NO_DEVELOPMENT_COMPETITIVE: &str = "no development coded (competitive support)";
/// The node 'no development coded' when continuation
pub const NO_DEVELOPMENT_CONTINUATION: &str = "no development coded (continuation)";
/// The node 'no development coded' when messy
pub const NO_DEVELOPMENT_MESSY: &str = "no development coded (messy)";
/// The node 'no competing at 3NT or higher yet' when reopening
pub const NO_COMPETING_HIGH_REOPENING: &str = "no competing at 3NT or higher yet (reopening)";
/// The node 'no competing at 3NT or higher yet' when competitive support
pub const NO_COMPETING_HIGH_COMPETITIVE: &str = "no competing at 3NT or higher yet (competitive support)";
/// The node 'no competing at 3NT or higher yet' when messy
pub const NO_COMPETING_HIGH_MESSY: &str = "no competing at 3NT or higher yet (messy)";
/// The node 'doubled: no rescue coded' when competitive support
pub const NO_RESCUE_COMPETITIVE: &str = "doubled: no rescue coded (competitive support)";
/// The node 'doubled: no rescue coded' when messy
pub const NO_RESCUE_MESSY: &str = "doubled: no rescue coded (messy)";

/// Every bid comes before these passes
///
/// Listed before every other block's, so it decides first between these
/// and the other catch-alls (the generic games, the part-score judgement).
#[must_use]
pub fn discriminators() -> Vec<Discriminator> {
    vec![Discriminator::last(
        "any bid before a plain pass",
        &[TO_PLAY, TOO_WEAK, CANT_COMPETE, NO_DEVELOPMENT, NO_COMPETING_HIGH, SILENT_DEFENDERS, NO_RESCUE],
    )]
}

/// This block's nodes and discriminators, as a package
#[must_use]
pub fn package() -> Authored {
    Authored::new(nodes(), discriminators())
}
