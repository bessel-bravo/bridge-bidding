//! The authoring layer: generic nodes, and the discriminators between them.
//!
//! A generic node is one bidding decision, written once: where it's available,
//! what it bids, and which hands may bid it.  It may bid in generic suits, like
//! "a major", which bind to real suits wherever it's available.
//!
//! Nodes may overlap.  A suited node can carry suit discriminators to choose
//! between its own suits.  A discriminator between nodes names the set of nodes
//! it may decide between, so every choice between nodes is made on purpose.
//! [`compile`](super::compile) turns all of this into a literal tree.

use super::adjust::{Adjustments, Cost, Strength};
use super::available::Available;
use super::goal::{GameBar, Goal, Margin, Toward};
use super::view::{AuctionView, Stage};
use crate::abstractions::fit::SidedFit;
use crate::abstractions::vocabulary::{longer, stopper};
use crate::constraint::{Pred, all, always, any, never, not};
use contract_bridge::auction::{Auction, Call};
use contract_bridge::{Bid, Strain, Suit};
use core::marker::PhantomData;
use std::sync::Arc;
use crate::blocks::passes::CANT_COMPETE;
use crate::blocks::passes::TO_PLAY;
use crate::blocks::passes::TOO_WEAK;

/// A generic name for some suits, resolved against the auction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuitRole {
    /// Every suit
    Any,
    /// Hearts and spades
    Major,
    /// Clubs and diamonds
    Minor,
    /// Suits this player has bid
    Own,
    /// Suits partner has bid
    Partner,
    /// Suits the opponents have bid
    Opponent,
    /// Suits nobody has bid
    Unbid,
    /// The suit of the opening bid, if it was a suit
    OpeningSuit,
    /// Suits ranking above the opening suit
    AboveOpening,
    /// Suits ranking below the opening suit
    BelowOpening,
    /// The suit of partner's latest bid, if it was a suit
    PartnerLast,
    /// The suit of my latest bid, if it was a suit
    OwnLast,
    /// Every suit but this one
    Except(Suit),
    /// Suits this player could show beside their first suit: partner can
    /// return to the first suit no higher than this player could have rebid it
    ///
    /// Over 1♥-1NT, 2♦ (partner returns with 2♥) but not 2♠ (3♥).  Over
    /// 1♣-1♥, 1♠ (partner returns with 2♣) but not 2♦ (3♣).  A jump shows the
    /// same suits, since the return and the rebid both rise a level.
    SecondSuit,
    /// The first suit partner bid
    PartnerFirst,
    /// Suits whose cheapest bid is at this level
    CheapestAt(u8),
    /// Suits the opponents haven't bid
    NotOpponent,
    /// Suits our side has bid (me or partner) and the opponents haven't
    Ours,
    /// Suits whose cheapest bid is at this level or lower
    CheapestAtMost(u8),
    /// Suits whose cheapest bid is below this level and suit
    CheapestBelow(u8, Suit),
    /// The suit of the contract so far, if it's a suit
    Contract,
    /// The major both partners have shown 8+ cards in between them (with
    /// both, the longer, then spades)
    AgreedMajor,
    /// The suit of the cheapest suit bid: a relay into it, say
    Cheapest,
    /// Every suit but that of the cheapest suit bid
    NotCheapest,
}

impl SuitRole {
    /// The suits this names here, highest first
    #[must_use]
    pub fn suits(self, view: &AuctionView<'_>) -> Vec<Suit> {
        let is_major = |suit: &Suit| matches!(suit, Suit::Hearts | Suit::Spades);
        let opening = view.opening.and_then(|bid| bid.strain.suit());
        let mut suits: Vec<Suit> = match self {
            Self::Any => Suit::DESC.to_vec(),
            Self::Major => Suit::DESC.into_iter().filter(is_major).collect(),
            Self::Minor => Suit::DESC.into_iter().filter(|suit| !is_major(suit)).collect(),
            Self::Own => view.own_suits.clone(),
            Self::Partner => view.partner_suits.clone(),
            Self::Opponent => view.opponent_suits.clone(),
            Self::Unbid => view.unbid_suits(),
            Self::OpeningSuit => opening.into_iter().collect(),
            Self::AboveOpening => Suit::DESC.into_iter().filter(|suit| opening.is_some_and(|o| *suit > o)).collect(),
            Self::BelowOpening => Suit::DESC.into_iter().filter(|suit| opening.is_some_and(|o| *suit < o)).collect(),
            Self::PartnerLast => view.partner_last.and_then(|bid| bid.strain.suit()).into_iter().collect(),
            Self::OwnLast => view.own_last.and_then(|bid| bid.strain.suit()).into_iter().collect(),
            Self::Except(except) => Suit::DESC.into_iter().filter(|suit| *suit != except).collect(),
            Self::SecondSuit => six_plus_five_four_separable(view),
            Self::PartnerFirst => view.partner_suits.first().copied().into_iter().collect(),
            Self::NotOpponent => {
                Suit::DESC.into_iter().filter(|suit| !view.opponent_suits.contains(suit)).collect()
            }
            Self::Ours => Suit::DESC
                .into_iter()
                .filter(|suit| {
                    (view.own_suits.contains(suit) || view.partner_suits.contains(suit))
                        && !view.opponent_suits.contains(suit)
                })
                .collect(),
            Self::Contract => view.contract.and_then(|bid| bid.strain.suit()).into_iter().collect(),
            Self::AgreedMajor => view.agreed_major().into_iter().collect(),
            Self::Cheapest | Self::NotCheapest => {
                let cheapest = Suit::ASC
                    .into_iter()
                    .filter_map(|suit| cheapest_level(view, suit).map(|level| (level, suit)))
                    .min()
                    .map(|(_, suit)| suit);
                Suit::DESC.into_iter().filter(|suit| (Some(*suit) == cheapest) == matches!(self, Self::Cheapest)).collect()
            }
            Self::CheapestAtMost(level) => {
                Suit::DESC.into_iter().filter(|&suit| cheapest_level(view, suit).is_some_and(|at| at <= level)).collect()
            }
            Self::CheapestBelow(level, below) => Suit::DESC
                .into_iter()
                .filter(|&suit| cheapest_level(view, suit).is_some_and(|at| at < level || (at == level && suit < below)))
                .collect(),
            Self::CheapestAt(level) => {
                Suit::DESC.into_iter().filter(|&suit| cheapest_level(view, suit) == Some(level)).collect()
            }
        };
        suits.sort_unstable_by(|a, b| b.cmp(a));
        suits
    }
}

/// The lowest level a suit can be bid at here, if anything has been bid
pub fn cheapest_level(view: &AuctionView<'_>, suit: Suit) -> Option<u8> {
    let contract = view.contract?;
    let level = contract.level.get();
    Some(if Strain::from(suit) > contract.strain { level } else { level + 1 })
}

/// Whether a 5-4 can be shown apart from a 6+ one suiter, here: the suits
/// this player could show beside their first, with room to return to it
///
/// A 5-4 whose second suit isn't listed folds into rebidding the first suit,
/// alongside the 6+ hands.  A node using the role may still exclude a suit
/// whose natural bid means something else, like 2♣ as the balanced minimum
/// after 1M-1NT.
#[must_use]
pub fn six_plus_five_four_separable(view: &AuctionView<'_>) -> Vec<Suit> {
    let (Some(&first), Some(contract)) = (view.own_suits.first(), view.contract) else {
        return Vec::new();
    };
    let cheapest = |suit: Suit| {
        let level = contract.level.get();
        if Strain::from(suit) > contract.strain { level } else { level + 1 }
    };
    Suit::DESC
        .into_iter()
        .filter(|&suit| suit != first && cheapest(suit) + u8::from(first < suit) <= cheapest(first))
        .collect()
}

