//! Print a compiled position call by call, each call's hands in a fixed
//! form that doesn't depend on the order calls are tried (agreed 2026-12-18).
//!
//! Each call is a list of lines, read as "or".  A line is a conjunction of
//! four kinds of condition, in this order:
//!
//! - **TP**: a total points band, on every line (minimal: neighbouring
//!   values that read the same merge);
//! - **cards**: suit lengths;
//! - **other**: anything else, such as a stopper, a shape or `♠ > ♥`;
//! - **not bid**: the other calls that take some of these hands.
//!
//! "Or" appears only inside one kind; across kinds the lines are a DNF.
//! A line is the call's own eligibility with TP fixed, less the calls that
//! actually take hands from it, so `not bid` appears only where hands are
//! really lost to another call.  Every position is checked: the lines of a
//! call select exactly the hands the call proves.

use std::sync::Arc;
use super::{System, Position, Rule};
use crate::abstractions::state::{HandState, MAX_POINTS, StateSet, Universe};
use crate::abstractions::vocabulary::points;
use crate::check::{Analysis, node_name};
use crate::constraint::{Pred, all, always, any, never, not};
use contract_bridge::auction::Call;
use core::fmt;

/// The kinds a condition splits into, besides TP and the calls not bid
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Cards,
    Other,
}

/// One "or" line of a call: a TP band and the other kinds
#[derive(Debug, Clone)]
pub struct Line {
    /// The total points band
    pub tp: (u8, u8),
    /// Suit lengths, if any
    pub cards: Option<Pred>,
    /// Everything else, if any
    pub other: Option<Pred>,
    /// How the contested hands are decided against the calls that share
    /// them, where neither always wins
    pub decided: Option<Pred>,
    /// The calls that take every hand of these they're eligible for
    pub not_bid: Vec<Call>,
    /// The hands this line selects
    hands: StateSet,
    /// Whether no hand at the position holds more TP than this band
    open: bool,
}

/// One call at a position, described
#[derive(Debug, Clone)]
pub struct Described {
    /// The call
    pub call: Call,
    /// The nodes that make it
    pub names: Vec<String>,
    /// Its lines, read as "or"
    pub lines: Vec<Line>,
}

/// A position, call by call
#[derive(Debug, Clone)]
pub struct DescribedPosition {
    /// The calls leading here
    pub auction: Vec<Call>,
    /// Each call
    pub calls: Vec<Described>,
    /// Lines that couldn't be made exact, for reports (should be empty)
    pub inexact: Vec<Call>,
}

impl Line {
    /// Whether this line selects the hand (its index in the layer)
    #[must_use]
    pub fn contains(&self, index: usize) -> bool {
        self.hands.contains(index)
    }
}

impl DescribedPosition {
    /// The call and line this hand takes
    #[must_use]
    pub fn find(&self, universe: &Universe, state: &HandState) -> Option<(&Described, &Line)> {
        let index = universe.index(state)?;
        self.calls.iter().find_map(|call| call.lines.iter().find(|line| line.contains(index)).map(|line| (call, line)))
    }
}

impl DescribedPosition {
    /// Every call's lines, the one holding `state` marked `→`
    #[must_use]
    pub fn marked(&self, universe: &Universe, state: &HandState) -> Vec<String> {
        let chosen = self.find(universe, state).map(|(_, line)| std::ptr::from_ref(line));
        let mut out = Vec::new();
        for call in &self.calls {
            for (index, line) in call.lines.iter().enumerate() {
                let mark = if chosen == Some(std::ptr::from_ref(line)) { "→ " } else { "  " };
                let text = if index == 0 { format!("{} | {line}", call.header()) } else { format!("    or {line}") };
                out.push(format!("{mark}{text}"));
            }
        }
        out
    }
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (low, high) = self.tp;
        if self.open || high >= MAX_POINTS {
            write!(f, "{low}+ TP")?;
        } else if low == high {
            write!(f, "{low} TP")?;
        } else {
            write!(f, "{low}-{high} TP")?;
        }
        for part in [&self.cards, &self.other, &self.decided].into_iter().flatten() {
            write!(f, ", ({})", render(part))?;
        }
        if !self.not_bid.is_empty() {
            let calls: Vec<String> = self.not_bid.iter().map(|call| format!("not bid {call}")).collect();
            write!(f, ", ({})", calls.join(", "))?;
        }
        Ok(())
    }
}

