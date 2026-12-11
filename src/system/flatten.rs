//! Print a compiled position as a plain ordered if/else.
//!
//! Each branch is written in core abstractions and simplified against the hands
//! earlier branches didn't take.  A term is only dropped if the branch still
//! selects exactly the same hands, so the list is exact by construction.

use super::{Position, Rule, System, When};
use crate::abstractions::state::{HandState, StateSet, Universe};
use crate::check::{Analysis, node_name};
use crate::constraint::Pred;
use contract_bridge::auction::Call;
use core::fmt;

/// One step of an if/else list
#[derive(Debug, Clone)]
pub struct Branch {
    /// The call
    pub call: Call,
    /// When to make it, or `None` for the final else
    pub condition: Option<Pred>,
}

/// One position as an ordered list of branches
#[derive(Debug, Clone)]
pub struct FlatPosition {
    /// The calls leading here
    pub auction: Vec<Call>,
    /// The branches, tried in order
    pub branches: Vec<Branch>,
}

impl FlatPosition {
    /// The first branch this hand satisfies
    #[must_use]
    pub fn choose(&self, state: &HandState) -> Option<&Branch> {
        self.branches
            .iter()
            .find(|branch| branch.condition.as_ref().is_none_or(|pred| pred.holds(state)))
    }
}

impl fmt::Display for FlatPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", node_name(&self.auction))?;

        for (index, branch) in self.branches.iter().enumerate() {
            match (&branch.condition, index) {
                (Some(pred), 0) => writeln!(f, "  if {pred}: {}", branch.call)?,
                (Some(pred), _) => writeln!(f, "  else if {pred}: {}", branch.call)?,
                (None, _) => writeln!(f, "  else: {}", branch.call)?,
            }
        }
        Ok(())
    }
}

/// Whether a candidate selects exactly the target from these hands
fn selects(candidate: &Pred, within: &StateSet, target: &StateSet, universe: &Universe) -> bool {
    within
        .indices()
        .all(|index| candidate.holds(universe.state(index)) == target.contains(index))
}

fn flatten_node(rules: &[(&Rule, StateSet)], universe: &Universe) -> Vec<Branch> {
    let mut branches = Vec::new();
    let Some(first) = rules.first() else {
        return branches;
    };

    let reach = rules.iter().fold(first.1.clone(), |so_far, (_, hands)| so_far.or(hands));
    let mut within = reach;

    // A rule taking the leftovers has to come last whatever its position.
    let (ordered, leftovers): (Vec<_>, Vec<_>) =
        rules.iter().partition(|(rule, _)| matches!(rule.when, When::Pred(_)));

    for (rule, hands) in ordered.into_iter().chain(leftovers) {
        let target = hands.and(&within);

        if target.is_empty() {
            continue;
        }
        if target == within {
            branches.push(Branch {
                call: rule.call,
                condition: None,
            });
            break;
        }

        let When::Pred(pred) = &rule.when else {
            continue;
        };
        let condition = pred
            .expand()
            .simplify(|candidate| selects(candidate, &within, &target, universe));

        within = within.minus(&target);
        branches.push(Branch {
            call: rule.call,
            condition: Some(condition),
        });
    }
    branches
}

/// Flatten every reachable position
#[must_use]
pub fn flatten(system: &System, analysis: &Analysis, universe: &Universe) -> Vec<FlatPosition> {
    system.positions.iter().filter_map(|node| flatten_node_of(node, analysis, universe)).collect()
}

/// Flatten one position, or `None` if nothing is authored there
#[must_use]
pub fn flatten_at(system: &System, analysis: &Analysis, universe: &Universe, auction: &[Call]) -> Option<FlatPosition> {
    let node = system.positions.iter().find(|node| node.auction == auction)?;
    flatten_node_of(node, analysis, universe)
}

fn flatten_node_of(node: &Position, analysis: &Analysis, universe: &Universe) -> Option<FlatPosition> {
    let rules: Vec<(&Rule, StateSet)> = node
        .rules
        .iter()
        .filter_map(|rule| {
            let proof = analysis
                .proofs
                .iter()
                .find(|proof| proof.auction == node.auction && proof.call == rule.call)?;
            Some((rule, proof.hands.clone()))
        })
        .collect();

    (!rules.is_empty()).then(|| FlatPosition {
        auction: node.auction.clone(),
        branches: flatten_node(&rules, universe.layer(node.layer)),
    })
}
