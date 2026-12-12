//! Weak twos, as interchangeable sets of opening bids: a system takes one.
//!
//! Each set is a package of nodes and discriminators, consistent on its own,
//! that a system adds with [`Authored::with`].
//!
//! - [`natural`]: 2♦, 2♥ and 2♠ each show 6+ cards in the suit, 6-11.
//! - [`multi`]: 2♦ is a weak two in either major or 22-23 balanced; 2♥ and 2♠
//!   are 5-4s, 6-11, with exactly 5 in the major.  2♦ touches more of the rest
//!   of the system than the natural set, through its strong option.
//!
//! The multi's continuations:
//!
//! - Responder: 2♥ is pass or correct, and forced: every hand without
//!   something better bids it.  2NT, with 15+, asks.
//! - Opener, over 2♥: passes with hearts, bids 2♠ with spades, 2NT with 22-23
//!   balanced.
//! - Opener, over 2NT: 3♣ is hearts 6-8, 3♦ spades 6-8, 3♥ hearts 9-11, 3♠
//!   spades 9-11.
//!
//! TODO: 3NT to play, which might unify with other paths' to-play game rules.

use crate::system::view::Stage;
use crate::abstractions::private::ShapeClass;
use crate::abstractions::vocabulary::{Points, at_least, exactly, shape};
use crate::constraint::{Pred, all, always, any, named};
use crate::system::author::{
    Authored, Discriminator, FixedNode, Forcing, GenericNode, SUIT, SuitDiscriminator, SuitRole, SuitedNode,
    longest_then_higher,
};
use crate::system::available::{Available, has_bid, last_bid_was, opening_was, role};
use crate::system::view::{MULTI, Role, Who};
use contract_bridge::{Strain, Suit};
use crate::blocks::constructive::openings::{MAJOR_OPENING, MINOR_OPENING, THREE_LEVEL_PREEMPT};
use crate::blocks::games::MULTI_ASK_MAXIMUM_HEARTS;
use crate::blocks::games::MULTI_ASK_MAXIMUM_SPADES;
use crate::blocks::games::MULTI_ASK_MINIMUM_HEARTS;
use crate::blocks::games::MULTI_ASK_MINIMUM_SPADES;

/// The node 'multi pass or correct'
pub const MULTI_PASS_OR_CORRECT: &str = "multi pass or correct";
/// The node 'multi ask'
pub const MULTI_ASK: &str = "multi ask";
/// The node 'multi correction'
pub const MULTI_CORRECTION: &str = "multi correction";

/// The node 'multi strong rebid', for other blocks to follow
pub const MULTI_STRONG_REBID: &str = "multi strong rebid";
/// The node 'weak opening' (a natural weak two), for other blocks to follow
pub const WEAK_OPENING: &str = "weak opening";
/// The node 'weak five-four', for other blocks to follow
pub const WEAK_FIVE_FOUR: &str = "weak five-four";

/// Natural weak twos: 2♦, 2♥ and 2♠
#[must_use]
pub fn natural(params: &Params) -> Authored {
    Authored::new(
        vec![natural_weak_two(params).into()],
        vec![Discriminator::prefer("seven cards pre-empt at the three level", &[THREE_LEVEL_PREEMPT], &[WEAK_OPENING])],
    )
}

/// The multi 2♦, with 5-4 weak twos in the majors
#[must_use]
pub fn multi(params: &Params) -> Authored {
    let mut nodes: Vec<GenericNode> = vec![multi_opening(params).into(), weak_five_four(params).into()];
    nodes.extend(multi_responses(params));
    Authored::new(nodes, multi_discriminators())
}

/// The weak twos' HCP: this block's parameters
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// A weak two
    pub weak: Points,
    /// The multi's strong arm, balanced
    pub strong: Points,
    /// Responder's 2NT ask over the multi
    pub ask: Points,
    /// Answering the ask: a minimum, then a maximum
    pub minimum: Points,
    /// Answering the ask: a maximum
    pub maximum: Points,
}