impl Described {
    /// The call's header: the call and the nodes making it
    #[must_use]
    pub fn header(&self) -> String {
        format!("{}: {}", self.call, self.names.join(", "))
    }
}

impl fmt::Display for Described {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} |", self.header())?;
        for (index, line) in self.lines.iter().enumerate() {
            if index == 0 {
                writeln!(f, " {line}")?;
            } else {
                writeln!(f, "    or {line}")?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for DescribedPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", node_name(&self.auction))?;
        for call in &self.calls {
            write!(f, "{call}")?;
        }
        for call in &self.inexact {
            writeln!(f, "  (not exact: {call})")?;
        }
        Ok(())
    }
}

/// Describe one position, or `None` if nothing is authored there
#[must_use]
pub fn describe_at(system: &System, analysis: &Analysis, universe: &Universe, auction: &[Call]) -> Option<DescribedPosition> {
    let node = system.position(auction)?;
    describe_position(node, universe, |call| {
        analysis.proof(&node.auction, call).map(|proof| &proof.hands)
    })
}

/// Describe a position, each call's hands found by `proved`
#[must_use]
pub fn describe_position<'a>(node: &Position, universe: &Universe, proved: impl Fn(Call) -> Option<&'a StateSet>) -> Option<DescribedPosition> {
    let auction = node.auction.as_slice();
    let universe = universe.layer(node.layer);
    let rules: Vec<(&Rule, StateSet)> = node.rules.iter().filter_map(|rule| Some((rule, proved(rule.call)?.clone()))).collect();
    if rules.is_empty() {
        return None;
    }
    let mut calls = Vec::new();
    let mut inexact = Vec::new();
    for (rule, hands) in &rules {
        if hands.is_empty() {
            continue;
        }
        let others: Vec<(Call, &StateSet)> = rules.iter().filter(|(other, _)| other.call != rule.call).map(|(other, set)| (other.call, set)).collect();
        let top = rules.iter().map(|(_, set)| universe.iter(set).map(HandState::points).max().unwrap_or(0)).max().unwrap_or(0);
        let described = describe_call(rule, hands, &others, universe, top);
        let union = described.lines.iter().fold(universe.none(), |so_far, line| so_far.or(&line.hands));
        // Each line's text, read back as predicates, selects its hands.
        let said = |line: &Line| {
            let parts = [&line.cards, &line.other, &line.decided].into_iter().flatten().cloned().collect();
            let taken = others.iter().filter(|(call, _)| line.not_bid.contains(call)).fold(universe.none(), |so_far, (_, set)| so_far.or(set));
            all(parts).within(universe, &points(line.tp.0..=line.tp.1).set(universe)).minus(&taken)
        };
        if union != *hands || described.lines.iter().any(|line| said(line).and(hands) != line.hands) {
            inexact.push(rule.call);
        }
        calls.push(described);
    }
    // Doubles first, then the bids up the line, then pass.
    calls.sort_by_key(|call| call_order(&call.call));
    Some(DescribedPosition { auction: auction.to_vec(), calls, inexact })
}

/// Doubles first, then bids up the line, then pass
fn call_order(call: &Call) -> (u8, u16) {
    match call {
        Call::Double | Call::Redouble => (0, 0),
        Call::Bid(bid) => (1, u16::from(bid.level.get()) * 8 + strain_rank(bid.strain)),
        Call::Pass => (2, 0),
    }
}

const fn strain_rank(strain: contract_bridge::Strain) -> u16 {
    match strain {
        contract_bridge::Strain::Clubs => 0,
        contract_bridge::Strain::Diamonds => 1,
        contract_bridge::Strain::Hearts => 2,
        contract_bridge::Strain::Spades => 3,
        contract_bridge::Strain::Notrump => 4,
    }
}

