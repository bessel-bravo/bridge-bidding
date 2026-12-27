//! Command-line interface.

use bridge_bidding::abstractions::fit::{SIDED_FITS, sided_status};
use bridge_bidding::abstractions::knowledge::Status;
use bridge_bidding::abstractions::private::HandFacts;
use bridge_bidding::abstractions::state::{HandState, StateSet, Universe};
use bridge_bidding::board::Board;
use bridge_bidding::cache;
use bridge_bidding::check::{Analysis, Finding, Proof, node_name};
use bridge_bidding::io::pbn::{self, PbnBoard};
use bridge_bidding::prove::goals::{GoalCheck, Verdict, check_goals_in};
use bridge_bidding::prove::{check_artificial_in, check_forcing_in, check_pass_or_correct_in, is_game, necessity_in};
use bridge_bidding::system::goal::Goal;
use bridge_bidding::system::flatten::{Branch, FlatPosition, flatten_at};
use bridge_bidding::system::compile::ambiguity;
use bridge_bidding::system::author::Authored;
use bridge_bidding::system::view::{AuctionView, Stage, Who};
use bridge_bidding::system::dstar::{self, DStar};
use bridge_bidding::system::{System, When};
use bridge_bidding::systems;
use std::sync::OnceLock;
use contract_bridge::auction::Call;
use contract_bridge::deck::full_deal;
use contract_bridge::{AbsoluteVulnerability, FullDeal, Hand, Seat, Suit};
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::collections::HashSet;
use std::error::Error;
use std::process::ExitCode;
use bridge_bidding::system::compile::UNAUTHORED_PASS;

mod double_dummy;
mod practice;