impl Default for Params {
    /// Leo's: 6-11, the strong arm 22-23, the ask 15+, minimum 6-8, maximum 9-11
    fn default() -> Self {
        Self {
            weak: Points::range(6, 11),
            strong: Points::range(22, 23),
            ask: Points::from(15),
            minimum: Points::range(6, 8),
            maximum: Points::range(9, 11),
        }
    }
}

/// A natural weak two: 6-11, and 6+ in the suit, in any suit but clubs
#[must_use]
pub fn natural_weak_two(params: &Params) -> SuitedNode {
    let weak = params.weak;
    GenericNode::new(WEAK_OPENING)
        .stage(Stage::Opening)
        .notes(format!("{weak} HCP and 6+ cards in the suit."))
        .available(role(Role::Unopened))
        .for_each_suit(SuitRole::Except(Suit::Clubs))
        .bid(2, SUIT)
        .when(move |suit| weak_in(weak, suit))
        .discriminate_suits(longest_then_higher())
}

/// A weak two in a major: 6-11, exactly 5 in the major, and a 4+ card side suit
///
/// Weak hands with 6+ in a major open the multi 2♦ instead.
#[must_use]
pub fn weak_five_four(params: &Params) -> SuitedNode {
    let weak = params.weak;
    GenericNode::new(WEAK_FIVE_FOUR)
        .stage(Stage::Opening)
        .notes(format!("{weak} HCP, exactly 5 cards in the major, and 4+ cards in another suit."))
        .available(role(Role::Unopened))
        .for_each_suit(SuitRole::Major)
        .bid(2, SUIT)
        .when(move |suit| {
            let side = Suit::ASC.into_iter().filter(|other| *other != suit).map(|other| at_least(other, 4)).collect();
            all(vec![weak.hands(), exactly(suit, 5), any(side)])
        })
        // 5-5 in the majors: hearts.  TODO: perhaps upgrade this hand; to discuss.
        .discriminate_suits(vec![SuitDiscriminator::lower_ranking()])
        .preemptive()
}

fn strong_balanced(params: &Params) -> Pred {
    named(format!("{} balanced", params.strong), all(vec![params.strong.hands(), shape(ShapeClass::Balanced)]))
}

fn weak_in(weak: Points, suit: Suit) -> Pred {
    all(vec![weak.hands(), at_least(suit, 6)])
}

/// 2♦: 6-11 with 6+ hearts, or 6-11 with 6+ spades, or 22-23 balanced
#[must_use]
pub fn multi_opening(params: &Params) -> FixedNode {
    let weak = params.weak;
    let weak_major = named("a weak two in a major", any(vec![weak_in(weak, Suit::Hearts), weak_in(weak, Suit::Spades)]));

    GenericNode::new(MULTI)
        .stage(Stage::Opening)
        .notes(format!(
            "{weak} HCP with 6+ hearts, or {weak} HCP with 6+ spades, or {} HCP balanced.",
            params.strong
        ))
        .available(role(Role::Unopened))
        .bid(2, Strain::Diamonds)
        .when(any(vec![weak_major, strong_balanced(params)]))
        .artificial()
}

fn first_response() -> Available {
    role(Role::Responder).and(opening_was(MULTI)).and(!has_bid(Who::Me))
}

/// 2♥ over the multi: pass or correct, and forced
#[must_use]
pub fn pass_or_correct() -> FixedNode {
    GenericNode::new(MULTI_PASS_OR_CORRECT)
        .stage(Stage::Responding)
        .notes("Any hand without a better response: opener passes with hearts, and otherwise corrects.")
        .available(first_response())
        .bid(2, Strain::Hearts)
        .when(always())
        .pass_or_correct()
        .artificial()
}