/// A named way of choosing between two bindings of one node
///
/// It only applies within a node.  Most compare the first bound suits (the
/// one the bid is in, or shows); some compare the bids themselves.
#[derive(Clone)]
pub struct SuitDiscriminator {
    /// Name, for reports
    pub name: String,
    prefers: BoundPreference,
}

type BoundPreference = Arc<dyn Fn(&Bound, &Bound) -> Pred + Send + Sync>;

impl SuitDiscriminator {
    /// Create a suit discriminator from the hands preferring X's first suit to Y's
    #[must_use]
    pub fn new(name: impl Into<String>, prefers: impl Fn(Suit, Suit) -> Pred + Send + Sync + 'static) -> Self {
        Self::of_bids(name, move |x, y| match (x.suit(), y.suit()) {
            (Some(x), Some(y)) => prefers(x, y),
            _ => never(),
        })
    }

    /// Create a suit discriminator from the hands preferring bid X to bid Y
    #[must_use]
    pub fn of_bids(name: impl Into<String>, prefers: impl Fn(&Bound, &Bound) -> Pred + Send + Sync + 'static) -> Self {
        Self {
            name: name.into(),
            prefers: Arc::new(prefers),
        }
    }

    /// The hands preferring X to Y
    #[must_use]
    pub fn prefers(&self, x: &Bound, y: &Bound) -> Pred {
        (self.prefers)(x, y)
    }

    /// Prefer the cheaper bid
    #[must_use]
    pub fn cheapest() -> Self {
        Self::of_bids("cheapest bid", |x, y| match (x.call, y.call) {
            (Call::Bid(x), Call::Bid(y)) if x < y => always(),
            _ => never(),
        })
    }

    /// Prefer the longest suit
    #[must_use]
    pub fn longest() -> Self {
        Self::new("longest suit", longer)
    }

    /// Prefer the higher-ranking suit: spades, hearts, diamonds, clubs
    #[must_use]
    pub fn higher_ranking() -> Self {
        Self::new("higher-ranking suit", |x, y| if x > y { always() } else { never() })
    }

    /// Prefer the lower-ranking suit
    #[must_use]
    pub fn lower_ranking() -> Self {
        Self::new("lower-ranking suit", |x, y| if x < y { always() } else { never() })
    }

    /// Between minors of equal length, the better minor: diamonds with
    /// four or more, else clubs (agreed 2026-12-10)
    #[must_use]
    pub fn better_minor() -> Self {
        Self::new("better minor", |x, y| match (x, y) {
            (Suit::Diamonds, Suit::Clubs) => crate::abstractions::vocabulary::at_least(Suit::Diamonds, 4),
            (Suit::Clubs, Suit::Diamonds) => not(crate::abstractions::vocabulary::at_least(Suit::Diamonds, 4)),
            _ => never(),
        })
    }
}

/// Longest suit first; with equal length, the higher-ranking
#[must_use]
pub fn longest_then_higher() -> Vec<SuitDiscriminator> {
    vec![SuitDiscriminator::longest(), SuitDiscriminator::higher_ranking()]
}

/// Longest suit first; with equal minors, the better minor (diamonds at
/// four or more, else clubs); otherwise the higher-ranking
#[must_use]
pub fn longest_then_better_minor() -> Vec<SuitDiscriminator> {
    vec![SuitDiscriminator::longest(), SuitDiscriminator::better_minor(), SuitDiscriminator::higher_ranking()]
}

/// The suits a generic node binds, each from a role: a suit, or several
///
/// The first is the one a bid's [`SUIT`] target refers to; closures receive
/// them all, as `|suit|`, `|[short, major]|` and so on.
pub trait Binding: Copy + Send + Sync + 'static {
    /// Read the binding from the bound suits, in order
    fn from_suits(suits: &[Suit]) -> Self;
}

impl Binding for Suit {
    fn from_suits(suits: &[Suit]) -> Self {
        suits[0]
    }
}

impl<const N: usize> Binding for [Suit; N] {
    fn from_suits(suits: &[Suit]) -> Self {
        core::array::from_fn(|index| suits[index])
    }
}

/// A binding with one more suit
pub trait Grow: Binding {
    /// The binding with one more suit
    type Next: Binding;
}

impl Grow for Suit {
    type Next = [Suit; 2];
}

impl Grow for [Suit; 2] {
    type Next = [Suit; 3];
}

type SuitPred = Arc<dyn Fn(&[Suit]) -> Pred + Send + Sync>;

/// Which hands may make a call, reading public estimates too: the bound
/// suits, the call, and the auction as seen from the caller's seat
type SeenPred = Arc<dyn Fn(&AuctionView<'_>, &[Suit], Call) -> Pred + Send + Sync>;

/// The strain a generic node bids: its generic suit, or a fixed strain
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Whichever suit the node is bound to
    TheSuit,
    /// The suit ranking just below the bound suit: a transfer into it
    SuitBelow,
    /// The suit ranking just above the bound suit: completing a transfer
    SuitAbove,
    /// Always this strain
    Fixed(Strain),
    /// Double, not a bid
    Double,
    /// Pass, made on purpose: a penalty pass, say
    Pass,
}

/// The suit a generic node is bound to, for use in [`GenericStart::bid`]
pub const SUIT: Target = Target::TheSuit;

/// The suit just below the bound suit, so bidding it shows the bound suit
pub const SUIT_BELOW: Target = Target::SuitBelow;

/// The suit just above the bound suit, as when completing a transfer
pub const SUIT_ABOVE: Target = Target::SuitAbove;

impl Target {
    /// The strain bid for this bound suit, if there is one
    fn strain(self, suit: Option<Suit>) -> Option<Strain> {
        let step = |offset: isize| {
            let suit = suit?;
            let index = Suit::ASC.iter().position(|s| *s == suit)?.checked_add_signed(offset)?;
            Suit::ASC.get(index).map(|s| Strain::from(*s))
        };
        match self {
            Self::TheSuit => suit.map(Strain::from),
            Self::SuitBelow => step(-1),
            Self::SuitAbove => step(1),
            Self::Fixed(strain) => Some(strain),
            Self::Double | Self::Pass => None,
        }
    }

    /// The call this makes here, if it's legal
    fn call(self, level: Level, suit: Option<Suit>, auction: &Auction) -> Option<Call> {
        let call = match self {
            Self::Double => Call::Double,
            Self::Pass => Call::Pass,
            _ => {
                let strain = self.strain(suit)?;
                Call::Bid(Bid::new(level.resolve(strain, auction)?, strain))
            }
        };
        auction.can_push(call).is_ok().then_some(call)
    }
}

impl From<Strain> for Target {
    fn from(strain: Strain) -> Self {
        Self::Fixed(strain)
    }
}

/// The level a generic node bids at
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    /// Exactly this level
    At(u8),
    /// This many levels above the cheapest legal bid in the strain
    Jump(u8),
}

