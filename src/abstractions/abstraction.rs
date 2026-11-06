//! An abstraction: a named way of partitioning the hidden base into classes.
//!
//! Adding an abstraction means defining one of these.  Classes can't overlap,
//! because a state gets one answer from `classify`.  [`Abstraction::check`]
//! then proves the rest against every state.
//!
//! A scoped abstraction exists only inside classes of existing ones, like
//! `wow` inside `long`.  Its boundaries cleave to theirs by definition, so it
//! can't disturb anything outside its section of the tree.

use super::state::{HandState, Universe};
use crate::check::Finding;
use crate::constraint::Pred;

type Classifier = Box<dyn Fn(&HandState) -> Option<usize> + Send + Sync>;

/// A named partition of the hand states
pub struct Abstraction {
    /// Name, for reports
    pub name: String,
    /// Class names
    pub classes: Vec<String>,
    /// Where this abstraction applies, or `None` for everywhere
    pub scope: Option<Pred>,
    classify: Classifier,
}

impl core::fmt::Debug for Abstraction {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Abstraction({})", self.name)
    }
}

impl Abstraction {
    /// Create an abstraction that classifies every state
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        classes: Vec<String>,
        classify: impl Fn(&HandState) -> usize + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            classes,
            scope: None,
            classify: Box::new(move |state| Some(classify(state))),
        }
    }

    /// Create an abstraction that classifies only the states within a scope
    #[must_use]
    pub fn scoped(
        name: impl Into<String>,
        classes: Vec<String>,
        scope: Pred,
        classify: impl Fn(&HandState) -> Option<usize> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            classes,
            scope: Some(scope),
            classify: Box::new(classify),
        }
    }

    /// The class of a state, or `None` outside the scope
    #[must_use]
    pub fn classify(&self, state: &HandState) -> Option<usize> {
        (self.classify)(state)
    }

    /// Prove this abstraction well formed against every state
    #[must_use]
    pub fn check(&self, universe: &Universe) -> Vec<Finding> {
        let mut findings = Vec::new();
        let scope = self.scope.as_ref().map_or_else(|| universe.all(), |scope| scope.set(universe));
        let mut populated = vec![false; self.classes.len()];

        for (index, state) in universe.iter(&universe.all()).enumerate() {
            let inside = scope.contains(index);

            match self.classify(state) {
                None if inside => findings.push(Finding::Unclassified {
                    abstraction: self.name.clone(),
                    example: *state,
                }),
                Some(_) if !inside => findings.push(Finding::ScopeLeak {
                    abstraction: self.name.clone(),
                    example: *state,
                }),
                Some(class) if class >= self.classes.len() => {
                    findings.push(Finding::UnknownClass {
                        abstraction: self.name.clone(),
                        class,
                    });
                }
                Some(class) => populated[class] = true,
                None => {}
            }
        }

        findings.dedup_by(|a, b| core::mem::discriminant(a) == core::mem::discriminant(b));

        for (class, _) in populated.iter().enumerate().filter(|(_, populated)| !**populated) {
            findings.push(Finding::EmptyClass {
                abstraction: self.name.clone(),
                class: self.classes[class].clone(),
            });
        }
        findings
    }
}
