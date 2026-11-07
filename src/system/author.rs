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
use crate::abstractions::vocabulary::longer;
use crate::constraint::{Pred, always, never};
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
}

impl SuitRole {
    /// The suits this names here, highest first
    #[must_use]
    pub fn suits(self, view: &AuctionView<'_>) -> Vec<Suit> {
        let is_major = |suit: &Suit| matches!(suit, Suit::Hearts | Suit::Spades);
        let mut suits: Vec<Suit> = match self {
            Self::Any => Suit::DESC.to_vec(),
            Self::Major => Suit::DESC.into_iter().filter(is_major).collect(),
            Self::Minor => Suit::DESC.into_iter().filter(|suit| !is_major(suit)).collect(),
            Self::Own => view.own_suits.clone(),
            Self::Partner => view.partner_suits.clone(),
            Self::Opponent => view.opponent_suits.clone(),
            Self::Unbid => view.unbid_suits(),
            Self::OpeningSuit => view.opening.and_then(|bid| bid.strain.suit()).into_iter().collect(),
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

/// What a generic node bids, and which hands may bid it
#[derive(Clone)]
enum Bids {
    /// One bid per suit a role names
    Generic {
        suits: SuitRole,
        level: u8,
        target: Target,
        when: SuitPred,
        discriminators: Vec<SuitDiscriminator>,
    },
    /// A single bid
    Fixed { level: u8, strain: Strain, when: Pred },
}

/// One bidding decision, written once and available wherever it applies
#[derive(Clone)]
pub struct GenericNode {
    /// Name, for reports and discriminators
    pub name: String,
    available: Available,
    notes: String,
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
    suits: SuitRole,
}

/// A generic node bidding once per suit, so it can discriminate between them
pub struct SuitedNode {
    name: String,
    available: Available,
    notes: String,
    suits: SuitRole,
    level: u8,
    target: Target,
    when: SuitPred,
    discriminators: Vec<SuitDiscriminator>,
}

/// A generic node making one fixed bid
pub struct FixedNode {
    name: String,
    available: Available,
    notes: String,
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
            })
        };

        match &self.bids {
            Bids::Generic { suits, level, target, when, .. } => suits
                .suits(view)
                .into_iter()
                .filter_map(|suit| {
                    let strain = match target {
                        Target::TheSuit => suit.into(),
                        Target::Fixed(strain) => *strain,
                    };
                    bound(Some(suit), *level, strain, when(suit))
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
            suits,
        }
    }

    /// Bid this strain at this level
    #[must_use]
    pub fn bid(self, level: u8, strain: Strain) -> FixedNode {
        FixedNode {
            name: self.name,
            available: self.available,
            notes: self.notes,
            level,
            strain,
            when: never(),
        }
    }
}

impl GenericStart {
    /// Bid at this level, in the bound suit ([`SUIT`]) or a fixed strain
    #[must_use]
    pub fn bid(self, level: u8, target: impl Into<Target>) -> SuitedNode {
        SuitedNode {
            name: self.name,
            available: self.available,
            notes: self.notes,
            suits: self.suits,
            level,
            target: target.into(),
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
}

impl From<SuitedNode> for GenericNode {
    fn from(node: SuitedNode) -> Self {
        Self {
            name: node.name,
            available: node.available,
            notes: node.notes,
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
            bids: Bids::Fixed {
                level: node.level,
                strain: node.strain,
                when: node.when,
            },
        }
    }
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
}

type Beats = Arc<dyn Fn(&Bound, &Bound) -> Pred + Send + Sync>;

/// A named way of choosing between bids of different generic nodes
///
/// It may only decide between the nodes it names.
#[derive(Clone)]
pub struct Discriminator {
    /// Name, for reports
    pub name: String,
    /// The generic nodes it may decide between
    pub nodes: Vec<String>,
    beats: Beats,
}

impl Discriminator {
    /// Create a discriminator from the hands preferring X to Y
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        nodes: &[&str],
        beats: impl Fn(&Bound, &Bound) -> Pred + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            nodes: nodes.iter().map(ToString::to_string).collect(),
            beats: Arc::new(beats),
        }
    }

    /// Between any two of these nodes, prefer the one listed first
    #[must_use]
    pub fn in_order(nodes: &[&str]) -> Self {
        let order: Vec<String> = nodes.iter().map(ToString::to_string).collect();
        let rank = move |bound: &Bound| order.iter().position(|node| *node == bound.node);
        Self::new(nodes.join(" > "), nodes, move |x, y| {
            if rank(x) < rank(y) { always() } else { never() }
        })
    }

    /// Whether this may decide between bids of these two nodes
    #[must_use]
    pub fn covers(&self, a: &str, b: &str) -> bool {
        a != b && self.nodes.iter().any(|node| node == a) && self.nodes.iter().any(|node| node == b)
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
