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

use super::available::Available;
use super::view::AuctionView;
use crate::abstractions::fit::SidedFit;
use crate::abstractions::vocabulary::longer;
use crate::constraint::{Pred, all, always, any, never, not};
use contract_bridge::auction::{Auction, Call};
use contract_bridge::{Bid, Strain, Suit};
use std::sync::Arc;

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
        };
        suits.sort_unstable_by(|a, b| b.cmp(a));
        suits
    }
}

/// A named way of choosing between two suits of one node
///
/// It only ever sees suits, never notrump, and only applies within a node.
#[derive(Clone)]
pub struct SuitDiscriminator {
    /// Name, for reports
    pub name: String,
    prefers: Arc<dyn Fn(Suit, Suit) -> Pred + Send + Sync>,
}

impl SuitDiscriminator {
    /// Create a suit discriminator from the hands preferring X to Y
    #[must_use]
    pub fn new(name: impl Into<String>, prefers: impl Fn(Suit, Suit) -> Pred + Send + Sync + 'static) -> Self {
        Self {
            name: name.into(),
            prefers: Arc::new(prefers),
        }
    }

    /// The hands preferring X to Y
    #[must_use]
    pub fn prefers(&self, x: Suit, y: Suit) -> Pred {
        (self.prefers)(x, y)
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
}

/// Longest suit first; with equal length, the higher-ranking
#[must_use]
pub fn longest_then_higher() -> Vec<SuitDiscriminator> {
    vec![SuitDiscriminator::longest(), SuitDiscriminator::higher_ranking()]
}

type SuitPred = Arc<dyn Fn(Suit) -> Pred + Send + Sync>;

/// The strain a generic node bids: its generic suit, or a fixed strain
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Whichever suit the node is bound to
    TheSuit,
    /// Always this strain
    Fixed(Strain),
}

/// The suit a generic node is bound to, for use in [`GenericStart::bid`]
pub const SUIT: Target = Target::TheSuit;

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

/// What a generic node bids, and which hands may bid it
#[derive(Clone)]
enum Bids {
    /// One bid per suit a role names
    Generic {
        suits: Vec<SuitRole>,
        level: Level,
        target: Target,
        when: SuitPred,
        discriminators: Vec<SuitDiscriminator>,
    },
    /// A single bid
    Fixed { level: u8, strain: Strain, when: Pred },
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
    available: Available,
    notes: String,
    forcing: Option<Forcing>,
    bids: Bids,
}

/// A generic node before its bid is chosen
pub struct NodeStart {
    name: String,
    available: Available,
    notes: String,
}

/// A generic node over some suits, before its bid is chosen
pub struct GenericStart {
    name: String,
    available: Available,
    notes: String,
    suits: Vec<SuitRole>,
}

/// A generic node bidding once per suit, so it can discriminate between them
pub struct SuitedNode {
    name: String,
    available: Available,
    notes: String,
    forcing: Option<Forcing>,
    suits: Vec<SuitRole>,
    level: Level,
    target: Target,
    when: SuitPred,
    discriminators: Vec<SuitDiscriminator>,
}

/// A generic node making one fixed bid
pub struct FixedNode {
    name: String,
    available: Available,
    notes: String,
    forcing: Option<Forcing>,
    level: u8,
    strain: Strain,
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
        }
    }

    /// Whether this node is available at this point in the auction
    #[must_use]
    pub fn is_available(&self, view: &AuctionView<'_>) -> bool {
        self.available.holds(view)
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
    pub(super) fn bind(&self, view: &AuctionView<'_>, auction: &Auction) -> Vec<Bound> {
        let bound = |suit, level, strain, eligible| {
            let call = Call::Bid(Bid::new(level, strain));
            auction.can_push(call).is_ok().then(|| Bound {
                node: self.name.clone(),
                suit,
                call,
                eligible,
                fits: Vec::new(),
            })
        };

        match &self.bids {
            Bids::Generic { suits, level, target, when, .. } => suits[0]
                .suits(view)
                .into_iter()
                .filter(|suit| suits[1..].iter().all(|role| role.suits(view).contains(suit)))
                .filter_map(|suit| {
                    let strain = match target {
                        Target::TheSuit => suit.into(),
                        Target::Fixed(strain) => *strain,
                    };
                    let level = match level {
                        Level::At(level) => *level,
                        Level::Jump(jumps) => {
                            let legal = |level: &u8| auction.can_push(Call::Bid(Bid::new(*level, strain))).is_ok();
                            (1..=7).find(legal)? + jumps
                        }
                    };
                    (level <= 7).then(|| bound(Some(suit), level, strain, when(suit)))?
                })
                .collect(),
            Bids::Fixed { level, strain, when } => {
                bound(None, *level, *strain, when.clone()).into_iter().collect()
            }
        }
    }
}