impl Level {
    /// The level to bid this strain at here, if it's a legal bid
    fn resolve(self, strain: Strain, auction: &Auction) -> Option<u8> {
        let level = match self {
            Self::At(level) => level,
            Self::Jump(jumps) => {
                let legal = |level: &u8| auction.can_push(Call::Bid(Bid::new(*level, strain))).is_ok();
                (1..=7).find(legal)? + jumps
            }
        };
        (level <= 7).then_some(level)
    }
}

/// What a generic node bids, and which hands may bid it
#[derive(Clone)]
enum Bids {
    /// One bid per binding: per combination of distinct suits, one from each slot
    Generic {
        slots: Vec<Vec<SuitRole>>,
        level: Level,
        target: Target,
        when: SuitPred,
        discriminators: Vec<SuitDiscriminator>,
    },
    /// A single call
    Fixed { level: Level, target: Target, when: Pred },
}

/// What a bid forces partner to do, if the opponents stay silent
///
/// Ordered from weakest to strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Forcing {
    /// Partner must bid again
    OneRound,
    /// The partnership must reach game
    Game,
}

impl core::fmt::Display for Forcing {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::OneRound => "forcing one round",
            Self::Game => "game forcing",
        })
    }
}

/// One bidding decision, written once and available wherever it applies
#[derive(Clone)]
pub struct GenericNode {
    /// Name, for reports and discriminators
    pub name: String,
    /// The node this one is a copy of, in another stage: it answers to that
    /// name in the auction's history and in discriminators
    menu: Option<String>,
    available: Available,
    notes: String,
    forcing: Option<Forcing>,
    pass_or_correct: bool,
    artificial: bool,
    toward: Option<(Toward, Goal)>,
    extra: Extra,
    seen: Option<SeenPred>,
    bids: Bids,
}

/// What competitive nodes add: all optional, and off by default
#[derive(Debug, Clone, Copy, Default)]
struct Extra {
    /// Still available once the opponents have bid over our side
    contested: bool,
    /// A default strength, shifted by the auction
    strength: Option<Strength>,
    /// Made to take the opponents' room, not to describe a good hand
    preemptive: bool,
    /// Needs a stopper in every suit the opponents have bid
    stops_their_suits: bool,
    /// Only names the pass where other bids are on offer: never makes a
    /// position on its own
    label: bool,
    /// Reads the slam layer: compiled there, and its calls keep the
    /// line there
    key_cards: bool,
    /// Reads the slam layer: compiled there, and its calls keep the
    /// line there
    controls: bool,
    /// What a pass node's pass means
    pass_kind: Option<PassKind>,
    /// Only names the pass where no bid is on offer
    nothing_else: bool,
    /// The one stage the node is written for
    stage: Option<Stage>,
    /// A book 3NT: a known exception to the 3NT rules (see [`FixedNode::book_game`])
    book_game: bool,
    /// A game bid on shape below the points bar (see [`SuitedNode::shape_game`])
    shape_game: bool,
}

/// What a pass means (agreed 2026-12-08).  Every pass is one of these: a
/// pass no node names is unauthored, and reported
/// ([`crate::system::compile::Compiled::passes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PassKind {
    /// Passed on purpose where the system has nothing better yet, and the
    /// node says why: no defence to notrump yet, no development coded
    Authored,
    /// Partner's natural, non-forcing bid, or nobody has opened: we'd rather
    /// play it than pay for the development on offer.  Only where some bid
    /// is on offer.
    ToPlay,
    /// The opponents made the last call, and we can't afford the competing
    /// bids on offer.  Only where some bid is on offer.
    CantCompete,
    /// Too weak for any bid on offer where strength is the question: to
    /// open, to respond, to overcall, or to accept partner's invitation.
    /// Only where some bid is on offer.
    TooWeak,
    /// Partner has doubled their contract, and we defend it
    Punitive,
}

impl PassKind {
    /// Whether this kind names a pass only where some bid is on offer: a
    /// pass to play or not competing declines something
    #[must_use]
    pub const fn declines(self) -> bool {
        matches!(self, Self::ToPlay | Self::CantCompete | Self::TooWeak)
    }
}

impl core::fmt::Display for PassKind {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Authored => "authored",
            Self::ToPlay => TO_PLAY,
            Self::CantCompete => CANT_COMPETE,
            Self::TooWeak => TOO_WEAK,
            Self::Punitive => "punitive",
        })
    }
}

/// A generic node before its bid is chosen
pub struct NodeStart {
    name: String,
    available: Available,
    notes: String,
    stage: Option<Stage>,
}

/// A generic node over some suits, before its bid is chosen
pub struct GenericStart<B: Binding = Suit> {
    name: String,
    available: Available,
    notes: String,
    stage: Option<Stage>,
    /// Each bound suit's roles: the suit must be named by every one
    slots: Vec<Vec<SuitRole>>,
    binding: PhantomData<B>,
}

/// A generic node bidding once per binding, so it can discriminate between them
pub struct SuitedNode<B: Binding = Suit> {
    name: String,
    available: Available,
    notes: String,
    forcing: Option<Forcing>,
    pass_or_correct: bool,
    artificial: bool,
    toward: Option<(Toward, Goal)>,
    extra: Extra,
    seen: Option<SeenPred>,
    slots: Vec<Vec<SuitRole>>,
    level: Level,
    target: Target,
    when: SuitPred,
    discriminators: Vec<SuitDiscriminator>,
    binding: PhantomData<B>,
}

/// A generic node making one fixed bid
pub struct FixedNode {
    name: String,
    available: Available,
    notes: String,
    forcing: Option<Forcing>,
    pass_or_correct: bool,
    artificial: bool,
    toward: Option<(Toward, Goal)>,
    extra: Extra,
    seen: Option<SeenPred>,
    level: Level,
    target: Target,
    when: Pred,
}

impl GenericNode {
    /// Start a generic node, available nowhere until told otherwise
    ///
    /// This returns a builder.  Only a node over generic suits can bid
    /// [`SUIT`] or have suit discriminators, so the compiler checks both.
    #[must_use]
    #[allow(clippy::new_ret_no_self, reason = "entry point of a typed builder")]
    pub fn new(name: impl Into<String>) -> NodeStart {
        NodeStart {
            name: name.into(),
            available: Available::Never,
            notes: String::new(),
            stage: None,
        }
    }

    /// Whether this node is available at this point in the auction
    ///
    /// Unless declared [`contested`](SuitedNode::contested), a node is only
    /// available while the opponents haven't bid or doubled since our side
    /// first did.
    #[must_use]
    pub fn is_available(&self, view: &AuctionView<'_>) -> bool {
        self.extra.stage == Some(view.stage()) && self.holds_anywhere(view)
    }

    /// Whether this node's availability holds here, ignoring its stage: for
    /// checking it holds only in its stage
    #[must_use]
    pub fn holds_anywhere(&self, view: &AuctionView<'_>) -> bool {
        (self.extra.contested || !view.interfered()) && self.available.holds(view)
    }

    /// The name this node answers to in the auction's history and in
    /// discriminators: its own, or the node it's a copy of
    #[must_use]
    pub fn menu(&self) -> &str {
        self.menu.as_deref().unwrap_or(&self.name)
    }

