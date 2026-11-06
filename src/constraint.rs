//! Predicates over abstractions: what rules are written in.
//!
//! A predicate can be evaluated on one hand, turned into the exact set of
//! states it covers, and printed.  Those three readings all come from the one
//! definition, so a rule's choice, proof, and explanation can't disagree.

use crate::abstractions::abstraction::Abstraction;
use crate::abstractions::state::{HandState, StateSet, Universe};
use core::fmt;
use std::sync::Arc;

/// A statement about a hand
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
    All(Vec<Self>),
    /// Some part holds
    Any(Vec<Self>),
    /// The part does not hold
    Not(Box<Self>),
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
        }
    }

    /// The exact set of states satisfying this
    #[must_use]
    pub fn set(&self, universe: &Universe) -> StateSet {
        universe.set_where(|state| self.holds(state))
    }
}

/// Every part holds
#[must_use]
pub const fn all(parts: Vec<Pred>) -> Pred {
    Pred::All(parts)
}

/// Some part holds
#[must_use]
pub const fn any(parts: Vec<Pred>) -> Pred {
    Pred::Any(parts)
}

/// The part does not hold
#[must_use]
pub fn not(part: Pred) -> Pred {
    Pred::Not(Box::new(part))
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
            Self::All(parts) => join(f, parts, ", "),
            Self::Any(parts) => join(f, parts, " or "),
            Self::Not(part) => write!(f, "not ({part})"),
        }
    }
}