/// One call's lines
fn describe_call(rule: &Rule, hands: &StateSet, others: &[(Call, &StateSet)], universe: &Universe, top: u8) -> Described {
    let mut names: Vec<String> = rule.origin.as_deref().map_or_else(Vec::new, |origin| origin.split(super::ORIGIN_SEPARATOR).map(str::to_owned).collect());
    names.dedup();
    let eligible = if rule.why.is_empty() { always() } else { any(rule.why.iter().map(|why| why.eligible.clone()).collect()) }.expand();

    // How this call beats each other call: eligible and decided its way.
    let beats: Vec<(Call, Pred, Pred)> = others
        .iter()
        .filter_map(|(call, _)| {
            let cases: Vec<(Pred, Pred)> = rule
                .why
                .iter()
                .flat_map(|why| why.rivals.iter().filter(|rival| rival.call == *call).map(move |rival| (why, rival)))
                .map(|(why, rival)| (rival.eligible.clone(), all(vec![why.eligible.clone(), wins(&rival.steps)])))
                .collect();
            if cases.is_empty() {
                return None;
            }
            let eligible = any(cases.iter().map(|(eligible, _)| eligible.clone()).collect()).expand();
            let wins = any(cases.into_iter().map(|(_, wins)| wins).collect()).expand();
            Some((*call, eligible, wins))
        })
        .collect();

    // Each TP value: its lines, as text and parts.
    let mut by_text: Vec<(String, Line, Vec<u8>)> = Vec::new();
    for tp in 0..=MAX_POINTS {
        let slice = points(tp..=tp).within(universe, hands);
        if slice.is_empty() {
            continue;
        }
        let band = points(tp..=tp).set(universe);
        let beats_at: Vec<(Call, Pred, Pred)> = beats.iter().map(|(call, eligible, wins)| (*call, fix_points(eligible, tp), fix_points(wins, tp))).collect();
        for line in lines_at(&fix_points(&eligible, tp), &band, hands, others, &beats_at, universe, own_suit(rule.call)) {
            let text = line.to_string_without_tp();
            match by_text.iter_mut().find(|(seen, _, _)| *seen == text) {
                Some((_, existing, values)) => {
                    existing.hands = existing.hands.or(&line.hands);
                    values.push(tp);
                }
                None => by_text.push((text, line, vec![tp])),
            }
        }
    }
    // Split each text's TP values into runs.
    let mut lines = Vec::new();
    for (_, line, values) in by_text {
        let mut start = 0;
        for index in 1..=values.len() {
            if index == values.len() || values[index] != values[index - 1] + 1 {
                let (low, high) = (values[start], values[index - 1]);
                let band = points(low..=high).set(universe);
                lines.push(Line { tp: (low, high), hands: line.hands.and(&band), open: high >= top && low < high, ..line.clone() });
                start = index;
            }
        }
    }
    lines.sort_by_key(|line| line.tp);
    Described { call: rule.call, names, lines }
}

impl Line {
    fn to_string_without_tp(&self) -> String {
        let text = Self { tp: (0, 0), ..self.clone() }.to_string();
        text.trim_start_matches("0 TP").to_owned()
    }
}