const USAGE: &str = "\
Usage: bridge-bidding [--system NAME] <COMMAND>
  NAME is leo_standard (the default) or alex_experimental.

  bridge-bidding hand <HAND>      Print facts about a hand, e.g. AKQ2.KJ3.Q72.J54
  bridge-bidding deal <DEAL>      Print facts about each hand of a PBN deal string
  bridge-bidding replay <FILE>    Replay every board in a PBN file
  bridge-bidding ambiguity        Show which discriminators the openings need
  bridge-bidding check            Prove the system consistent, its forcing bids forced, and each
                                  discriminator needed
  bridge-bidding findings         Prove the system consistent: the fast part of check
  bridge-bidding passes           Report what names each pass, and where a pass is unauthored
  bridge-bidding tree [CALL...]   Print a position call by call: TP bands, cards, other, not bid
  bridge-bidding tree --ordered [CALL...]   The same position as an ordered if/else list
  bridge-bidding proofs [CALL...] Print what each call at a position proves
  bridge-bidding unacceptable     List uncontested lines that can stop in a suit without 6-0, 5-2 or 4-4
  bridge-bidding games            Report how the bidding reaches or misses major, notrump and forced games (indicative)
  bridge-bidding deals <COUNT> [SEED]
                                  Bid random deals, North dealing
  bridge-bidding frequency [COUNT] [SEED]
                                  How often random deals use each generic node (default 1000 deals, seed 1)
  bridge-bidding bid <HAND> [CALL...]
                                  Choose a call for a hand after these calls
  bridge-bidding dstar [--hand HAND] [CALL...]
                                  Each seat's shown range and d, unbid opponents, the residual,
                                  d* (partner's expected TP less 10), the threshold shift and the LOTT
  bridge-bidding minima [--all]   Each competitive node's TP range at every overcalling, competitive
                                  support and reopening position (for diffing thresholds)
  bridge-bidding practice [SEED] [--silent]  Bid as South; N, E and W bid the system (--silent: E-W pass).
                                  Type calls like 1H, 2NT or P; q quits";

/// The system the commands use, from `--system NAME`
static SYSTEM: OnceLock<String> = OnceLock::new();

fn system_name() -> &'static str {
    SYSTEM.get().map_or(systems::NAMES[0], String::as_str)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(index) = args.iter().position(|arg| arg == "--system") {
        let Some(name) = args.get(index + 1).cloned() else {
            eprintln!("--system needs a name: one of {}", systems::NAMES.join(", "));
            return ExitCode::from(2);
        };
        if systems::by_name(&name).is_none() {
            eprintln!("unknown system {name:?}: expected one of {}", systems::NAMES.join(", "));
            return ExitCode::from(2);
        }
        args.drain(index..=index + 1);
        let _ = SYSTEM.set(name);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let result = match args[..] {
        ["hand", hand] => print_hand(hand),
        ["deal", deal] => print_deal(deal),
        ["replay", path] => replay_file(path),
        ["check"] => print_check(),
        ["proofs", ref calls @ ..] => print_proofs(calls),
        ["tree", "--ordered", ref calls @ ..] => print_tree(calls),
        ["tree", "--check"] => check_described(),
        ["tree", ref calls @ ..] => print_described(calls),
        ["ambiguity"] => print_ambiguity(),
        ["games"] => print_games(),
        ["suspect"] => print_suspect(),
        ["unacceptable"] => print_unacceptable(),
        ["findings"] => print_findings(),
        ["passes"] => print_passes(),
        ["bid", hand, ref calls @ ..] => print_bid(hand, calls),
        ["minima"] => print_minima(false),
        ["minima", "--all"] => print_minima(true),
        ["dstar", "--hand", hand, ref calls @ ..] => print_dstar(Some(hand), calls),
        ["dstar", ref calls @ ..] => print_dstar(None, calls),
        ["deals", count] => print_deals(count, None),
        ["deals", count, seed] => print_deals(count, Some(seed)),
        ["frequency"] => print_frequency("1000", "1"),
        ["frequency", count] => print_frequency(count, "1"),
        ["frequency", count, seed] => print_frequency(count, seed),
        ["practice"] => practice::practice(None, false),
        ["practice", "--silent"] => practice::practice(None, true),
        ["practice", seed] => practice::practice(Some(seed), false),
        ["practice", seed, "--silent"] | ["practice", "--silent", seed] => practice::practice(Some(seed), true),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_hand(hand: &str) -> Result<ExitCode, Box<dyn Error>> {
    let hand: Hand = hand.parse()?;
    println!("{hand}  {}", HandFacts::new(hand)?);
    Ok(ExitCode::SUCCESS)
}

fn print_deal(deal: &str) -> Result<ExitCode, Box<dyn Error>> {
    print_seats(&deal.parse()?)?;
    Ok(ExitCode::SUCCESS)
}

fn print_seats(deal: &FullDeal) -> Result<(), Box<dyn Error>> {
    for seat in Seat::ALL {
        let hand = deal[seat];
        println!("{seat}  {:<19} {}", hand.to_string(), HandFacts::new(hand)?);
    }
    Ok(())
}

/// A compiled system, everything wrong with it, and what its calls prove
struct Loaded {
    universe: Universe,
    authored: Authored,
    system: System,
    findings: Vec<Finding>,
    analysis: Analysis,
    /// Every pass, by the auction before it, and what names it
    passes: std::collections::HashMap<Vec<Call>, bridge_bidding::system::compile::PassRecord>,
    /// Positions flattened so far: flattening is only done where asked
    flat: std::cell::RefCell<std::collections::HashMap<Vec<Call>, Option<FlatPosition>>>,
}

impl Loaded {
    fn new(authored: &Authored, check_stages: bool) -> Self {
        let universe = Universe::new();
        let (compiled, analysis) = cache::compiled_and_checked(system_name(), authored, &universe, check_stages);
        let passes = compiled.passes.into_iter().map(|record| (record.auction.clone(), record)).collect();
        let findings = compiled.findings.into_iter().chain(analysis.findings.clone()).collect();

        Self {
            universe,
            authored: authored.clone(),
            system: compiled.system,
            findings,
            analysis,
            passes,
            flat: std::cell::RefCell::default(),
        }
    }

    /// The system being built
    fn mine() -> Self {
        Self::new(&systems::by_name(system_name()).expect("the system name was checked"), false)
    }

    /// Mine, also looking for nodes available outside their stage
    fn checking_stages() -> Self {
        Self::new(&systems::by_name(system_name()).expect("the system name was checked"), true)
    }

    /// The compiled system for the provers, from the cache: they'd otherwise
    /// compile it again
    fn context(&self) -> bridge_bidding::prove::Context<'_> {
        bridge_bidding::prove::Context::cached(system_name(), &self.authored, &self.universe)
    }

    /// The position after these calls as an ordered list, or `None` if
    /// nothing is authored there
    fn flat_at(&self, calls: &[Call]) -> Option<FlatPosition> {
        self.flat
            .borrow_mut()
            .entry(calls.to_vec())
            .or_insert_with(|| flatten_at(&self.system, &self.analysis, &self.universe, calls))
            .clone()
    }

    fn flat_node(&self, calls: &[Call]) -> Result<FlatPosition, Box<dyn Error>> {
        self.flat_at(calls).ok_or_else(|| format!("no rules after {}", node_name(calls)).into())
    }

    fn findings_at(&self, calls: &[Call]) -> Vec<&Finding> {
        let prefix = format!("{}:", node_name(calls));
        self.findings
            .iter()
            .filter(|finding| finding.to_string().starts_with(&prefix))
            .collect()
    }
}

fn parse_calls(calls: &[&str]) -> Result<Vec<Call>, Box<dyn Error>> {
    calls
        .iter()
        .map(|call| match call.as_bytes().first() {
            // `Call::from_str` panics on a leading multi-byte character.
            Some(byte) if byte.is_ascii() => Ok(call.parse::<Call>()?),
            _ => Err(format!("invalid call {call:?}").into()),
        })
        .collect()
}

/// Whether a finding is about a later seat, which repeats the first seat
fn is_later_seat(finding: &Finding) -> bool {
    finding.to_string().starts_with("P")
}

fn print_findings() -> Result<ExitCode, Box<dyn Error>> {
    let loaded = Loaded::checking_stages();
    let first: Vec<&Finding> = loaded.findings.iter().filter(|finding| !is_later_seat(finding)).collect();
    for finding in &first {
        println!("{finding}");
    }
    println!(
        "{} findings (first seat only); {} positions, {} calls",
        first.len(),
        loaded.system.positions.len(),
        loaded.analysis.proofs.len()
    );
    Ok(if first.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The total points from which a pass below game says the system is
/// incomplete there: nothing written lets so strong a hand bid
const STRONG_PASS: u8 = 20;

/// What names each pass (first seat only), the strong hands passing below
/// game, then the unauthored passes by situation, the most common first
fn print_passes() -> Result<ExitCode, Box<dyn Error>> {
    use bridge_bidding::system::compile::PassRecord;
    use std::collections::BTreeMap;

    let universe = Universe::new();
    let authored = systems::by_name(system_name()).expect("the system name was checked");
    let (compiled, _) = cache::compiled_and_checked(system_name(), &authored, &universe, false);
    let passes: Vec<&PassRecord> =
        compiled.passes.iter().filter(|record| record.auction.first() != Some(&Call::Pass)).collect();
    let show = |calls: &[Call]| {
        let mut shown: Vec<String> = calls.iter().map(ToString::to_string).collect();
        shown.push("?".to_owned());
        shown.join(" ")
    };

    let mut by_origin: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    for record in &passes {
        by_origin.entry(&record.origin).or_default()[usize::from(record.implicit)] += 1;
    }
    println!("What names each pass: points beside bids, and implicit points (nothing on offer)");
    for (origin, [beside, implicit]) in &by_origin {
        println!("  {beside:>6} {implicit:>6}  {origin}");
    }

    let mut groups: BTreeMap<(&str, bool), (usize, usize, Vec<&PassRecord>)> = BTreeMap::new();
    for record in passes.iter().filter(|record| record.unauthored > 0) {
        let group = groups.entry((&record.situation, record.implicit)).or_default();
        group.0 += 1;
        group.1 += record.unauthored;
        if group.2.len() < 5 {
            group.2.push(record);
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, (points, _, _))| core::cmp::Reverse(*points));
    let total: usize = groups.iter().map(|(_, (points, _, _))| points).sum();

    // Strong hands passing below game, other than to defend partner's double:
    // whatever names the pass (an authored placeholder, can't compete over
    // their raise, ...), the system has nothing written for them.
    let punitive = |origin: &str| origin.contains("penalty pass");
    let mut incomplete: Vec<&&PassRecord> = passes
        .iter()
        .filter(|record| record.strongest >= STRONG_PASS && !punitive(&record.origin))
        // Below game: passing a game or slam is no gap.
        .filter(|record| {
            !record.auction.iter().rev().find_map(|call| match call {
                Call::Bid(bid) => Some(*bid),
                _ => None,
            }).is_some_and(is_game)
        })
        .collect();
    incomplete.sort_by_key(|record| (core::cmp::Reverse(record.strongest), record.auction.len()));
    println!(
        "\nStrong hands ({STRONG_PASS}+ TP) passing below game, the system incomplete: {} points",
        incomplete.len()
    );
    for record in incomplete.iter().take(40) {
        println!("  up to {:>2} TP  {}  ({})", record.strongest, show(&record.auction), record.origin);
    }

    println!("\nUnauthored passes: {total} points");
    for ((situation, implicit), (points, hands, examples)) in &groups {
        let kind = if *implicit { "nothing on offer" } else { "beside bids" };
        println!("  {points} points ({hands} hand states): {situation}, {kind}");
        for record in examples {
            let example = record.example.map(|state| format!("  e.g. {state}")).unwrap_or_default();
            println!("      {}  ({} states){example}", show(&record.auction), record.unauthored);
        }
    }
    Ok(if total == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn print_check() -> Result<ExitCode, Box<dyn Error>> {
    let loaded = Loaded::checking_stages();
    let mut passed = true;

    if loaded.findings.is_empty() {
        println!(
            "Consistent: {} calls checked over {} hand states.",
            loaded.analysis.proofs.len(),
            loaded.universe.len()
        );
    } else {
        passed = false;
        let (later, first): (Vec<&Finding>, Vec<&Finding>) =
            loaded.findings.iter().partition(|finding| is_later_seat(finding));
        for finding in first {
            println!("{finding}");
        }
        if !later.is_empty() {
            println!("(and {} more in later seats, repeating the above)", later.len());
        }
    }

    let context = loaded.context();
    println!("\nDiscriminators (states summed over every position they apply to)");
    for necessity in necessity_in(&context) {
        if necessity.is_needed() {
            println!("  needed      {}: dropping it leaves {} tied states", necessity.name, necessity.ties);
        } else if necessity.changes > 0 {
            println!(
                "  decides     {}: takes priority; dropping it changes the call for {} states",
                necessity.name, necessity.changes
            );
        } else {
            println!("  redundant   {}: dropping it changes nothing", necessity.name);
        }
    }

    println!("\nForcing bids (opponents silent; first seat only)");
    for check in check_forcing_in(&context) {
        if check.auction.first() == Some(&Call::Pass) {
            continue;
        }
        let verdict = |result: &Result<(), String>| match result {
            Ok(()) => "ok".to_owned(),
            Err(why) => format!("FAILS ({why})"),
        };
        passed &= check.points.is_ok() && check.outcome.is_ok();
        println!(
            "  {} {} [{}, {}]\n      points {}; outcome {}",
            node_name(&check.auction),
            check.call,
            check.node,
            check.forcing,
            verdict(&check.points),
            verdict(&check.outcome)
        );
    }

    let pass_or_correct = check_pass_or_correct_in(&context);
    if !pass_or_correct.is_empty() {
        println!("\nPass or correct (opponents silent; first seat only)");
    }
    for check in pass_or_correct {
        if check.auction.first() == Some(&Call::Pass) {
            continue;
        }
        passed &= check.outcome.is_ok();
        let verdict = match &check.outcome {
            Ok(()) => "ok".to_owned(),
            Err(why) => format!("FAILS ({why})"),
        };
        println!("  {} {} [{}]: {verdict}", node_name(&check.auction), check.call, check.node);
    }

    // An artificial bid may hold its suit by luck somewhere (a key-card
    // answer, say): the declaration is wrong only if it always does.
    let bids = check_artificial_in(&context);
    let ever_artificial: HashSet<String> =
        bids.iter().filter(|check| !check.natural).map(|check| check.node.clone()).collect();
    let artificial: Vec<_> = bids
        .into_iter()
        .filter(|check| check.auction.first() != Some(&Call::Pass))
        .filter(|check| check.is_undeclared() || (check.is_wrong() && !ever_artificial.contains(&check.node)))
        .collect();
    if !artificial.is_empty() {
        println!("\nArtificial bids (a suit bid without 3+ cards, notrump without balanced; first seat only)");
    }
    for check in artificial {
        passed &= !check.is_wrong();
        let verdict = if check.is_wrong() { "FAILS: declared artificial, but natural" } else { "artificial, not declared" };
        println!("  {} {} [{}]: {verdict}", node_name(&check.auction), check.call, check.node);
    }

    Ok(if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn print_games() -> Result<ExitCode, Box<dyn Error>> {
    let loaded = Loaded::mine();
    let checks: Vec<GoalCheck> = check_goals_in(&loaded.context(), &Goal::ALL)
        .into_iter()
        .filter(|check| check.auction.first() != Some(&Call::Pass))
        .collect();

    let verdicts = [
        Verdict::Reached,
        Verdict::Missed,
        Verdict::NotBid,
        Verdict::RuledOut,
        Verdict::BadGame,
        Verdict::ForceDropped,
        Verdict::Unexplored,
        Verdict::NotrumpWithMajorFit,
        Verdict::NotrumpUncovered,
        Verdict::ClearMiss,
    ];
    for goal in Goal::ALL {
        for verdict in &verdicts {
            let found: Vec<&GoalCheck> =
                checks.iter().filter(|check| check.goal == goal && check.verdict == *verdict).collect();
            if found.is_empty() {
                continue;
            }
            println!("{goal}, {verdict}: {} (first seat only)", found.len());
            for check in found {
                println!("  {check}");
            }
            println!();
        }
    }
    // Indicative only: a report on the goal, not a proof the system must pass.
    Ok(ExitCode::SUCCESS)
}

/// Uncontested lines reaching a non-book 3NT with a suspect major
/// unstopped by both hands, and the hands not both balanced (a report)
fn print_suspect() -> Result<ExitCode, Box<dyn Error>> {
    let loaded = Loaded::mine();
    let context = loaded.context();
    let lines = bridge_bidding::prove::suspect::suspect_notrump(&context);
    let unsafe_pairs: u64 = lines.iter().map(|line| line.unsafe_pairs).sum();
    println!("3NT with a suspect major unstopped: {} lines, {unsafe_pairs} pairs", lines.len());
    for line in &lines {
        println!("  {line}");
    }
    Ok(ExitCode::SUCCESS)
}

fn print_unacceptable() -> Result<ExitCode, Box<dyn Error>> {
    let loaded = Loaded::mine();
    let found = bridge_bidding::prove::fits::check_unacceptable_in(&loaded.context());
    for line in &found {
        println!("{line}");
    }
    println!("{} lines can stop in an unacceptable suit contract", found.len());
    // Indicative: some lines (4-4-4-1 hands, say) have nowhere better to go.
    Ok(ExitCode::SUCCESS)
}

fn print_proofs(calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let calls = parse_calls(calls)?;
    let loaded = Loaded::mine();
    let node = loaded.flat_node(&calls)?;

    println!("{}", node_name(&calls));
    for proof in loaded.analysis.proofs.iter().filter(|proof| proof.auction == calls) {
        let branch = node.branches.iter().find(|branch| branch.call == proof.call);
        print_proof(&loaded, proof, branch);
    }
    Ok(ExitCode::SUCCESS)
}

fn print_proof(loaded: &Loaded, proof: &Proof, branch: Option<&Branch>) {
    // The proof's sets are in its layer: the slam layer's are bigger.
    let universe = loaded.universe.layer(proof.layer);
    let when = branch
        .and_then(|branch| branch.condition.as_ref())
        .map_or_else(|| "otherwise".to_owned(), ToString::to_string);
    println!("  {:<4} when {when}", proof.call.to_string());

    if let Some(summary) = universe.summary(&proof.hands) {
        println!("       proves {summary}");
    }

    let mut settled = Vec::new();
    for suit in Suit::DESC {
        for kind in SIDED_FITS {
            let status = sided_status(universe, &proof.hands, &proof.partner, suit, kind);
            if status != Status::Open {
                settled.push(format!("{suit} me {kind} {status}"));
            }
        }
    }
    if !settled.is_empty() {
        println!("       fits   {}", settled.join(", "));
    }
}

/// Describe every position, reporting any whose lines aren't exact
fn check_described() -> Result<ExitCode, Box<dyn Error>> {
    use rayon::prelude::*;
    let loaded = Loaded::mine();
    let started = std::time::Instant::now();
    let proofs: std::collections::HashMap<(&[Call], Call), &bridge_bidding::abstractions::state::StateSet> =
        loaded.analysis.proofs.iter().map(|proof| ((proof.auction.as_slice(), proof.call), &proof.hands)).collect();
    let bad: Vec<String> = loaded
        .system
        .positions
        .par_iter()
        .filter_map(|node| {
            let position = bridge_bidding::system::describe::describe_position(node, &loaded.universe, |call| proofs.get(&(node.auction.as_slice(), call)).copied())?;
            (!position.inexact.is_empty()).then(|| format!("{}: {:?}", node_name(&node.auction), position.inexact))
        })
        .collect();
    for line in &bad {
        println!("{line}");
    }
    println!("{} positions, {} not exact, {:.0?}", loaded.system.positions.len(), bad.len(), started.elapsed());
    Ok(if bad.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn print_described(calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let calls = parse_calls(calls)?;
    let loaded = Loaded::mine();
    let Some(position) = bridge_bidding::system::describe::describe_at(&loaded.system, &loaded.analysis, &loaded.universe, &calls) else {
        return Err(format!("no rules after {}", node_name(&calls)).into());
    };
    print!("{position}");
    print_unaffordable(&loaded, &calls);
    Ok(if position.inexact.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// Where every hand passes although bids are on offer (a menu every hand
/// here is too weak for), name the bids on offer
fn print_unaffordable(loaded: &Loaded, calls: &[Call]) {
    let only_pass = loaded.system.position(calls).is_some_and(|position| position.rules.iter().all(|rule| rule.call == Call::Pass));
    let Some(shown) = loaded.analysis.knowledge_at(calls).filter(|_| only_pass) else { return };
    let universe = loaded.universe.layer(loaded.system.position(calls).map_or_else(Default::default, |position| position.layer));
    let view = AuctionView::new(calls, universe, shown).with_history(loaded.system.history(calls));
    let offered: Vec<&str> = loaded
        .authored
        .nodes
        .iter()
        .filter(|node| node.pass_kind().is_none() && node.is_available(&view))
        .map(|node| node.name.as_str())
        .collect();
    if !offered.is_empty() {
        println!("  on offer, but no hand here can afford it: {}", offered.join(", "));
    }
}

fn print_tree(calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let calls = parse_calls(calls)?;
    let loaded = Loaded::mine();

    print!("{}", loaded.flat_node(&calls)?);
    print_unaffordable(&loaded, &calls);

    if let Some(shown) = loaded.analysis.knowledge_at(&calls) {
        let universe = loaded.universe.layer(loaded.system.position(&calls).map_or_else(Default::default, |position| position.layer));
        let view = AuctionView::new(&calls, universe, shown).with_history(loaded.system.history(&calls));
        println!("  nodes available here:");
        for node in loaded.authored.nodes.iter().filter(|node| node.is_available(&view)) {
            println!("    {} (when {})", node.name, node.availability());
            if !node.notes().is_empty() {
                println!("      {}", node.notes());
            }
        }
    }
    for finding in loaded.findings_at(&calls) {
        if matches!(finding, Finding::Overlap { .. }) {
            println!("  but not deterministic: {finding}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_ambiguity() -> Result<ExitCode, Box<dyn Error>> {
    let universe = Universe::new();
    let authored = systems::by_name(system_name()).expect("the system name was checked").without_discriminators();
    let report = ambiguity(&authored, &[], &universe);
    let describe = |hands| universe.summary(hands).map_or_else(String::new, |summary| summary.to_string());
    let example = |hands| universe.example(hands).map_or_else(String::new, |state| state.to_string());

    println!("What each opening node allows, before any discriminator");
    for offer in &report.offers {
        println!("  {:<4} {:>5} states  {}", offer.call.to_string(), offer.hands.count(), describe(&offer.hands));
    }

    let (within, between): (Vec<_>, Vec<_>) = report
        .contests
        .iter()
        .partition(|(a, b, _)| report.offers[*a].node == report.offers[*b].node);

    println!("\nWithin a node: needs a suit discriminator");
    for (a, b, hands) in within {
        let (a, b) = (&report.offers[*a], &report.offers[*b]);
        println!("  {:<14} {} vs {}: {} states, e.g. {}", a.node, a.call, b.call, hands.count(), example(hands));
    }

    println!("\nBetween nodes: needs a discriminator naming both");
    let mut pairs: Vec<(&str, &str, StateSet)> = Vec::new();
    for (a, b, hands) in between {
        let (a, b) = (report.offers[*a].node.as_str(), report.offers[*b].node.as_str());
        match pairs.iter_mut().find(|(x, y, _)| (*x, *y) == (a, b)) {
            Some(pair) => pair.2 = pair.2.or(hands),
            None => pairs.push((a, b, hands.clone())),
        }
    }
    for (a, b, hands) in &pairs {
        println!("  {a} vs {b}: {} states, e.g. {}", hands.count(), example(hands));
    }

    let nodes: Vec<&str> = authored.nodes.iter().map(|node| node.name.as_str()).collect();
    println!("\nNever contested: no discriminator needed");
    for (index, a) in nodes.iter().enumerate() {
        for b in &nodes[index + 1..] {
            if !pairs.iter().any(|(x, y, _)| (x, y) == (a, b) || (x, y) == (b, a)) {
                println!("  {a} vs {b}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Bid random deals with North dealing, showing each hand and the auction
fn print_deals(count: &str, seed: Option<&str>) -> Result<ExitCode, Box<dyn Error>> {
    let count: usize = count.parse()?;
    let seed: u64 = match seed {
        Some(seed) => seed.parse()?,
        None => rand::random(),
    };
    let mut rng = StdRng::seed_from_u64(seed);
    let loaded = Loaded::mine();

    println!("{count} deals, North dealing, nobody vulnerable (seed {seed})");
    for number in 1..=count {
        let mut board = Board::new(Seat::North, AbsoluteVulnerability::NONE, full_deal(&mut rng));
        let mut reasons = Vec::new();

        while let Some(seat) = board.to_act() {
            let calls = board.auction.to_vec();
            let state = HandState::of(board.deal[seat])?;
            let position = loaded.flat_at(&calls);
            let branch = position.as_ref().and_then(|position| position.choose(&state));

            // Positions with no rules pass, as do hands no rule takes.
            let call = branch.map_or(Call::Pass, |branch| branch.call);
            if let Some(condition) = branch.and_then(|branch| branch.condition.as_ref()) {
                reasons.push(format!("{seat} {call}: {condition}"));
            }
            board.auction.try_push(call)?;
        }

        println!("\nDeal {number}");
        print_seats(&board.deal)?;
        println!();
        print_auction(&board);
        println!("{}", outcome(&board));
        for reason in reasons {
            println!("  {reason}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Bid random deals as `deals` does and count how often each generic node
/// makes a call.  A call several nodes share credits every node naming it.
fn print_frequency(count: &str, seed: &str) -> Result<ExitCode, Box<dyn Error>> {
    use std::collections::{HashMap, HashSet};
    const UNAUTHORED: &str = UNAUTHORED_PASS;
    let count: usize = count.parse()?;
    let seed: u64 = seed.parse()?;
    let mut rng = StdRng::seed_from_u64(seed);
    let loaded = Loaded::mine();
    let rules: HashMap<(&[Call], Call), &bridge_bidding::system::Rule> = loaded
        .system
        .positions
        .iter()
        .flat_map(|position| position.rules.iter().map(|rule| ((position.auction.as_slice(), rule.call), rule)))
        .collect();

    // A node's copy in another stage is counted under its own name.
    let copies: HashMap<(&str, bridge_bidding::system::view::Stage), &str> = loaded
        .authored
        .nodes
        .iter()
        .filter_map(|node| Some(((node.menu(), node.declared_stage()?), node.name.as_str())))
        .collect();
    // name -> (deals using it, total uses)
    let mut tally: HashMap<String, (usize, usize)> = HashMap::new();
    for _ in 0..count {
        let mut board = Board::new(Seat::North, AbsoluteVulnerability::NONE, full_deal(&mut rng));
        let mut used = HashSet::new();
        while let Some(seat) = board.to_act() {
            let calls = board.auction.to_vec();
            let state = HandState::of(board.deal[seat])?;
            let call = loaded.system.choose(&calls, &state).map_or(Call::Pass, |rule| rule.call);
            // The nodes whose own condition this hand meets, where the rule
            // keeps them; else every node naming the call, or the pass's record.
            let rule = rules.get(&(calls.as_slice(), call));
            let met: Vec<&str> = rule
                .map(|rule| rule.why.iter().filter(|why| why.eligible.holds(&state)).map(|why| why.node.as_str()).collect())
                .unwrap_or_default();
            let origin = rule
                .and_then(|rule| rule.origin.as_deref())
                .or_else(|| loaded.passes.get(&calls).map(|record| record.origin.as_str()))
                .unwrap_or(UNAUTHORED);
            let nodes: Vec<&str> =
                if met.is_empty() { origin.split(bridge_bidding::system::ORIGIN_SEPARATOR).collect() } else { met };
            let stage = bridge_bidding::system::view::Stage::after(&calls);
            for node in nodes {
                let node = copies.get(&(node, stage)).copied().unwrap_or(node);
                tally.entry(node.to_owned()).or_default().1 += 1;
                used.insert(node.to_owned());
            }
            board.auction.try_push(call)?;
        }
        for node in used {
            tally.entry(node).or_default().0 += 1;
        }
    }

    let mut rows: Vec<(String, usize, usize)> = tally.iter().map(|(name, &(deals, uses))| (name.clone(), deals, uses)).collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
    println!("{count} deals, North dealing, nobody vulnerable (seed {seed})");
    println!("{:>6} {:>7} {:>6}  node", "deals", "share", "uses");
    for (name, deals, uses) in &rows {
        #[allow(clippy::cast_precision_loss)]
        let share = 100.0 * *deals as f64 / count.max(1) as f64;
        println!("{deals:>6} {share:>6.1}% {uses:>6}  {name}");
    }
    let never: Vec<&str> =
        loaded.authored.nodes.iter().map(|node| node.name.as_str()).filter(|name| !tally.contains_key(*name)).collect();
    println!("\nNever used ({} of {} nodes):", never.len(), loaded.authored.nodes.len());
    for name in never {
        println!("  {name}");
    }
    Ok(ExitCode::SUCCESS)
}

/// A call typed by the player: 1H, 1h, 2NT, 2N, P, pass
fn parse_typed_call(text: &str) -> Option<Call> {
    let text = text.trim().to_ascii_uppercase();
    let text = match text.as_str() {
        "PASS" => "P".to_owned(),
        _ => text.replace("NT", "N"),
    };
    parse_calls(&[text.as_str()]).ok()?.first().copied()
}

/// The auction as a table, a column per seat and the first call under the
/// dealer, with "?" where the next call goes when `waiting`
fn auction_table(board: &Board, waiting: bool) -> String {
    let header: String = Seat::ALL.map(|seat| format!("{:<6}", seat.letter())).concat();
    let mut cells: Vec<String> = (0..board.dealer as usize).map(|_| String::new()).collect();
    cells.extend(board.auction.iter().map(ToString::to_string));
    if waiting {
        cells.push("?".to_owned());
    }
    let mut table = format!("{}\n", header.trim_end());
    for row in cells.chunks(4) {
        let row: String = row.iter().map(|cell| format!("{cell:<6}")).collect();
        table.push_str(row.trim_end());
        table.push('\n');
    }
    table
}

fn print_bid(hand: &str, calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let state = HandState::of(hand.parse()?)?;
    let calls = parse_calls(calls)?;
    let loaded = Loaded::mine();
    let node = loaded.flat_node(&calls)?;

    let rules = &loaded.system.position(&calls).ok_or("no rules")?.rules;
    let made: Vec<String> = rules
        .iter()
        .filter(|rule| matches!(&rule.when, When::Pred(pred) if pred.holds(&state)))
        .map(|rule| rule.call.to_string())
        .collect();
    if made.len() > 1 {
        println!("{}  because no discriminator decides between them", made.join(" or "));
        return Ok(ExitCode::SUCCESS);
    }

    let Some(branch) = node.choose(&state) else {
        return Err(format!("no call for this hand after {}", node_name(&calls)).into());
    };
    let line = bridge_bidding::system::describe::describe_at(&loaded.system, &loaded.analysis, &loaded.universe, &calls).and_then(|position| {
        let layer = loaded.system.position(&calls).map(|node| node.layer)?;
        let (described, line) = position.find(loaded.universe.layer(layer), &state)?;
        Some(format!("→ {} | {line}", described.header()))
    });
    match (line, &branch.condition) {
        (Some(line), _) => println!("{line}"),
        (None, condition) => {
            println!("not a reachable position for this hand: it wouldn't have made the earlier calls");
            match condition {
                Some(pred) => println!("{}  because {pred}", branch.call),
                None => println!("{}  because no earlier call applies", branch.call),
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What the calls at these indices (one seat's) prove: the latest call with
/// a proof, or `None` if the seat hasn't called; a seat whose calls have no
/// proof shows anything
fn seat_summary(loaded: &Loaded, calls: &[Call], seat: usize) -> Option<Option<bridge_bidding::abstractions::state::Summary>> {
    if calls.len() <= seat {
        return None;
    }
    Some((seat..calls.len()).step_by(4).rev().find_map(|index| {
        let proof = loaded.analysis.proof(&calls[..index], calls[index])?;
        loaded.universe.layer(proof.layer).summary(&proof.hands)
    }))
}

/// d* for the seat about to call after these calls, from what each seat's
/// calls prove, and the opponents' proven fit
fn dstar_at(loaded: &Loaded, calls: &[Call]) -> (DStar, u8, Vec<Option<bridge_bidding::abstractions::state::Summary>>) {
    let actor = calls.len() % 4;
    let summaries: Vec<Option<Option<_>>> = (0..4).map(|offset| seat_summary(loaded, calls, (actor + offset) % 4)).collect();
    let ranges = core::array::from_fn(|who| {
        summaries[who].as_ref().map(|summary| summary.as_ref().map_or((0, bridge_bidding::abstractions::state::MAX_POINTS), |summary| summary.points))
    });
    let shortest = |who: usize, suit: usize| summaries[who].as_ref().and_then(Option::as_ref).map_or(0, |summary| summary.lengths[suit].0);
    let fit = (0..4).map(|suit| shortest(1, suit) + shortest(3, suit)).max().unwrap_or(0);
    let passed = core::array::from_fn(|who| (0..calls.len()).rev().find(|index| index % 4 == (actor + who) % 4).is_some_and(|index| calls[index] == Call::Pass));
    (DStar::new(ranges).with_passes(passed).with_declined(dstar::declined_overcalls(calls, calls.len())), fit, summaries.into_iter().map(Option::flatten).collect())
}

fn print_minima(all: bool) -> Result<ExitCode, Box<dyn Error>> {
    let loaded = Loaded::mine();
    for position in &loaded.system.positions {
        let stage = Stage::after(&position.auction);
        if !all && !matches!(stage, Stage::Overcalling | Stage::CompetitiveSupport | Stage::Reopening) {
            continue;
        }
        for rule in &position.rules {
            for why in &rule.why {
                let set = why.eligible.set(&loaded.universe);
                let range = loaded.universe.ranges(&set).map_or_else(|| "none".to_owned(), |((low, high), _)| format!("{low}-{high}"));
                println!("{stage:?}\t{}\t{}\t{}\t{range}", node_name(&position.auction), rule.call, why.node);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_dstar(hand: Option<&str>, calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let calls = parse_calls(calls)?;
    let d_me = match hand {
        Some(hand) => Some(f32::from(HandState::of(hand.parse()?)?.points()) - dstar::EVEN),
        None => None,
    };
    let loaded = Loaded::mine();
    let (star, fit, _) = dstar_at(&loaded, &calls);
    let stage = Stage::after(&calls);
    println!("{} ?   stage: {stage:?}", node_name(&calls));
    for (who, name) in dstar::SEATS.iter().zip(["me", "LHO", "partner", "RHO"]).skip(1) {
        match star.ranges[[Who::Me, Who::Lho, Who::Partner, Who::Rho].iter().position(|w| w == who).unwrap_or(0)] {
            Some((low, high)) => {
                let declined = star.reads_declined(*who);
                let read = if declined { format!(" (declined to overcall: read as {low}-{})", high.min(dstar::DECLINED_MAX)) } else { String::new() };
                println!("  {name:<8} {low:>2}-{high:<2} TP   d = {:+.2}{read}", star.d(*who));
            }
            None => println!("  {name:<8} no turn yet   d = 0"),
        }
    }
    let unbid = star.unbid_opps();
    println!("  unbid_opps = {unbid}");
    let (base, slope) = (star.value(0.0), star.slope());
    let resid_base = star.resid(0.0);
    println!(
        "  resid = -(d_me {:+.2} {:+.2}) / {} = {resid_base:+.2} - {:.2}·d_me",
        star.d(Who::Lho),
        star.d(Who::Rho),
        unbid + 1,
        1.0 / f32::from(unbid + 1)
    );
    if star.partner_turned() {
        println!("  d* = 50% resid + 50% d_partner ({:+.2}) = {base:+.2} - {slope:.2}·d_me", star.d(Who::Partner));
    } else {
        println!("  d* = resid = {base:+.2} - {slope:.2}·d_me");
    }
    if let Some(d_me) = d_me {
        println!("  with this hand: d_me = {d_me:+.0}, resid = {:+.2}, d* = {:+.2}, partner expected {:.1} TP", star.resid(d_me), star.value(d_me), dstar::EVEN + star.value(d_me));
    }
    match dstar::index_for(stage, dstar::advancing(&calls)) {
        Some(index) => println!(
            "  index {} ? (d_me {:+.0}): d* {:+.2}; here at that d_me {:+.2}: Δd* {:+.2}, requirements move {:+}",
            index.auction,
            index.d_me,
            index.value,
            star.value(index.d_me),
            dstar::delta(&star, index),
            dstar::shift_against(&star, index)
        ),
        None => println!("  no index hand prices this stage"),
    }
    let law = if matches!(stage, Stage::Overcalling | Stage::Reopening) { dstar::lott_of(fit) } else { 0 };
    println!("  LOTT: their proven fit {fit} cards, {law:+} (non-vulnerable{})", if matches!(stage, Stage::Overcalling | Stage::Reopening) { "" } else { "; not in this stage" });
    Ok(ExitCode::SUCCESS)
}

fn replay_file(path: &str) -> Result<ExitCode, Box<dyn Error>> {
    let boards = pbn::parse(&std::fs::read_to_string(path)?)?;
    let mut code = ExitCode::SUCCESS;

    for (index, PbnBoard { name, mut board, calls }) in boards.into_iter().enumerate() {
        if index > 0 {
            println!();
        }
        let name = name.unwrap_or_else(|| (index + 1).to_string());
        println!("Board {name}  dealer {}  vul {}", board.dealer, board.vul);
        print_seats(&board.deal)?;
        println!();

        let result = board.replay(&calls);
        print_auction(&board);

        if let Err(error) = result {
            println!("Illegal: {error}");
            code = ExitCode::FAILURE;
        } else {
            println!("{}", outcome(&board));
        }
    }
    Ok(code)
}

/// Print the auction as a table with one column per seat
fn print_auction(board: &Board) {
    // `Seat`'s `Display` ignores width, so pad its letter instead.
    let header: String = Seat::ALL.map(|seat| format!("{:<6}", seat.letter())).concat();
    println!("{}", header.trim_end());

    let padding = (0..board.dealer as usize).map(|_| String::new());
    let cells: Vec<String> = padding
        .chain(board.auction.iter().map(ToString::to_string))
        .collect();

    for row in cells.chunks(4) {
        let row: String = row.iter().map(|cell| format!("{cell:<6}")).collect();
        println!("{}", row.trim_end());
    }
}

fn outcome(board: &Board) -> String {
    match (board.contract(), board.declarer(), board.to_act()) {
        (Some(contract), Some(declarer), _) => format!("Contract: {contract} by {declarer}"),
        (_, _, Some(seat)) => format!("Auction unfinished: {seat} to act"),
        _ => "Passed out".to_owned(),
    }
}