    /// A node whose availability spans several stages, as one node per
    /// stage, each under its own name and available only there
    ///
    /// The node keeps its own name in the stage that names it; every copy
    /// answers to that name in the auction's history and in discriminators
    /// (its [`menu`](Self::menu)), so whatever follows or beats the node
    /// treats its copies alike.
    #[must_use]
    pub fn per_stage(self, stages: &[(Stage, &str)]) -> Vec<Self> {
        stages
            .iter()
            .map(|(stage, name)| {
                let mut copy = self.clone();
                if *name != self.name {
                    copy.menu = Some(self.menu().to_owned());
                    (*name).clone_into(&mut copy.name);
                }
                copy.extra.stage = Some(*stage);
                copy.available = super::available::stage(*stage).and(self.available.clone());
                copy
            })
            .collect()
    }

    /// A copy in another stage under its own name, with its own
    /// availability there (not this node's): the generic games over our
    /// 1NT and 2NT, say, where responder hasn't bid yet
    #[must_use]
    pub fn restaged(&self, stage: Stage, name: &str, available: super::available::Available) -> Self {
        let mut copy = self.clone();
        copy.menu = Some(self.menu().to_owned());
        name.clone_into(&mut copy.name);
        copy.extra.stage = Some(stage);
        copy.available = super::available::stage(stage).and(available);
        copy
    }

    /// This node (one stage's copy, say) also offered after interference,
    /// where `also` holds too, needing every suit of theirs stopped: for
    /// notrump in competition
    #[must_use]
    pub fn contested_with_their_suits_stopped(mut self, also: super::available::Available) -> Self {
        self.available = self.available.and(also);
        self.extra.contested = true;
        self.extra.stops_their_suits = true;
        self
    }

    /// This node (one stage's copy, say) only where `also` holds too
    #[must_use]
    pub fn and_available(mut self, also: super::available::Available) -> Self {
        self.available = self.available.and(also);
        self
    }

    /// The one stage this node is written for, once declared
    #[must_use]
    pub const fn declared_stage(&self) -> Option<Stage> {
        self.extra.stage
    }

    /// Whether this node is a book 3NT (see [`FixedNode::book_game`])
    #[must_use]
    pub const fn is_book_game(&self) -> bool {
        self.extra.book_game
    }

    /// Whether this node bids game on shape (see [`SuitedNode::shape_game`])
    #[must_use]
    pub const fn is_shape_game(&self) -> bool {
        self.extra.shape_game
    }

    /// Whether this node is still available once the opponents bid over us
    #[must_use]
    pub const fn is_contested(&self) -> bool {
        self.extra.contested
    }

    /// This node's default strength, if the auction shifts it
    #[must_use]
    pub const fn strength(&self) -> Option<Strength> {
        self.extra.strength
    }

    /// Whether this node is pre-emptive
    #[must_use]
    pub const fn is_preemptive(&self) -> bool {
        self.extra.preemptive
    }

    /// Whether this node reads the slam layer
    #[must_use]
    pub const fn reads_key_cards(&self) -> bool {
        self.extra.key_cards
    }

    /// Whether this node reads the slam layer
    #[must_use]
    pub const fn reads_controls(&self) -> bool {
        self.extra.controls
    }

    /// Whether this node reads a layer above the base
    #[must_use]
    pub const fn reads_a_layer(&self) -> bool {
        self.extra.key_cards || self.extra.controls
    }

    /// What this node's pass means, if it passes
    #[must_use]
    pub const fn pass_kind(&self) -> Option<PassKind> {
        self.extra.pass_kind
    }

    /// Where this node is available
    #[must_use]
    pub const fn availability(&self) -> &Available {
        &self.available
    }

    /// Free-text notes on what this node means
    #[must_use]
    pub fn notes(&self) -> &str {
        &self.notes
    }

    /// What this node's bids force, if anything
    #[must_use]
    pub const fn forcing(&self) -> Option<Forcing> {
        self.forcing
    }

    /// Whether this node's bids are declared artificial
    #[must_use]
    pub const fn is_artificial(&self) -> bool {
        self.artificial
    }

    /// Whether this node's bids are pass or correct
    #[must_use]
    pub const fn is_pass_or_correct(&self) -> bool {
        self.pass_or_correct
    }

    /// What this node's bids declare they do about a goal, if anything
    #[must_use]
    pub const fn toward(&self) -> Option<(Toward, Goal)> {
        self.toward
    }

    /// This node's suit discriminators, if it's over generic suits
    #[must_use]
    pub fn suit_discriminators(&self) -> &[SuitDiscriminator] {
        match &self.bids {
            Bids::Generic { discriminators, .. } => discriminators,
            Bids::Fixed { .. } => &[],
        }
    }

    /// This node without the named suit discriminator
    #[must_use]
    pub fn without_suit_discriminator(mut self, name: &str) -> Self {
        if let Bids::Generic { discriminators, .. } = &mut self.bids {
            discriminators.retain(|discriminator| discriminator.name != name);
        }
        self
    }

    /// The concrete bids this node stands for at this point in the auction
    ///
    /// A node with a [`Strength`] gets its HCP range here, shifted by the
    /// situation and the price of each call.
    pub(super) fn bind(&self, view: &AuctionView<'_>, auction: &Auction, adjust: &Adjustments) -> Vec<Bound> {
        // A price that leaves no range takes the bid off offer here, as if it
        // were illegal: a competitive raise to the 4 level (12-9), say.
        let priced = |call: Call| match &self.extra.strength {
            Some(strength) => strength.range(adjust.shift(view, strength, call)).is_some(),
            None => true,
        };
        let bound = |suits: Vec<Suit>, call: Call, when: Pred| {
            let when = match &self.seen {
                Some(seen) => all(vec![when, seen(view, &suits, call)]),
                None => when,
            };
            let mut eligible = match &self.extra.strength {
                Some(strength) => all(vec![strength.hands(adjust.shift(view, strength, call)), when]),
                None => when,
            };
            if self.extra.stops_their_suits {
                let stoppers = view.opponent_suits.iter().map(|suit| stopper(*suit));
                eligible = all(core::iter::once(eligible).chain(stoppers).collect());
            }
            Bound {
                node: self.menu().to_owned(),
                label: self.extra.label,
                pass_kind: self.extra.pass_kind,
                nothing_else: self.extra.nothing_else,
                suits,
                call,
                forcing: self.forcing,
                pass_or_correct: self.pass_or_correct,
                artificial: self.artificial,
                eligible,
                fits: Vec::new(),
            }
        };

        match &self.bids {
            Bids::Generic { slots, level, target, when, .. } => bindings(slots, view)
                .into_iter()
                .filter_map(|suits| {
                    let call = target.call(*level, Some(suits[0]), auction).filter(|call| priced(*call))?;
                    let eligible = when(&suits);
                    Some(bound(suits, call, eligible))
                })
                .collect(),
            Bids::Fixed { level, target, when } => target
                .call(*level, None, auction)
                .filter(|call| priced(*call))
                .map_or_else(Vec::new, |call| {
                    // Notrump with their suits stopped is bound to each suit
                    // of theirs, as a suited node over them would be, so
                    // discriminators can read the suit (a four-card major
                    // they haven't bid, say).
                    if self.extra.stops_their_suits && !view.opponent_suits.is_empty() {
                        view.opponent_suits.iter().map(|suit| bound(vec![*suit], call, when.clone())).collect()
                    } else {
                        vec![bound(Vec::new(), call, when.clone())]
                    }
                }),
        }
    }
}