/// The lines at one TP value
fn lines_at(eligible: &Pred, band: &StateSet, hands: &StateSet, others: &[(Call, &StateSet)], beats: &[(Call, Pred, Pred)], universe: &Universe, own: Option<contract_bridge::Suit>) -> Vec<Line> {
    let mut terms: Vec<Line> = Vec::new();
    for [cards, other] in dnf(eligible) {
        let cards = conj(cards);
        let other = conj(other);
        let set = all(vec![cards.clone(), other.clone()]).within(universe, band);
        if set.and(hands).is_empty() {
            continue;
        }
        let selected = set.and(hands);
        let mut not_bid: Vec<Call> = Vec::new();
        let mut decided: Vec<Pred> = Vec::new();
        for (call, taken) in others {
            if taken.and(&set).is_empty() {
                continue;
            }
            // Where this call wins some of the hands the other is eligible
            // for, say how; where it never does, the other simply comes first.
            match beats.iter().find(|(rival, _, _)| rival == call) {
                Some((_, rival_eligible, wins)) if !rival_eligible.within(universe, &selected).is_empty() => {
                    // Simplified on this term's hands alone: keep ours, drop theirs.
                    let theirs = taken.and(&set);
                    let keeps = |candidate: &Pred| {
                        let kept = candidate.within(universe, &set);
                        selected.is_subset(&kept) && kept.and(&theirs).is_empty()
                    };
                    let pred = any(vec![not(rival_eligible.clone()), wins.clone()]);
                    decided.push(if keeps(&pred) { pred.simplify(keeps) } else { pred });
                }
                _ => not_bid.push(*call),
            }
        }
        not_bid.sort_by_key(call_order);
        // Exact on every hand of the band where the line can be (so a bid's
        // own suit stays said even where only it could reach), else on the
        // hands that can be here: those some call takes.
        let reachable = others.iter().fold(hands.clone(), |so_far, (_, set)| so_far.or(set));
        let exact_on = |within: &StateSet, cards: &Pred, other: &Pred, decided: &Pred, not_bid: &[Call]| {
            let taken = others.iter().filter(|(call, _)| not_bid.contains(call)).fold(universe.none(), |so_far, (_, set)| so_far.or(set));
            all(vec![cards.clone(), other.clone(), decided.clone()]).within(universe, band).minus(&taken).and(within) == selected
        };
        let mut decided = conj(decided);
        let whole = if exact_on(band, &cards, &other, &decided, &not_bid) { band.clone() } else { reachable };
        let exact = |cards: &Pred, other: &Pred, decided: &Pred, not_bid: &[Call]| exact_on(&whole, cards, other, decided, not_bid);
        if !exact(&cards, &other, &decided, &not_bid) {
            // The discriminators don't account for it: name the calls instead.
            not_bid = others.iter().filter(|(_, taken)| !taken.and(&set).is_empty()).map(|(call, _)| *call).collect();
            not_bid.sort_by_key(call_order);
            decided = always();
        }
        let original = cards.clone();
        let cards = cards.simplify(|candidate| exact(candidate, &other, &decided, &not_bid));
        // The bid's own suit length stays said, even where only hands with
        // it could get here: put back what simplifying dropped.
        let cards = keep_own_length(original, cards, own);
        let other = other.simplify(|candidate| exact(&cards, candidate, &decided, &not_bid));
        // Tidying is meant to keep the meaning: checked, and skipped if not.
        let tidied = (tidy(cards.clone()), tidy(other.clone()), tidy(decided.clone()));
        let (cards, other, decided) = if exact(&tidied.0, &tidied.1, &tidied.2, &not_bid) { tidied } else { (cards, other, decided) };
        terms.push(Line { tp: (0, 0), cards: present(cards), other: present(other), decided: present(decided), not_bid, hands: selected, open: false });
    }
    merge(terms)
}

/// A part, or `None` when it says nothing
fn present(pred: Pred) -> Option<Pred> {
    (!matches!(&pred, Pred::All(parts) if parts.is_empty())).then_some(pred)
}