impl NodeStart {
    /// Free-text notes on what this node means, for the system notes
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = notes.into();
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
            suits: vec![suits],
        }
    }

    /// Bid this strain at this level
    #[must_use]
    pub fn bid(self, level: u8, strain: Strain) -> FixedNode {
        FixedNode {
            name: self.name,
            available: self.available,
            notes: self.notes,
            forcing: None,
            level,
            strain,
            when: never(),
        }
    }
}

impl GenericStart {
    /// Keep only the suits this role also names, such as unbid suits that are majors
    #[must_use]
    pub fn within(mut self, suits: SuitRole) -> Self {
        self.suits.push(suits);
        self
    }

    /// Bid at this level, in the bound suit ([`SUIT`]) or a fixed strain
    #[must_use]
    pub fn bid(self, level: u8, target: impl Into<Target>) -> SuitedNode {
        self.bid_at(Level::At(level), target.into())
    }

    /// Jump this many levels above the cheapest legal bid: 1 is a jump, 2 a double jump
    #[must_use]
    pub fn bid_jump(self, jumps: u8, target: impl Into<Target>) -> SuitedNode {
        self.bid_at(Level::Jump(jumps), target.into())
    }

    fn bid_at(self, level: Level, target: Target) -> SuitedNode {
        SuitedNode {
            name: self.name,
            available: self.available,
            notes: self.notes,
            forcing: None,
            suits: self.suits,
            level,
            target,
            when: Arc::new(|_| never()),
            discriminators: Vec::new(),
        }
    }
}

impl SuitedNode {
    /// Free-text notes on what this node means, for the system notes
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = notes.into();
        self
    }

    /// Which hands may bid, for each suit: private information
    ///
    /// This reads the bidder's own hand.  Partnership facts, like combined
    /// HCP, may also appear: they combine this hand with partner's proofs.
    #[must_use]
    pub fn when(mut self, when: impl Fn(Suit) -> Pred + Send + Sync + 'static) -> Self {
        self.when = Arc::new(when);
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

    /// What this node's bids force partner to do
    #[must_use]
    pub const fn forcing(mut self, forcing: Forcing) -> Self {
        self.forcing = Some(forcing);
        self
    }
}

impl From<SuitedNode> for GenericNode {
    fn from(node: SuitedNode) -> Self {
        Self {
            name: node.name,
            available: node.available,
            notes: node.notes,
            forcing: node.forcing,
            bids: Bids::Generic {
                suits: node.suits,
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
            available: node.available,
            notes: node.notes,
            forcing: node.forcing,
            bids: Bids::Fixed {
                level: node.level,
                strain: node.strain,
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
    /// The suit it was bound to, if any
    pub suit: Option<Suit>,
    /// The call
    pub call: Call,
    /// Which hands may make it
    pub eligible: Pred,
    /// What it does to each sided fit, from its eligibility and partner's proofs
    ///
    /// Filled in by the compiler, which knows what partner has shown.
    pub fits: Vec<FitAction>,
}

impl Bound {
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
}

impl Authored {
    /// The name of every discriminator: suit ones as `node: name`
    #[must_use]
    pub fn discriminator_names(&self) -> Vec<String> {
        let suits = self.nodes.iter().flat_map(|node| {
            node.suit_discriminators()
                .iter()
                .map(move |discriminator| format!("{}: {}", node.name, discriminator.name))
        });
        suits
            .chain(self.discriminators.iter().map(|discriminator| discriminator.name.clone()))
            .collect()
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
            .map(|node| match name.strip_prefix(&format!("{}: ", node.name)) {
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