/// Every combination of distinct suits, one from each slot, in slot order
fn bindings(slots: &[Vec<SuitRole>], view: &AuctionView<'_>) -> Vec<Vec<Suit>> {
    slots.iter().fold(vec![Vec::new()], |partial, roles| {
        let suits: Vec<Suit> = roles[0]
            .suits(view)
            .into_iter()
            .filter(|suit| roles[1..].iter().all(|role| role.suits(view).contains(suit)))
            .collect();
        let mut grown = Vec::new();
        for binding in partial {
            for suit in suits.iter().filter(|suit| !binding.contains(suit)) {
                let mut next = binding.clone();
                next.push(*suit);
                grown.push(next);
            }
        }
        grown
    })
}

impl NodeStart {
    /// Free-text notes on what this node means, for the system notes
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = notes.into();
        self
    }

    /// The one stage this node is written for: it's available nowhere else
    #[must_use]
    pub const fn stage(mut self, stage: Stage) -> Self {
        self.stage = Some(stage);
        self
    }

    /// Where this node can be used: a test of public information only
    ///
    /// That's the auction, and everything each seat's calls have proved, such
    /// as `role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 4)))`.
    #[must_use]
    pub fn available(mut self, available: Available) -> Self {
        self.available = available;
        self
    }

    /// Make this node generic over the suits a role names; each binds `suit`
    #[must_use]
    pub fn for_each_suit(self, suits: SuitRole) -> GenericStart {
        GenericStart {
            name: self.name,
            available: self.available,
            notes: self.notes,
            stage: self.stage,
            slots: vec![vec![suits]],
            binding: PhantomData,
        }
    }

    /// Bid this strain at this level
    #[must_use]
    pub fn bid(self, level: u8, strain: Strain) -> FixedNode {
        self.bid_at(Level::At(level), strain)
    }

    /// Bid this strain at the cheapest legal level, such as clubs over any notrump
    #[must_use]
    pub fn bid_cheapest(self, strain: Strain) -> FixedNode {
        self.bid_at(Level::Jump(0), strain)
    }

    /// Double
    #[must_use]
    pub fn double(self) -> FixedNode {
        self.make(Level::At(0), Target::Double)
    }

    /// Pass, on purpose, meaning this: it shares the position's pass
    #[must_use]
    pub fn pass(self, kind: PassKind) -> FixedNode {
        let mut node = self.make(Level::At(0), Target::Pass);
        node.extra.pass_kind = Some(kind);
        node
    }

    fn bid_at(self, level: Level, strain: Strain) -> FixedNode {
        self.make(level, Target::Fixed(strain))
    }

    fn make(self, level: Level, target: Target) -> FixedNode {
        FixedNode {
            name: self.name,
            available: self.available,
            notes: self.notes,
            forcing: None,
            pass_or_correct: false,
            artificial: false,
            toward: None,
            extra: Extra { stage: self.stage, ..Extra::default() },
            seen: None,
            level,
            target,
            when: never(),
        }
    }
}

impl<B: Grow> GenericStart<B> {
    /// Bind another suit, from another role, such as opener's suit beside a
    /// short suit; every binding has distinct suits
    #[must_use]
    pub fn with_suit(mut self, suits: SuitRole) -> GenericStart<B::Next> {
        self.slots.push(vec![suits]);
        GenericStart {
            name: self.name,
            available: self.available,
            notes: self.notes,
            stage: self.stage,
            slots: self.slots,
            binding: PhantomData,
        }
    }
}

impl<B: Binding> GenericStart<B> {
    /// Keep only the suits this role also names, such as unbid suits that are
    /// majors; it narrows the suit bound last
    #[must_use]
    pub fn within(mut self, suits: SuitRole) -> Self {
        self.slots.last_mut().expect("a generic node binds a suit").push(suits);
        self
    }

    /// Bid at this level, in the bound suit ([`SUIT`]) or a fixed strain
    #[must_use]
    pub fn bid(self, level: u8, target: impl Into<Target>) -> SuitedNode<B> {
        self.bid_at(Level::At(level), target.into())
    }

    /// Bid at the cheapest legal level, in the bound suit or another target
    #[must_use]
    pub fn bid_cheapest(self, target: impl Into<Target>) -> SuitedNode<B> {
        self.bid_at(Level::Jump(0), target.into())
    }

    /// Jump this many levels above the cheapest legal bid: 1 is a jump, 2 a double jump
    #[must_use]
    pub fn bid_jump(self, jumps: u8, target: impl Into<Target>) -> SuitedNode<B> {
        self.bid_at(Level::Jump(jumps), target.into())
    }

    /// Double, once per binding: a takeout double binding the opponents' suit, say
    #[must_use]
    pub fn double(self) -> SuitedNode<B> {
        self.bid_at(Level::At(0), Target::Double)
    }

    /// Pass on purpose, once per binding, meaning this: a penalty pass
    /// binding their suit, say
    #[must_use]
    pub fn pass(self, kind: PassKind) -> SuitedNode<B> {
        let mut node = self.bid_at(Level::At(0), Target::Pass);
        node.extra.pass_kind = Some(kind);
        node
    }

    fn bid_at(self, level: Level, target: Target) -> SuitedNode<B> {
        SuitedNode {
            name: self.name,
            available: self.available,
            notes: self.notes,
            forcing: None,
            pass_or_correct: false,
            artificial: false,
            toward: None,
            extra: Extra { stage: self.stage, ..Extra::default() },
            seen: None,
            slots: self.slots,
            level,
            target,
            when: Arc::new(|_| never()),
            discriminators: Vec::new(),
            binding: PhantomData,
        }
    }
}