/// Join the leaves on one abstraction: their classes intersected under
/// "and", united under "or", so "♥ 0-3, ♥ 0-4" reads "♥ 0-3"
fn tidy(pred: Pred) -> Pred {
    let join = |parts: Vec<Pred>, and: bool| {
        let mut out: Vec<Pred> = Vec::new();
        for part in parts.into_iter().map(tidy).map(complement_leaf) {
            let merged = match &part {
                Pred::Classes { abstraction, classes, .. } => out.iter_mut().find_map(|seen| match seen {
                    Pred::Classes { abstraction: other, classes: existing, label } if other.name == abstraction.name => {
                        if and {
                            existing.retain(|class| classes.contains(class));
                        } else {
                            for class in classes {
                                if !existing.contains(class) {
                                    existing.push(*class);
                                }
                            }
                            existing.sort_unstable();
                        }
                        // The label names the classes, so it changes with them.
                        *label = render_classes(other, existing).unwrap_or_else(|| format!("{} {existing:?}", other.name));
                        Some(())
                    }
                    _ => None,
                }),
                _ => None,
            };
            if merged.is_none() && !out.iter().any(|seen| seen.to_string() == part.to_string() && render(seen) == render(&part)) {
                out.push(part);
            }
        }
        out
    };
    // Nested "and"s and "or"s flattened first.
    let flatten = |parts: Vec<Pred>, and: bool| -> Vec<Pred> {
        parts
            .into_iter()
            .flat_map(|part| match part {
                Pred::All(inner) if and => Arc::unwrap_or_clone(inner),
                Pred::Any(inner) if !and => Arc::unwrap_or_clone(inner),
                part => vec![part],
            })
            .collect()
    };
    match pred {
        Pred::All(parts) => {
            let parts = join(flatten(Arc::unwrap_or_clone(parts), true), true);
            if parts.len() == 1 { parts.into_iter().next().unwrap_or_else(always) } else { all(parts) }
        }
        Pred::Any(parts) => {
            let mut parts = join(flatten(Arc::unwrap_or_clone(parts), false), false);
            // "(A, B) or A" is "A".
            let texts: Vec<String> = parts.iter().map(ToString::to_string).collect();
            let absorbed: Vec<bool> = parts
                .iter()
                .map(|part| match part {
                    Pred::All(inner) => inner.iter().any(|piece| texts.contains(&piece.to_string())),
                    _ => false,
                })
                .collect();
            let mut index = 0;
            parts.retain(|_| {
                index += 1;
                !absorbed[index - 1]
            });
            if parts.len() == 1 { parts.into_iter().next().unwrap_or_else(always) } else { any(parts) }
        }
        Pred::Not(inner) => not(tidy(Arc::unwrap_or_clone(inner))),
        other => other,
    }
}

/// The suit a bid names, if any
fn own_suit(call: Call) -> Option<contract_bridge::Suit> {
    match call {
        Call::Bid(bid) => bid.strain.suit(),
        _ => None,
    }
}

/// Whether a leaf bounds this suit's length
fn bounds_length(pred: &Pred, suit: contract_bridge::Suit) -> bool {
    matches!(pred, Pred::Classes { abstraction, .. } if abstraction.name == format!("{suit} length"))
}

/// Put back the original term's bounds on the bid's own suit, if
/// simplifying dropped them all: a conjunct of the exact original, so the
/// line stays exact
fn keep_own_length(original: Pred, simplified: Pred, own: Option<contract_bridge::Suit>) -> Pred {
    let Some(suit) = own else { return simplified };
    let leaves = |pred: &Pred| -> Vec<Pred> {
        match pred {
            Pred::All(parts) => parts.to_vec(),
            Pred::Classes { .. } => vec![pred.clone()],
            _ => Vec::new(),
        }
    };
    if !matches!(simplified, Pred::All(_) | Pred::Classes { .. }) || leaves(&simplified).iter().any(|leaf| bounds_length(leaf, suit)) {
        return simplified;
    }
    let mut kept = leaves(&simplified);
    let dropped: Vec<Pred> = leaves(&original).into_iter().filter(|leaf| bounds_length(leaf, suit)).collect();
    if dropped.is_empty() {
        return simplified;
    }
    let mut parts = dropped;
    parts.append(&mut kept);
    conj(parts)
}

/// "not (♠ 5+)" as the classes left over, "♠ 0-4", so it can join others
fn complement_leaf(pred: Pred) -> Pred {
    match pred {
        Pred::Not(inner) => match Arc::unwrap_or_clone(inner) {
            Pred::Classes { abstraction, classes, .. } => {
                let rest: Vec<usize> = (0..abstraction.classes.len()).filter(|class| !classes.contains(class)).collect();
                let label = render_classes(&abstraction, &rest).unwrap_or_else(|| format!("{} {rest:?}", abstraction.name));
                Pred::Classes { abstraction, classes: rest, label }
            }
            inner => not(inner),
        },
        other => other,
    }
}

/// Where ours wins by the steps in order: the first step deciding it
fn wins(steps: &[(String, Pred, Pred)]) -> Pred {
    let mut undecided = Vec::new();
    let mut cases = Vec::new();
    for (_, ours, theirs) in steps {
        let mut case = undecided.clone();
        case.push(ours.clone());
        cases.push(all(case));
        undecided.push(not(any(vec![ours.clone(), theirs.clone()])));
    }
    any(cases)
}

