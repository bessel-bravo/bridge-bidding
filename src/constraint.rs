//! Predicates over abstractions: what rules are written in.
//!
//! A predicate can be evaluated on one hand, turned into the exact set of
//! states it covers, and printed.  Those three readings all come from the one
//! definition, so a rule's choice, proof, and explanation can't disagree.

use crate::abstractions::abstraction::Abstraction;
use crate::abstractions::knowledge::{PairFact, Status};
use crate::abstractions::state::{HandState, StateSet, Universe};
use core::fmt;
use std::sync::Arc;

/// An abstraction stored by its name and classes, and found again in the
/// vocabulary: its classifier is code, so only the vocabulary can supply it
mod by_name {
    use super::Abstraction;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(abstraction: &Arc<Abstraction>, serializer: S) -> Result<S::Ok, S::Error> {
        (&abstraction.name, &abstraction.classes).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Arc<Abstraction>, D::Error> {
        let (name, classes) = <(String, Vec<String>)>::deserialize(deserializer)?;
        crate::abstractions::vocabulary::find(&name)
            .filter(|found| found.classes == classes)
            .ok_or_else(|| serde::de::Error::custom(format!("no abstraction {name} with these classes")))
    }
}

/// One predicate on disk, its parts by their place in the pool
/// ([`crate::cache`]): predicates repeat across rules, so each is stored once
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) enum Node {
    Classes {
        #[serde(with = "by_name")]
        abstraction: Arc<Abstraction>,
        classes: Vec<usize>,
        label: String,
    },
    All(Vec<u32>),
    Any(Vec<u32>),
    Not(u32),
    Named { name: String, definition: u32 },
    Partnership { fact: PairFact, status: Status },
}

impl Node {
    /// The node for a predicate, its parts pooled
    pub(crate) fn of(pred: &Pred, pool: &mut impl FnMut(&Pred) -> u32) -> Self {
        match pred {
            Pred::Classes { abstraction, classes, label } => {
                Self::Classes { abstraction: abstraction.clone(), classes: classes.clone(), label: label.clone() }
            }
            Pred::All(parts) => Self::All(parts.iter().map(&mut *pool).collect()),
            Pred::Any(parts) => Self::Any(parts.iter().map(&mut *pool).collect()),
            Pred::Not(part) => Self::Not(pool(part)),
            Pred::Named { name, definition } => Self::Named { name: name.clone(), definition: pool(definition) },
            Pred::Partnership { fact, status } => Self::Partnership { fact: *fact, status: *status },
        }
    }

    /// The predicate again, its parts read from the pool
    pub(crate) fn pred(self, pool: &impl Fn(u32) -> Option<Pred>) -> Option<Pred> {
        Some(match self {
            Self::Classes { abstraction, classes, label } => Pred::Classes { abstraction, classes, label },
            Self::All(parts) => all(parts.into_iter().map(pool).collect::<Option<_>>()?),
            Self::Any(parts) => any(parts.into_iter().map(pool).collect::<Option<_>>()?),
            Self::Not(part) => not(pool(part)?),
            Self::Named { name, definition } => named(name, pool(definition)?),
            Self::Partnership { fact, status } => Pred::Partnership { fact, status },
        })
    }
}