impl<B: Binding> SuitedNode<B> {
    /// Free-text notes on what this node means, for the system notes
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = notes.into();
        self
    }

    /// Which hands may bid, for each binding: private information
    ///
    /// This reads the bidder's own hand.  Partnership facts, like combined
    /// HCP, may also appear: they combine this hand with partner's proofs.
    #[must_use]
    pub fn when(mut self, when: impl Fn(B) -> Pred + Send + Sync + 'static) -> Self {
        self.when = Arc::new(move |suits| when(B::from_suits(suits)));
        self
    }

    /// Which hands may bid, also reading public estimates: what the auction
    /// suggests partner and the opponents hold, and the call made
    ///
    /// For judgement rather than proof, like competing for a part score.
    /// It's ANDed with [`when`](Self::when), and still compiles to an exact
    /// set of this hand's states at each position.
    #[must_use]
    pub fn when_seen(mut self, seen: impl Fn(&AuctionView<'_>, B, Call) -> Pred + Send + Sync + 'static) -> Self {
        self.when = Arc::new(|_| always());
        self.seen = Some(Arc::new(move |view, suits, call| seen(view, B::from_suits(suits), call)));
        self
    }

    /// Choose between this node's suits with these, in order
    #[must_use]
    pub fn discriminate_suits(mut self, discriminators: Vec<SuitDiscriminator>) -> Self {
        self.discriminators.extend(discriminators);
        self
    }

    /// What this node's bids force partner to do
    #[must_use]
    pub const fn forcing(mut self, forcing: Forcing) -> Self {
        self.forcing = Some(forcing);
        self
    }

    /// Partner passes if this strain suits them, and otherwise corrects
    ///
    /// The checker proves it: partner, at their next turn, passes only with
    /// the bid's suit as one of their longest.
    #[must_use]
    pub const fn pass_or_correct(mut self) -> Self {
        self.pass_or_correct = true;
        self
    }

    /// Not made to play in its strain: a suit bid that doesn't promise 3+
    /// cards in the suit, or a notrump bid that doesn't promise a balanced hand
    ///
    /// The checker proves it, and lists bids that are artificial without saying so.
    #[must_use]
    pub const fn artificial(mut self) -> Self {
        self.artificial = true;
        self
    }

    /// Invite the goal: partner decides, and the checker proves every hand
    /// partner holds can
    #[must_use]
    pub const fn invites(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Invites, goal));
        self
    }

    /// Accept partner's invitation: the checker proves this hand has enough
    #[must_use]
    pub const fn accepts(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Accepts, goal));
        self
    }

    /// Bid the goal unasked: the checker proves this hand has enough
    #[must_use]
    pub const fn to_play(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::ToPlay, goal));
        self
    }

    /// Decline partner's invitation: stop below the goal
    #[must_use]
    pub const fn declines(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Declines, goal));
        self
    }

    /// Decline, correcting out of a bad suit into a better part score
    #[must_use]
    pub const fn escapes(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Escapes, goal));
        self
    }

    /// The one stage this node is written for: it's available nowhere else
    #[must_use]
    pub const fn stage(mut self, stage: Stage) -> Self {
        self.extra.stage = Some(stage);
        self
    }

    /// Still available once the opponents have bid or doubled over our side
    #[must_use]
    pub const fn contested(mut self) -> Self {
        self.extra.contested = true;
        self
    }

    /// A default HCP range, as over a one-level suit opening in the direct
    /// seat; the auction's [`Adjustments`] shift its minimum, and `cost` says
    /// what the call's level adds
    #[must_use]
    pub fn strength(mut self, range: impl core::ops::RangeBounds<u8>, cost: Cost) -> Self {
        self.extra.strength = Some(Strength::new(range, cost));
        self
    }

    /// An HCP range whose minimum moves with the price only, not the
    /// situation: answers like a competitive raise
    #[must_use]
    pub fn strength_priced(mut self, range: impl core::ops::RangeBounds<u8>, cost: Cost) -> Self {
        self.extra.strength = Some(Strength::priced(range, cost));
        self
    }

    /// An HCP range that moves whole with the price (maximum too), and not
    /// with the situation: answers sized relative to the level
    #[must_use]
    pub fn strength_band(mut self, range: impl core::ops::RangeBounds<u8>, cost: Cost) -> Self {
        self.extra.strength = Some(Strength::band(range, cost));
        self
    }

    /// Made to take the opponents' room, not to describe a good hand: only
    /// available while the opponents may hold game values (see
    /// [`Adjustments::preempt_needs`])
    #[must_use]
    pub const fn preemptive(mut self) -> Self {
        self.extra.preemptive = true;
        self
    }

    /// A game bid on shape (a 9+ fit and shortness) below the points bar:
    /// the goal checker doesn't judge its hands by points
    #[must_use]
    pub const fn shape_game(mut self) -> Self {
        self.extra.shape_game = true;
        self
    }

    /// Needs a stopper in every suit the opponents have bid, wherever it's bid
    #[must_use]
    pub const fn stops_their_suits(mut self) -> Self {
        self.extra.stops_their_suits = true;
        self
    }

    /// Reads key cards (the slam layer): positions where it's on offer
    /// are compiled in that layer, and its calls keep the line there
    #[must_use]
    pub const fn key_cards(mut self) -> Self {
        self.extra.key_cards = true;
        self
    }

    /// Reads controls (the slam layer): positions where it's on offer
    /// are compiled in that layer, and its calls keep the line there
    #[must_use]
    pub const fn controls(mut self) -> Self {
        self.extra.controls = true;
        self
    }
}

impl FixedNode {
    /// Free-text notes on what this node means, for the system notes
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = notes.into();
        self
    }

    /// Which hands may bid: private information
    ///
    /// This reads the bidder's own hand.  Partnership facts, like combined
    /// HCP, may also appear: they combine this hand with partner's proofs.
    #[must_use]
    pub fn when(mut self, when: Pred) -> Self {
        self.when = when;
        self
    }

    /// Which hands may bid, also reading public estimates and the call made
    /// (see [`SuitedNode::when_seen`]); it replaces [`when`](Self::when)
    #[must_use]
    pub fn when_seen(mut self, seen: impl Fn(&AuctionView<'_>, Call) -> Pred + Send + Sync + 'static) -> Self {
        self.when = always();
        self.seen = Some(Arc::new(move |view, _, call| seen(view, call)));
        self
    }

    /// What this node's bids force partner to do
    #[must_use]
    pub const fn forcing(mut self, forcing: Forcing) -> Self {
        self.forcing = Some(forcing);
        self
    }

    /// Partner passes if this strain suits them, and otherwise corrects
    ///
    /// The checker proves it: partner, at their next turn, passes only with
    /// the bid's suit as one of their longest.
    #[must_use]
    pub const fn pass_or_correct(mut self) -> Self {
        self.pass_or_correct = true;
        self
    }

    /// Not made to play in its strain: a suit bid that doesn't promise 3+
    /// cards in the suit, or a notrump bid that doesn't promise a balanced hand
    ///
    /// The checker proves it, and lists bids that are artificial without saying so.
    #[must_use]
    pub const fn artificial(mut self) -> Self {
        self.artificial = true;
        self
    }

    /// Invite the goal: partner decides, and the checker proves every hand
    /// partner holds can
    #[must_use]
    pub const fn invites(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Invites, goal));
        self
    }

    /// Accept partner's invitation: the checker proves this hand has enough
    #[must_use]
    pub const fn accepts(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Accepts, goal));
        self
    }

    /// Bid the goal unasked: the checker proves this hand has enough
    #[must_use]
    pub const fn to_play(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::ToPlay, goal));
        self
    }

    /// Decline partner's invitation: stop below the goal
    #[must_use]
    pub const fn declines(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Declines, goal));
        self
    }

    /// Decline, correcting out of a bad suit into a better part score
    #[must_use]
    pub const fn escapes(mut self, goal: Goal) -> Self {
        self.toward = Some((Toward::Escapes, goal));
        self
    }

    /// A book 3NT: a 3NT the system accepts as a known exception to the
    /// 3NT rules (the 2♣ opener's 5-4 minors, say).  It is still our 3NT
    /// game ([`our_notrump_game`](super::available::our_notrump_game)), but
    /// the stopper rule and the suspect-major report are to skip it.
    #[must_use]
    pub const fn book_game(mut self) -> Self {
        self.extra.book_game = true;
        self
    }

    /// The one stage this node is written for: it's available nowhere else
    #[must_use]
    pub const fn stage(mut self, stage: Stage) -> Self {
        self.extra.stage = Some(stage);
        self
    }

    /// Still available once the opponents have bid or doubled over our side
    #[must_use]
    pub const fn contested(mut self) -> Self {
        self.extra.contested = true;
        self
    }

    /// A default HCP range, as over a one-level suit opening in the direct
    /// seat; the auction's [`Adjustments`] shift its minimum, and `cost` says
    /// what the call's level adds
    #[must_use]
    pub fn strength(mut self, range: impl core::ops::RangeBounds<u8>, cost: Cost) -> Self {
        self.extra.strength = Some(Strength::new(range, cost));
        self
    }

    /// An HCP range whose minimum moves with the price only, not the
    /// situation: answers like a competitive raise
    #[must_use]
    pub fn strength_priced(mut self, range: impl core::ops::RangeBounds<u8>, cost: Cost) -> Self {
        self.extra.strength = Some(Strength::priced(range, cost));
        self
    }

    /// An HCP range that moves whole with the price (maximum too), and not
    /// with the situation: answers sized relative to the level
    #[must_use]
    pub fn strength_band(mut self, range: impl core::ops::RangeBounds<u8>, cost: Cost) -> Self {
        self.extra.strength = Some(Strength::band(range, cost));
        self
    }

    /// Made to take the opponents' room, not to describe a good hand: only
    /// available while the opponents may hold game values (see
    /// [`Adjustments::preempt_needs`])
    #[must_use]
    pub const fn preemptive(mut self) -> Self {
        self.extra.preemptive = true;
        self
    }

    /// Needs a stopper in every suit the opponents have bid, wherever it's bid
    #[must_use]
    pub const fn stops_their_suits(mut self) -> Self {
        self.extra.stops_their_suits = true;
        self
    }

    /// Reads key cards (the slam layer): positions where it's on offer
    /// are compiled in that layer, and its calls keep the line there
    #[must_use]
    pub const fn key_cards(mut self) -> Self {
        self.extra.key_cards = true;
        self
    }

    /// Reads controls (the slam layer): positions where it's on offer
    /// are compiled in that layer, and its calls keep the line there
    #[must_use]
    pub const fn controls(mut self) -> Self {
        self.extra.controls = true;
        self
    }

    /// A deliberate pass that only names the default pass where other bids
    /// are on offer, and never makes a position on its own: for passes
    /// everywhere in a large region (the messy auction), where recording
    /// every position would only label it
    #[must_use]
    pub const fn label(mut self) -> Self {
        self.extra.label = true;
        self
    }

    /// A deliberate pass that names the pass only where no bid is on offer
    /// and no other node names it (no development coded, say): a label that
    /// never names a pass beside other bids or passes
    #[must_use]
    pub const fn nothing_else(mut self) -> Self {
        self.extra.label = true;
        self.extra.nothing_else = true;
        self
    }
}