/// 2NT over the multi: 15+, asking
#[must_use]
pub fn ask(params: &Params) -> FixedNode {
    GenericNode::new(MULTI_ASK)
        .stage(Stage::Responding)
        .notes(format!("{} HCP: asks opener which major, and how strong.", params.ask))
        .available(first_response())
        .bid(2, Strain::Notrump)
        .when(params.ask.hands())
        .forcing(Forcing::OneRound)
        .artificial()
}

fn opener_after(node: &str) -> Available {
    role(Role::Opener).and(last_bid_was(Who::Partner, node))
}

/// Over 2♥, 2♠: the weak two is in spades
///
/// Opener passes 2♥ with hearts: that's the default, so it needs no node.
#[must_use]
pub fn correct_to_spades() -> FixedNode {
    GenericNode::new(MULTI_CORRECTION)
        .stage(Stage::Continuation)
        .notes("Spades: corrects pass or correct.")
        .available(opener_after(MULTI_PASS_OR_CORRECT))
        .bid(2, Strain::Spades)
        .when(at_least(Suit::Spades, 6))
}

/// Over 2♥, 2NT: the strong balanced hand
#[must_use]
pub fn strong_rebid(params: &Params) -> FixedNode {
    GenericNode::new(MULTI_STRONG_REBID)
        .stage(Stage::Continuation)
        .notes(format!("{} HCP balanced.", params.strong))
        .available(opener_after(MULTI_PASS_OR_CORRECT))
        .bid(2, Strain::Notrump)
        .when(strong_balanced(params))
}

/// One answer to the 2NT ask: this suit, in this range
fn answer(name: &str, strain: Strain, suit: Suit, range: Points) -> FixedNode {
    GenericNode::new(name)
        .stage(Stage::Continuation)
        .notes(format!("6+ {suit}, {range} HCP."))
        .available(opener_after(MULTI_ASK))
        .bid(3, strain)
        .when(all(vec![range.hands(), at_least(suit, 6)]))
}

/// Opener's answers to the 2NT ask
#[must_use]
pub fn answers(params: &Params) -> Vec<FixedNode> {
    let (minimum, maximum) = (params.minimum, params.maximum);
    vec![
        answer(MULTI_ASK_MINIMUM_HEARTS, Strain::Clubs, Suit::Hearts, minimum).artificial(),
        answer(MULTI_ASK_MINIMUM_SPADES, Strain::Diamonds, Suit::Spades, minimum).artificial(),
        answer(MULTI_ASK_MAXIMUM_HEARTS, Strain::Hearts, Suit::Hearts, maximum),
        answer(MULTI_ASK_MAXIMUM_SPADES, Strain::Spades, Suit::Spades, maximum),
    ]
}

/// Every multi node after the opening
fn multi_responses(params: &Params) -> Vec<GenericNode> {
    let mut nodes: Vec<GenericNode> = vec![
        pass_or_correct().into(),
        ask(params).into(),
        correct_to_spades().into(),
        strong_rebid(params).into(),
    ];
    nodes.extend(answers(params).into_iter().map(GenericNode::from));
    nodes
}

/// The choices between multi nodes, and against the one-level openings
///
/// 2♥ is forced, so every other response beats it.  22-23 balanced opens the
/// multi rather than one of a suit (it names the one-level openings, so a
/// system using it has nodes by those names).
fn multi_discriminators() -> Vec<Discriminator> {
    vec![
        Discriminator::prefer("22-23 balanced opens the multi", &[MULTI], &[MAJOR_OPENING, MINOR_OPENING]),
        Discriminator::prefer("6+ in a major opens the multi", &[MULTI], &[WEAK_FIVE_FOUR]),
        Discriminator::prefer("seven cards pre-empt at the three level", &[THREE_LEVEL_PREEMPT], &[WEAK_FIVE_FOUR, MULTI]),
        Discriminator::prefer("pass or correct is forced", &[MULTI_ASK], &[MULTI_PASS_OR_CORRECT]),
    ]
}