/// Merge lines that differ in one kind only, that kind's parts joined by "or"
fn merge(mut lines: Vec<Line>) -> Vec<Line> {
    let text = |pred: &Option<Pred>| pred.as_ref().map(ToString::to_string).unwrap_or_default();
    let mut index = 0;
    while index < lines.len() {
        let mut other = index + 1;
        while other < lines.len() {
            let (a, b) = (&lines[index], &lines[other]);
            let same_cards = text(&a.cards) == text(&b.cards);
            let same_other = text(&a.other) == text(&b.other);
            if a.not_bid == b.not_bid && text(&a.decided) == text(&b.decided) && (same_cards || same_other) && a.cards.is_some() == b.cards.is_some() && a.other.is_some() == b.other.is_some() {
                let b = lines.remove(other);
                let a = &mut lines[index];
                if !same_other {
                    a.other = Some(any(vec![a.other.take().unwrap_or_else(always), b.other.unwrap_or_else(always)]));
                } else if !same_cards {
                    a.cards = Some(any(vec![a.cards.take().unwrap_or_else(always), b.cards.unwrap_or_else(always)]));
                }
                a.cards = a.cards.take().map(tidy);
                a.other = a.other.take().map(tidy);
                a.hands = a.hands.or(&b.hands);
            } else {
                other += 1;
            }
        }
        index += 1;
    }
    lines
}

fn conj(parts: Vec<Pred>) -> Pred {
    if parts.len() == 1 { parts.into_iter().next().unwrap_or_else(always) } else { all(parts) }
}

/// The kind of an atom
fn kind(atom: &Pred) -> Kind {
    match atom {
        Pred::Classes { abstraction, .. } if abstraction.name.ends_with(" length") => Kind::Cards,
        Pred::Not(inner) => kind(inner),
        _ => Kind::Other,
    }
}

/// Replace every total points atom with whether this TP satisfies it
fn fix_points(pred: &Pred, tp: u8) -> Pred {
    match pred {
        Pred::Classes { abstraction, classes, .. } if abstraction.name == "total points" => {
            if classes.contains(&usize::from(tp)) { always() } else { never() }
        }
        Pred::All(parts) => all(parts.iter().map(|part| fix_points(part, tp)).collect()),
        Pred::Any(parts) => any(parts.iter().map(|part| fix_points(part, tp)).collect()),
        Pred::Not(part) => not(fix_points(part, tp)),
        Pred::Named { definition, .. } => fix_points(definition, tp),
        _ => pred.clone(),
    }
}

/// The most terms a DNF is expanded to before giving up on splitting
const MAX_TERMS: usize = 256;

/// The predicate as a disjunction of terms, each split into its cards and
/// other conjuncts; constants folded
fn dnf(pred: &Pred) -> Vec<[Vec<Pred>; 2]> {
    expand_dnf(pred, false).unwrap_or_else(|| vec![[Vec::new(), vec![pred.clone()]]])
}

fn expand_dnf(pred: &Pred, negated: bool) -> Option<Vec<[Vec<Pred>; 2]>> {
    match (pred, negated) {
        (Pred::Not(inner), _) => expand_dnf(inner, !negated),
        (Pred::Named { definition, .. }, _) => expand_dnf(definition, negated),
        (Pred::All(parts), false) | (Pred::Any(parts), true) => {
            let mut terms: Vec<[Vec<Pred>; 2]> = vec![[Vec::new(), Vec::new()]];
            for part in parts.iter() {
                let sub = expand_dnf(part, negated)?;
                let mut next = Vec::new();
                for term in &terms {
                    for extra in &sub {
                        let mut joined = term.clone();
                        joined[0].extend(extra[0].iter().cloned());
                        joined[1].extend(extra[1].iter().cloned());
                        next.push(joined);
                    }
                }
                if next.len() > MAX_TERMS {
                    return None;
                }
                terms = next;
            }
            Some(terms)
        }
        (Pred::Any(parts), false) | (Pred::All(parts), true) => {
            let mut terms = Vec::new();
            for part in parts.iter() {
                terms.extend(expand_dnf(part, negated)?);
                if terms.len() > MAX_TERMS {
                    return None;
                }
            }
            Some(terms)
        }
        (atom, negated) => {
            let atom = if negated { complement(atom) } else { atom.clone() };
            let slot = usize::from(kind(&atom) == Kind::Other);
            let mut term = [Vec::new(), Vec::new()];
            term[slot].push(atom);
            Some(vec![term])
        }
    }
}