impl<B: Binding> From<SuitedNode<B>> for GenericNode {
    fn from(node: SuitedNode<B>) -> Self {
        Self {
            name: node.name,
            menu: None,
            available: node.available,
            notes: node.notes,
            forcing: node.forcing,
            pass_or_correct: node.pass_or_correct,
            artificial: node.artificial,
            toward: node.toward,
            extra: node.extra,
            seen: node.seen,
            bids: Bids::Generic {
                slots: node.slots,
                level: node.level,
                target: node.target,
                when: node.when,
                discriminators: node.discriminators,
            },
        }
    }
}

impl From<FixedNode> for GenericNode {
    fn from(node: FixedNode) -> Self {
        Self {
            name: node.name,
            menu: None,
            available: node.available,
            notes: node.notes,
            forcing: node.forcing,
            pass_or_correct: node.pass_or_correct,
            artificial: node.artificial,
            toward: node.toward,
            extra: node.extra,
            seen: node.seen,
            bids: Bids::Fixed {
                level: node.level,
                target: node.target,
                when: node.when,
            },
        }
    }
}

/// What a bid does to a sided fit in one suit
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitEffect {
    /// Partner's half was proven, and this bid proves mine: the fit is found
    Confirms,
    /// Partner's half is open, and this bid proves mine
    Proposes,
    /// This bid proves my half is short
    Denies,
}

/// A bid's effect on one sided fit, seen from the bidder's side
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FitAction {
    /// The suit
    pub suit: Suit,
    /// The sided fit, bidder's length first
    pub kind: SidedFit,
    /// What the bid does to it
    pub effect: FitEffect,
}

/// A generic node bound to one bid at one point in the auction
#[derive(Debug, Clone)]
pub struct Bound {
    /// The generic node it came from
    pub node: String,
    /// Whether its node only names the pass where other bids are on offer
    pub label: bool,
    /// What its pass means, for a pass node
    pub pass_kind: Option<PassKind>,
    /// Whether it names the pass only where no bid is on offer
    pub nothing_else: bool,
    /// The suits it was bound to, in order; none for a fixed bid
    pub suits: Vec<Suit>,
    /// The call
    pub call: Call,
    /// What its node forces partner to do, if anything
    pub forcing: Option<Forcing>,
    /// Whether its node is pass or correct
    pub pass_or_correct: bool,
    /// Whether its node is declared artificial
    pub artificial: bool,
    /// Which hands may make it
    pub eligible: Pred,
    /// What it does to each sided fit, from its eligibility and partner's proofs
    ///
    /// Filled in by the compiler, which knows what partner has shown.
    pub fits: Vec<FitAction>,
}

impl Bound {
    /// The first suit it was bound to: the one its bid is in, or shows
    #[must_use]
    pub fn suit(&self) -> Option<Suit> {
        self.suits.first().copied()
    }

    /// Whether this bid has this effect on some sided fit in one of these suits
    #[must_use]
    pub fn has_fit_effect(&self, effect: FitEffect, suits: &[Suit]) -> bool {
        self.fits.iter().any(|action| action.effect == effect && suits.contains(&action.suit))
    }
}

/// Spades and hearts
pub const MAJORS: [Suit; 2] = [Suit::Spades, Suit::Hearts];

/// A named property of a bid at a point in the auction, for ranking bids
#[derive(Clone)]
pub struct BidProperty {
    /// Name, for reports
    pub name: String,
    hands: Arc<dyn Fn(&Bound) -> Pred + Send + Sync>,
}

impl BidProperty {
    /// Create a property a bid either has or hasn't, whatever the hand
    #[must_use]
    pub fn new(name: impl Into<String>, test: impl Fn(&Bound) -> bool + Send + Sync + 'static) -> Self {
        Self::of_hands(name, move |bound| if test(bound) { always() } else { never() })
    }

    /// Create a property a bid has with some hands and not others
    #[must_use]
    pub fn of_hands(name: impl Into<String>, hands: impl Fn(&Bound) -> Pred + Send + Sync + 'static) -> Self {
        Self {
            name: name.into(),
            hands: Arc::new(hands),
        }
    }

    /// The hands with which this bid has the property
    #[must_use]
    pub fn hands(&self, bound: &Bound) -> Pred {
        (self.hands)(bound)
    }
}

/// The bid forces at least this much: `forcing(Forcing::OneRound)` holds for
/// game-forcing bids too
#[must_use]
pub fn forcing(at_least: Forcing) -> BidProperty {
    BidProperty::new(at_least.to_string(), move |bound| bound.forcing >= Some(at_least))
}

fn suit_list(suits: &[Suit]) -> String {
    suits.iter().map(ToString::to_string).collect::<Vec<_>>().join("/")
}

/// The bid confirms a fit partner proposed, in one of these suits
#[must_use]
pub fn confirms_fit(suits: &[Suit]) -> BidProperty {
    let suits = suits.to_vec();
    BidProperty::new(format!("confirms a {} fit", suit_list(&suits)), move |bound| {
        bound.has_fit_effect(FitEffect::Confirms, &suits)
    })
}

/// The bid proposes a fit partner can confirm, in one of these suits
#[must_use]
pub fn proposes_fit(suits: &[Suit]) -> BidProperty {
    let suits = suits.to_vec();
    BidProperty::new(format!("proposes a {} fit", suit_list(&suits)), move |bound| {
        bound.has_fit_effect(FitEffect::Proposes, &suits)
    })
}