impl serde::Serialize for Pred {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        crate::cache::pool::pred_index(self).map_err(serde::ser::Error::custom)?.serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for Pred {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::cache::pool::pred_at(u32::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// A statement about a hand
///
/// Parts are shared, so a clone costs a pointer: a rule names every rival's
/// condition, and compiling combines the same conditions at every position.
#[derive(Debug, Clone)]
pub enum Pred {
    /// The hand falls in one of these classes of an abstraction
    Classes {
        /// The abstraction
        abstraction: Arc<Abstraction>,
        /// Indices of the accepted classes
        classes: Vec<usize>,
        /// How to print this predicate
        label: String,
    },
    /// Every part holds
    All(Arc<Vec<Self>>),
    /// Some part holds
    Any(Arc<Vec<Self>>),
    /// The part does not hold
    Not(Arc<Self>),
    /// A derived abstraction: a name for a definition in other abstractions
    ///
    /// It evaluates through its definition, so it adds nothing to prove.
    Named {
        /// How to print this predicate
        name: String,
        /// What it means
        definition: Arc<Self>,
    },
    /// A partnership fact has this status, given this hand and what partner
    /// has shown
    ///
    /// It mixes this hand, which is private, with partner's proofs, which are
    /// public, so it must be [resolved](Pred::resolve) against partner's
    /// possible hands before it can be evaluated.  Facts about partner alone
    /// are public, so they belong in a node's availability instead.
    Partnership {
        /// The fact
        fact: PairFact,
        /// The status wanted
        status: Status,
    },
}

impl Pred {
    /// Create a predicate accepting some classes of an abstraction
    #[must_use]
    pub const fn classes(abstraction: Arc<Abstraction>, classes: Vec<usize>, label: String) -> Self {
        Self::Classes {
            abstraction,
            classes,
            label,
        }
    }

    /// Whether a hand satisfies this
    ///
    /// # Panics
    ///
    /// When the predicate refers to partner and hasn't been resolved.
    #[must_use]
    pub fn holds(&self, state: &HandState) -> bool {
        match self {
            Self::Classes {
                abstraction,
                classes,
                ..
            } => abstraction.classify(state).is_some_and(|class| classes.contains(&class)),
            Self::All(parts) => parts.iter().all(|part| part.holds(state)),
            Self::Any(parts) => parts.iter().any(|part| part.holds(state)),
            Self::Not(part) => !part.holds(state),
            Self::Named { definition, .. } => definition.holds(state),
            Self::Partnership { .. } => {
                panic!("resolve facts about partner before evaluating: {self}")
            }
        }
    }

    /// Replace facts about partner with facts about this hand, given what
    /// partner can hold
    #[must_use]
    pub fn resolve(&self, partner: &StateSet, universe: &Universe) -> Self {
        if !self.mentions_partner() {
            return self.clone();
        }
        self.resolve_with(universe.summary(partner).as_ref())
    }

    /// [`resolve`](Self::resolve) with partner's summary already worked out
    /// (once per position, for many predicates)
    #[must_use]
    pub fn resolve_summarised(&self, partner: Option<&crate::abstractions::state::Summary>) -> Self {
        self.resolve_with(partner)
    }

    /// Whether this refers to partner anywhere
    #[must_use]
    pub fn mentions_partner(&self) -> bool {
        match self {
            Self::Classes { .. } => false,
            Self::All(parts) | Self::Any(parts) => parts.iter().any(Self::mentions_partner),
            Self::Not(part) => part.mentions_partner(),
            Self::Named { definition, .. } => definition.mentions_partner(),
            Self::Partnership { .. } => true,
        }
    }

    /// Resolve against partner's summary, worked out once
    fn resolve_with(&self, partner: Option<&crate::abstractions::state::Summary>) -> Self {
        // What doesn't mention partner stays shared.
        if !self.mentions_partner() {
            return self.clone();
        }
        match self {
            Self::Classes { .. } => self.clone(),
            Self::All(parts) => all(parts.iter().map(|part| part.resolve_with(partner)).collect()),
            Self::Any(parts) => any(parts.iter().map(|part| part.resolve_with(partner)).collect()),
            Self::Not(part) => not(part.resolve_with(partner)),
            Self::Named { name, definition } => named(name.clone(), definition.resolve_with(partner)),
            Self::Partnership { fact, status } => match partner {
                Some(summary) => fact.condition(*status, summary),
                None => never(),
            },
        }
    }

    /// Set the game-values bar: game values become facts about combined HCP
    #[must_use]
    pub fn with_game_bar(&self, bar: crate::system::goal::GameBar) -> Self {
        use crate::abstractions::knowledge::PairFact;
        match self {
            Self::Classes { .. } => self.clone(),
            Self::All(parts) => all(parts.iter().map(|part| part.with_game_bar(bar)).collect()),
            Self::Any(parts) => any(parts.iter().map(|part| part.with_game_bar(bar)).collect()),
            Self::Not(part) => not(part.with_game_bar(bar)),
            Self::Named { name, definition } => named(name.clone(), definition.with_game_bar(bar)),
            Self::Partnership { fact: PairFact::GameValues, status: Status::Proven } => game_values_at(bar),
            Self::Partnership { fact: PairFact::GameValues, status } => {
                panic!("game values can only be asked for as proven, not {status}")
            }
            Self::Partnership { .. } => self.clone(),
        }
    }

    /// The exact set of states satisfying this
    #[must_use]
    ///
    /// Worked out as set operations over each abstraction's cached classes,
    /// which agrees with [`Pred::holds`] state by state.
    pub fn set(&self, universe: &Universe) -> StateSet {
        Arc::unwrap_or_clone(self.shared_set(universe))
    }

    /// [`set`](Self::set), shared with the universe's cache where it's one
    fn shared_set(&self, universe: &Universe) -> Arc<StateSet> {
        match self {
            Self::Classes { abstraction, classes, .. } => universe.class_union(abstraction, classes),
            Self::All(parts) => {
                let Some((first, rest)) = parts.split_first() else { return Arc::new(universe.all()) };
                let mut hands = first.shared_set(universe);
                for part in rest {
                    if hands.is_empty() {
                        break;
                    }
                    hands = Arc::new(hands.and(&part.shared_set(universe)));
                }
                hands
            }
            Self::Any(parts) => Arc::new(parts.iter().fold(universe.none(), |hands, part| hands.or(&part.shared_set(universe)))),
            Self::Not(part) => Arc::new(universe.all().minus(&part.shared_set(universe))),
            Self::Named { definition, .. } => definition.shared_set(universe),
            Self::Partnership { .. } => {
                panic!("resolve facts about partner before evaluating: {self}")
            }
        }
    }

    /// The states of a set satisfying this: `hands.and(&self.set(universe))`,
    /// worked out from the set's own states when it has few
    #[must_use]
    pub fn within(&self, universe: &Universe, hands: &StateSet) -> StateSet {
        if !hands.is_sparse() {
            return hands.and(&self.shared_set(universe));
        }
        match self {
            Self::Classes { abstraction, classes, .. } => {
                let sets = universe.class_sets(abstraction);
                hands.filtered(|index| classes.iter().any(|&class| sets[class].contains(index)))
            }
            Self::All(parts) => {
                let mut kept = hands.clone();
                for part in parts.iter() {
                    if kept.is_empty() {
                        break;
                    }
                    kept = part.within(universe, &kept);
                }
                kept
            }
            Self::Any(parts) => parts.iter().fold(universe.none(), |kept, part| kept.or(&part.within(universe, hands))),
            Self::Not(part) => hands.minus(&part.within(universe, hands)),
            Self::Named { definition, .. } => definition.within(universe, hands),
            Self::Partnership { .. } => {
                panic!("resolve facts about partner before evaluating: {self}")
            }
        }
    }

    /// Replace every derived abstraction with its definition
    #[must_use]
    pub fn expand(&self) -> Self {
        match self {
            Self::Classes { .. } => self.clone(),
            Self::All(parts) => all(parts.iter().map(Self::expand).collect()),
            Self::Any(parts) => any(parts.iter().map(Self::expand).collect()),
            Self::Not(part) => not(part.expand()),
            Self::Named { definition, .. } => definition.expand(),
            Self::Partnership { .. } => self.clone(),
        }
    }

    fn is_always(&self) -> bool {
        matches!(self, Self::All(parts) if parts.is_empty())
    }

    fn is_never(&self) -> bool {
        matches!(self, Self::Any(parts) if parts.is_empty())
    }

    /// Push negations inward, flatten nesting, and drop constants and repeats
    fn normalize(self) -> Self {
        match self {
            Self::Not(part) => match Arc::unwrap_or_clone(part) {
                Self::Not(inner) => Arc::unwrap_or_clone(inner).normalize(),
                Self::All(parts) => any(Arc::unwrap_or_clone(parts).into_iter().map(not).collect()).normalize(),
                Self::Any(parts) => all(Arc::unwrap_or_clone(parts).into_iter().map(not).collect()).normalize(),
                leaf => not(leaf),
            },
            Self::All(parts) => {
                let mut flat = Vec::new();
                for part in Arc::unwrap_or_clone(parts).into_iter().map(Self::normalize) {
                    match part {
                        Self::All(inner) => flat.extend(Arc::unwrap_or_clone(inner)),
                        part if part.is_never() => return never(),
                        part => flat.push(part),
                    }
                }
                collapse(flat, all)
            }
            Self::Any(parts) => {
                let mut flat = Vec::new();
                for part in Arc::unwrap_or_clone(parts).into_iter().map(Self::normalize) {
                    match part {
                        Self::Any(inner) => flat.extend(Arc::unwrap_or_clone(inner)),
                        part if part.is_always() => return always(),
                        part => flat.push(part),
                    }
                }
                collapse(flat, any)
            }
            leaf => leaf,
        }
    }

    /// This predicate with one part removed, for each part at any depth
    fn variants(&self) -> Vec<Self> {
        match self {
            Self::All(parts) => variants_of(parts, all),
            Self::Any(parts) => variants_of(parts, any),
            Self::Not(part) => part.variants().into_iter().map(not).collect(),
            Self::Classes { .. }
            | Self::Named { .. }
            | Self::Partnership { .. } => Vec::new(),
        }
    }

    /// Remove every part `keeps` allows, leaving the smallest form found
    ///
    /// `keeps` decides whether a candidate still means what's needed, so the
    /// result is exact however the search goes.  Only its size is best effort.
    #[must_use]
    pub fn simplify(self, keeps: impl Fn(&Self) -> bool) -> Self {
        let mut pred = self.normalize();

        while let Some(smaller) = pred
            .variants()
            .into_iter()
            .map(Self::normalize)
            .find(|candidate| keeps(candidate))
        {
            pred = smaller;
        }
        pred
    }
}

fn collapse(parts: Vec<Pred>, wrap: fn(Vec<Pred>) -> Pred) -> Pred {
    let mut seen = Vec::new();
    let mut unique = Vec::new();

    for part in parts {
        let text = part.to_string();
        if !seen.contains(&text) {
            seen.push(text);
            unique.push(part);
        }
    }
    if unique.len() == 1 {
        return unique.remove(0);
    }
    wrap(unique)
}

fn variants_of(parts: &[Pred], wrap: fn(Vec<Pred>) -> Pred) -> Vec<Pred> {
    let mut variants = Vec::new();

    for index in 0..parts.len() {
        let mut without = parts.to_vec();
        without.remove(index);
        variants.push(wrap(without));
    }
    for (index, part) in parts.iter().enumerate() {
        for variant in part.variants() {
            let mut replaced = parts.to_vec();
            replaced[index] = variant;
            variants.push(wrap(replaced));
        }
    }
    variants
}

/// Every part holds
#[must_use]
pub fn all(parts: Vec<Pred>) -> Pred {
    Pred::All(Arc::new(parts))
}

/// Some part holds
#[must_use]
pub fn any(parts: Vec<Pred>) -> Pred {
    Pred::Any(Arc::new(parts))
}

/// The part does not hold
#[must_use]
pub fn not(part: Pred) -> Pred {
    Pred::Not(Arc::new(part))
}

/// Every hand
#[must_use]
pub fn always() -> Pred {
    all(Vec::new())
}

/// No hand
#[must_use]
pub fn never() -> Pred {
    any(Vec::new())
}

/// Game values under this bar, as facts about combined HCP
#[must_use]
pub fn game_values_at(bar: crate::system::goal::GameBar) -> Pred {
    let proven = |hcp| partnership(PairFact::CombinedPoints(hcp), Status::Proven);
    let mut ways = vec![proven(bar.proven)];
    if let Some((low, possible)) = bar.with_room {
        ways.push(all(vec![proven(low), not(partnership(PairFact::CombinedPoints(possible), Status::Denied))]));
    }
    named("game values", any(ways))
}

/// A partnership fact with this status
#[must_use]
pub const fn partnership(fact: PairFact, status: Status) -> Pred {
    Pred::Partnership { fact, status }
}

/// Name a definition, making a derived abstraction
#[must_use]
pub fn named(name: impl Into<String>, definition: Pred) -> Pred {
    Pred::Named {
        name: name.into(),
        definition: Arc::new(definition),
    }
}

fn join(f: &mut fmt::Formatter<'_>, parts: &[Pred], separator: &str) -> fmt::Result {
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            f.write_str(separator)?;
        }
        match part {
            Pred::All(_) | Pred::Any(_) => write!(f, "({part})")?,
            _ => write!(f, "{part}")?,
        }
    }
    Ok(())
}

impl fmt::Display for Pred {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Classes { label, .. } => f.write_str(label),
            Self::Named { name, .. } => f.write_str(name),
            Self::Partnership { fact, status } => write!(f, "{fact} {status}"),
            Self::All(parts) if parts.is_empty() => f.write_str("any hand"),
            Self::Any(parts) if parts.is_empty() => f.write_str("no hand"),
            Self::All(parts) => join(f, parts, ", "),
            Self::Any(parts) => join(f, parts, " or "),
            Self::Not(part) => write!(f, "not ({part})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstractions::private::ShapeClass;
    use crate::abstractions::vocabulary::{points, shape};

    #[test]
    fn sets_agree_with_holding_state_by_state() {
        use crate::abstractions::vocabulary::{at_least, stopper};
        use contract_bridge::Suit;
        let universe = Universe::new();
        let preds = [
            points(12..=14),
            not(shape(ShapeClass::Balanced)),
            any(vec![at_least(Suit::Spades, 5), all(vec![points(..=9), stopper(Suit::Hearts)])]),
            all(vec![]),
            any(vec![]),
            named("five spades", at_least(Suit::Spades, 5)),
        ];
        for pred in preds {
            assert_eq!(pred.set(&universe), universe.set_where(|state| pred.holds(state)), "{pred}");
        }
    }

    #[test]
    fn a_derived_abstraction_means_exactly_its_definition() {
        let universe = Universe::new();
        let definition = all(vec![points(15..=17), shape(ShapeClass::Balanced)]);
        let derived = named("strong notrump", definition.clone());
        let nested = not(named("not it", not(derived.clone())));

        assert_eq!(derived.to_string(), "strong notrump");
        assert_eq!(derived.expand().to_string(), definition.to_string());
        assert_eq!(derived.set(&universe), definition.set(&universe));
        assert_eq!(nested.expand().set(&universe), definition.set(&universe));
    }

    #[test]
    fn simplify_keeps_the_exact_meaning_on_the_hands_that_matter() {
        let universe = Universe::new();
        let strong = universe.set_where(|state| state.points() >= 12);
        let pred = all(vec![points(12..), not(not(shape(ShapeClass::Long))), always()]);
        let target = pred.set(&universe);

        let simpler = pred.simplify(|candidate| candidate.set(&universe).and(&strong) == target);
        assert_eq!(simpler.to_string(), "long");
    }

    #[test]
    fn partnership_strength_sums_with_what_partner_showed() {
        use crate::abstractions::knowledge::{PairFact, Status};
        let universe = Universe::new();
        let opener = universe.set_where(|state| state.points() >= 12);
        let game = partnership(PairFact::CombinedPoints(25), Status::Proven).resolve(&opener, &universe);

        assert_eq!(game.set(&universe), universe.set_where(|state| state.points() >= 13));
        assert_eq!(game.to_string(), "combined 25+ TP proven");
    }

    #[test]
    #[should_panic(expected = "resolve facts about partner")]
    fn an_unresolved_partner_fact_cannot_be_evaluated() {
        use crate::abstractions::knowledge::{PairFact, Status};
        let universe = Universe::new();
        let _ = partnership(PairFact::CombinedPoints(25), Status::Proven).set(&universe);
    }

    #[test]
    fn constants_fold_away() {
        let keep = |_: &Pred| false;
        assert_eq!(all(vec![points(12..), never()]).simplify(keep).to_string(), "no hand");
        assert_eq!(any(vec![points(12..), always()]).simplify(keep).to_string(), "any hand");
        assert_eq!(not(never()).simplify(keep).to_string(), "any hand");
    }
}