/// An atom's negation, as an atom where it can be
fn complement(atom: &Pred) -> Pred {
    match atom {
        Pred::Classes { abstraction, classes, label } => {
            let rest: Vec<usize> = (0..abstraction.classes.len()).filter(|class| !classes.contains(class)).collect();
            Pred::Classes { abstraction: abstraction.clone(), classes: rest, label: format!("not ({label})") }
        }
        other => not(other.clone()),
    }
}

/// Print a part: lengths as ranges, comparisons as `>` and `>=`
fn render(pred: &Pred) -> String {
    match pred {
        Pred::All(parts) => parts.iter().map(render).collect::<Vec<_>>().join(", "),
        Pred::Any(parts) => {
            let mut seen: Vec<String> = Vec::new();
            for part in parts.iter() {
                let text = if matches!(part, Pred::All(inner) if inner.len() > 1) { format!("({})", render(part)) } else { render(part) };
                if !seen.contains(&text) {
                    seen.push(text);
                }
            }
            seen.join(" or ")
        }
        Pred::Classes { abstraction, classes, label } => render_classes(abstraction, classes).unwrap_or_else(|| label.clone()),
        Pred::Not(inner) => match inner.as_ref() {
            // "not ♥ > ♠" reads as "♠ >= ♥": the classes left over.
            Pred::Classes { abstraction, classes, .. } => {
                let rest: Vec<usize> = (0..abstraction.classes.len()).filter(|class| !classes.contains(class)).collect();
                render_classes(abstraction, &rest).unwrap_or_else(|| format!("not ({})", render(inner)))
            }
            _ => format!("not ({})", render(inner)),
        },
        other => other.to_string(),
    }
}

fn render_classes(abstraction: &crate::abstractions::abstraction::Abstraction, classes: &[usize]) -> Option<String> {
    let name = &abstraction.name;
    if let Some(suit) = name.strip_suffix(" length") {
        // Classes are bands: "♠ 0-2", "♠ 3", ..., "♠ 8+"; contiguous only.
        let (first, last) = (*classes.iter().min()?, *classes.iter().max()?);
        if last - first + 1 != classes.len() {
            return None;
        }
        let bound = |class: usize, high: bool| -> Option<String> {
            let text = abstraction.classes[class].strip_prefix(suit)?.trim().to_owned();
            let text = text.trim_end_matches('+');
            Some(match text.split_once('-') {
                Some((low, top)) => (if high { top } else { low }).to_owned(),
                None => text.to_owned(),
            })
        };
        let low = bound(first, false)?;
        if last == abstraction.classes.len() - 1 {
            return Some(if low == "0" { format!("{suit} any") } else { format!("{suit} {low}+") });
        }
        let high = bound(last, true)?;
        return Some(if low == high { format!("{suit} {low}") } else { format!("{suit} {low}-{high}") });
    }
    if let Some((high, low)) = name.split_once(" vs ") {
        // Classes: high longer, equal, low longer.
        let mut set = classes.to_vec();
        set.sort_unstable();
        return Some(match set.as_slice() {
            [0] => format!("{high} > {low}"),
            [2] => format!("{low} > {high}"),
            [0, 1] => format!("{high} >= {low}"),
            [1, 2] => format!("{low} >= {high}"),
            [1] => format!("{high} = {low}"),
            [0, 2] => format!("{high} ≠ {low}"),
            _ => return None,
        });
    }
    if let Some(suit) = name.strip_suffix(" stopper") {
        return Some(match classes {
            [1] => format!("{suit} stopper"),
            [0] => format!("no {suit} stopper"),
            _ => return None,
        });
    }
    let labels: Vec<&str> = classes.iter().map(|class| abstraction.classes[*class].as_str()).collect();
    Some(labels.join(" or "))
}