type Beats = Arc<dyn Fn(&Bound, &Bound) -> Pred + Send + Sync>;

/// Which pairs of generic nodes a discriminator decides between
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Any two of these nodes
    Among(Vec<String>),
    /// One of the first nodes against one of the second
    Between(Vec<String>, Vec<String>),
    /// Any other node against one of these
    AnyOver(Vec<String>),
}

/// A named way of choosing between bids of different generic nodes
///
/// It decides only between the pairs of nodes its scope names, so every choice
/// between nodes is made on purpose.  It may have no opinion on some of those
/// pairs, as a ranking does between bids of equal rank.  Several discriminators
/// may cover one pair: they're tried in the order they're listed, and the first
/// with an opinion on a hand decides it.
#[derive(Clone)]
pub struct Discriminator {
    /// Name, for reports
    pub name: String,
    /// The pairs of generic nodes it decides between
    pub scope: Scope,
    beats: Beats,
}

fn names(nodes: &[&str]) -> Vec<String> {
    nodes.iter().map(ToString::to_string).collect()
}

impl Discriminator {
    /// Create a discriminator between any two of these nodes, from the hands
    /// preferring X to Y
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        nodes: &[&str],
        beats: impl Fn(&Bound, &Bound) -> Pred + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            scope: Scope::Among(names(nodes)),
            beats: Arc::new(beats),
        }
    }

    /// Between any two of these nodes, prefer the one listed first
    #[must_use]
    pub fn in_order(nodes: &[&str]) -> Self {
        let order = names(nodes);
        let rank = move |bound: &Bound| order.iter().position(|node| *node == bound.node);
        Self::new(nodes.join(" > "), nodes, move |x, y| {
            if rank(x) < rank(y) { always() } else { never() }
        })
    }

    /// Between any two of these nodes, prefer the bid with the earlier property
    ///
    /// A bid's rank is the first property it has, and one with none ranks last.
    /// Bids of equal rank are left for a later discriminator.
    #[must_use]
    pub fn ranked(name: &str, nodes: &[&str], properties: Vec<BidProperty>) -> Self {
        let order: Vec<String> = properties.iter().map(|property| property.name.clone()).collect();

        // X beats Y on a hand when X has some property and Y has none so far up.
        Self::new(format!("{name}: {}", order.join(" > ")), nodes, move |x, y| {
            any((0..properties.len())
                .map(|rank| {
                    let y_as_high = any(properties[..=rank].iter().map(|property| property.hands(y)).collect());
                    all(vec![properties[rank].hands(x), not(y_as_high)])
                })
                .collect())
        })
    }

    /// Prefer any of the first nodes to any of the second, deciding nothing else
    #[must_use]
    pub fn prefer(name: impl Into<String>, winners: &[&str], losers: &[&str]) -> Self {
        let preferred = names(winners);
        Self {
            name: name.into(),
            scope: Scope::Between(names(winners), names(losers)),
            beats: Arc::new(move |x, _| if preferred.contains(&x.node) { always() } else { never() }),
        }
    }

    /// These beat every node not named: for bids that come before anything
    /// else, like a slam ask
    #[must_use]
    pub fn first(name: impl Into<String>, winners: &[&str]) -> Self {
        let first = names(winners);
        Self {
            name: name.into(),
            scope: Scope::AnyOver(names(winners)),
            beats: Arc::new(move |x, _| if first.contains(&x.node) { always() } else { never() }),
        }
    }

    /// Every node not named beats these: for catch-alls that come last,
    /// like generic games
    #[must_use]
    pub fn last(name: impl Into<String>, losers: &[&str]) -> Self {
        let last = names(losers);
        Self {
            name: name.into(),
            scope: Scope::AnyOver(names(losers)),
            beats: Arc::new(move |x, _| if last.contains(&x.node) { never() } else { always() }),
        }
    }

    /// Rename this discriminator
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Whether this decides between bids of these two nodes
    #[must_use]
    pub fn covers(&self, a: &str, b: &str) -> bool {
        let has = |nodes: &[String], node: &str| nodes.iter().any(|n| n == node);
        match &self.scope {
            Scope::Among(nodes) => a != b && has(nodes, a) && has(nodes, b),
            Scope::Between(winners, losers) => {
                (has(winners, a) && has(losers, b)) || (has(winners, b) && has(losers, a))
            }
            Scope::AnyOver(losers) => has(losers, a) != has(losers, b),
        }
    }

    /// The hands preferring X to Y
    #[must_use]
    pub fn beats(&self, x: &Bound, y: &Bound) -> Pred {
        (self.beats)(x, y)
    }
}

/// A system as authored: generic nodes and the discriminators between them
#[derive(Clone, Default)]
pub struct Authored {
    /// Every generic node
    pub nodes: Vec<GenericNode>,
    /// Every discriminator between nodes
    pub discriminators: Vec<Discriminator>,
    /// How precisely the system judges its goals
    pub margin: Margin,
    /// How the auction shifts competitive strength
    pub adjustments: Adjustments,
}

impl Authored {
    /// A system of these nodes and discriminators, judging goals with the default margin
    #[must_use]
    pub fn new(nodes: Vec<GenericNode>, discriminators: Vec<Discriminator>) -> Self {
        Self {
            nodes,
            discriminators,
            margin: Margin::default(),
            adjustments: Adjustments::default(),
        }
    }

    /// What game values need here: accepting partner's invitation needs less
    /// than bidding game unasked, and the margins can lower either
    #[must_use]
    pub fn game_bar(&self, view: &AuctionView<'_>) -> GameBar {
        self.margin.game_bar(view, view.partner_invited())
    }

    /// This system with another's nodes and discriminators added: a
    /// convention, say, as a package
    #[must_use]
    pub fn with(mut self, other: Self) -> Self {
        self.nodes.extend(other.nodes);
        self.discriminators.extend(other.discriminators);
        self.margin.wider_for_passing.extend(other.margin.wider_for_passing);
        self.margin.wider_for_bidding.extend(other.margin.wider_for_bidding);
        self.margin.without_room.extend(other.margin.without_room);
        self
    }

    /// The name of every discriminator: suit ones as `node: name`
    #[must_use]
    pub fn discriminator_names(&self) -> Vec<String> {
        let suits = self.nodes.iter().flat_map(|node| {
            node.suit_discriminators()
                .iter()
                .map(move |discriminator| format!("{}: {}", node.menu(), discriminator.name))
        });
        let mut names: Vec<String> = Vec::new();
        for name in suits.chain(self.discriminators.iter().map(|discriminator| discriminator.name.clone())) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The same system without one discriminator, named as in
    /// [`discriminator_names`](Self::discriminator_names)
    #[must_use]
    pub fn without_discriminator(&self, name: &str) -> Self {
        let mut authored = self.clone();
        authored.discriminators.retain(|discriminator| discriminator.name != name);
        authored.nodes = authored
            .nodes
            .into_iter()
            .map(|node| match name.strip_prefix(&format!("{}: ", node.menu())) {
                Some(suit_discriminator) => node.without_suit_discriminator(suit_discriminator),
                None => node,
            })
            .collect();
        authored
    }

    /// The same system with no discriminators at all
    #[must_use]
    pub fn without_discriminators(&self) -> Self {
        self.discriminator_names()
            .iter()
            .fold(self.clone(), |authored, name| authored.without_discriminator(name))
    }
}
