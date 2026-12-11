//! Command-line interface.

use bridge_bidding::abstractions::fit::{SIDED_FITS, sided_status};
use bridge_bidding::abstractions::knowledge::Status;
use bridge_bidding::abstractions::private::HandFacts;
use bridge_bidding::abstractions::state::{HandState, StateSet, Summary, Universe};
use bridge_bidding::abstractions::vocabulary;
use bridge_bidding::board::Board;
use bridge_bidding::check::{Analysis, Finding, Proof, check, node_name};
use bridge_bidding::io::pbn::{self, PbnBoard};
use bridge_bidding::prove::goals::{GoalCheck, Verdict, check_games};
use bridge_bidding::prove::{check_artificial, check_forcing, check_pass_or_correct, necessity};
use bridge_bidding::system::goal::Goal;
use bridge_bidding::system::flatten::{Branch, FlatPosition, flatten_at};
use bridge_bidding::system::compile::{ambiguity, compile};
use bridge_bidding::system::author::Authored;
use bridge_bidding::system::view::AuctionView;
use bridge_bidding::system::{System, When};
use bridge_bidding::systems;
use std::sync::OnceLock;
use contract_bridge::auction::Call;
use contract_bridge::deck::full_deal;
use contract_bridge::{AbsoluteVulnerability, FullDeal, Hand, Seat, Suit};
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::error::Error;
use std::io::{BufRead, Write};
use std::process::ExitCode;

const USAGE: &str = "\
Usage: bridge-bidding [--system NAME] <COMMAND>
  NAME is leo_standard (the default) or alex_experimental.

  bridge-bidding hand <HAND>      Print facts about a hand, e.g. AKQ2.KJ3.Q72.J54
  bridge-bidding deal <DEAL>      Print facts about each hand of a PBN deal string
  bridge-bidding replay <FILE>    Replay every board in a PBN file
  bridge-bidding ambiguity        Show which discriminators the openings need
  bridge-bidding check            Prove the system consistent, and test its discriminators
  bridge-bidding findings         Prove the system consistent: the fast part of check
  bridge-bidding tree [CALL...]   Print a position as an if/else list
  bridge-bidding proofs [CALL...] Print what each call at a position proves
  bridge-bidding games            Report how the bidding reaches or misses major, notrump and forced games (indicative)
  bridge-bidding deals <COUNT> [SEED]
                                  Bid random deals, North dealing
  bridge-bidding frequency [COUNT] [SEED]
                                  How often random deals use each generic node (default 1000 deals, seed 1)
  bridge-bidding bid <HAND> [CALL...]
                                  Choose a call for a hand after these calls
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
        ["tree", ref calls @ ..] => print_tree(calls),
        ["ambiguity"] => print_ambiguity(),
        ["games"] => print_games(),
        ["findings"] => print_findings(),
        ["bid", hand, ref calls @ ..] => print_bid(hand, calls),
        ["deals", count] => print_deals(count, None),
        ["deals", count, seed] => print_deals(count, Some(seed)),
        ["frequency"] => print_frequency("1000", "1"),
        ["frequency", count] => print_frequency(count, "1"),
        ["frequency", count, seed] => print_frequency(count, seed),
        ["practice"] => practice(None, false),
        ["practice", "--silent"] => practice(None, true),
        ["practice", seed] => practice(Some(seed), false),
        ["practice", seed, "--silent"] | ["practice", "--silent", seed] => practice(Some(seed), true),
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
    /// Positions flattened so far: flattening is only done where asked
    flat: std::cell::RefCell<std::collections::HashMap<Vec<Call>, Option<FlatPosition>>>,
}

impl Loaded {
    fn new(authored: &Authored) -> Self {
        let universe = Universe::new();
        let compiled = compile(authored, &universe);
        let analysis = check(&compiled.system, &vocabulary::all(), &universe);
        let findings = compiled.findings.into_iter().chain(analysis.findings.clone()).collect();

        Self {
            universe,
            authored: authored.clone(),
            system: compiled.system,
            findings,
            analysis,
            flat: std::cell::RefCell::default(),
        }
    }

    /// The system being built
    fn mine() -> Self {
        Self::new(&systems::by_name(system_name()).expect("the system name was checked"))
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
    let loaded = Loaded::mine();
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

fn print_check() -> Result<ExitCode, Box<dyn Error>> {
    let loaded = Loaded::mine();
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

    println!("\nDiscriminators (states summed over every position they apply to)");
    for necessity in necessity(&loaded.authored, &loaded.universe) {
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
    for check in check_forcing(&loaded.authored, &loaded.universe) {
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

    let pass_or_correct = check_pass_or_correct(&loaded.authored, &loaded.universe);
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

    let artificial: Vec<_> = check_artificial(&loaded.authored, &loaded.universe)
        .into_iter()
        .filter(|check| check.auction.first() != Some(&Call::Pass) && (check.is_wrong() || check.is_undeclared()))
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
    let checks: Vec<GoalCheck> = check_games(&loaded.authored, &loaded.universe)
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
    let universe = &loaded.universe;
    let when = branch
        .and_then(|branch| branch.condition.as_ref())
        .map_or_else(|| "otherwise".to_owned(), ToString::to_string);
    println!("  {:<4} when {when}", proof.call.to_string());

    if let Some(summary) = public_summary(loaded, &proof.auction, &proof.hands) {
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

fn print_tree(calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let calls = parse_calls(calls)?;
    let loaded = Loaded::mine();

    print!("{}", loaded.flat_node(&calls)?);

    if let Some(shown) = loaded.analysis.knowledge_at(&calls) {
        let view = AuctionView::new(&calls, &loaded.universe, shown).with_history(loaded.system.history(&calls));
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
    const UNAUTHORED: &str = "unauthored pass";
    let count: usize = count.parse()?;
    let seed: u64 = seed.parse()?;
    let mut rng = StdRng::seed_from_u64(seed);
    let loaded = Loaded::mine();
    let origins: HashMap<(&[Call], Call), &str> = loaded
        .system
        .positions
        .iter()
        .flat_map(|position| {
            position.rules.iter().filter_map(|rule| Some(((position.auction.as_slice(), rule.call), rule.origin.as_deref()?)))
        })
        .collect();

    // name -> (deals using it, total uses)
    let mut tally: HashMap<String, (usize, usize)> = HashMap::new();
    for _ in 0..count {
        let mut board = Board::new(Seat::North, AbsoluteVulnerability::NONE, full_deal(&mut rng));
        let mut used = HashSet::new();
        while let Some(seat) = board.to_act() {
            let calls = board.auction.to_vec();
            let state = HandState::of(board.deal[seat])?;
            let position = loaded.flat_at(&calls);
            let call = position.as_ref().and_then(|position| position.choose(&state)).map_or(Call::Pass, |branch| branch.call);
            let origin = origins.get(&(calls.as_slice(), call)).copied().unwrap_or(UNAUTHORED);
            for node in origin.split(bridge_bidding::system::ORIGIN_SEPARATOR) {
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

/// The system's call for a hand here, with the node that makes it and why
struct Advice {
    call: Call,
    node: Option<String>,
    reason: String,
}

fn advise(loaded: &Loaded, calls: &[Call], state: &HandState) -> Advice {
    let position = loaded.flat_at(calls);
    let branch = position.as_ref().and_then(|position| position.choose(state));
    let Some(branch) = branch else {
        return Advice { call: Call::Pass, node: None, reason: "nothing is authored here: pass".to_owned() };
    };
    let rule = loaded
        .system
        .positions
        .iter()
        .find(|position| position.auction == calls)
        .and_then(|position| position.rules.iter().find(|rule| rule.call == branch.call));
    let reason = branch
        .condition
        .as_ref()
        .map_or_else(|| "no earlier call applies".to_owned(), ToString::to_string);
    Advice { call: branch.call, node: rule.and_then(|rule| rule.origin.clone()), reason }
}

/// What a call at this point proves, in one line
fn proves(loaded: &Loaded, calls: &[Call], call: Call) -> String {
    loaded
        .analysis
        .proofs
        .iter()
        .find(|proof| proof.auction == calls && proof.call == call)
        .and_then(|proof| public_summary(loaded, calls, &proof.hands))
        .map_or_else(|| "isn't authored here, so it shows nothing new".to_owned(), |summary| format!("proves {summary}"))
}

/// What these hands, calling after `calls`, are known to hold: the engine
/// already bounds each seat by the deal (40 HCP, 13 cards a suit)
fn public_summary(loaded: &Loaded, _calls: &[Call], hands: &StateSet) -> Option<Summary> {
    loaded.universe.summary(hands)
}

fn describe_node(loaded: &Loaded, node: Option<&str>) -> String {
    let Some(name) = node else { return "no node".to_owned() };
    let notes = loaded.authored.nodes.iter().find(|node| node.name == name).map(|node| node.notes().to_owned());
    match notes {
        Some(notes) if !notes.is_empty() => format!("node \"{name}\": {notes}"),
        _ => format!("node \"{name}\""),
    }
}

/// Bid as South against the system: North follows it, East and West pass
fn practice(seed: Option<&str>, silent: bool) -> Result<ExitCode, Box<dyn Error>> {
    let seed: u64 = match seed {
        Some(seed) => seed.parse()?,
        None => rand::random(),
    };
    let mut rng = StdRng::seed_from_u64(seed);
    let loaded = Loaded::mine();
    let mut input = std::io::stdin().lock().lines();
    let (mut asked, mut matched) = (0, 0);

    let opponents = if silent { "East and West pass" } else { "East and West bid it too" };
    println!("Practice as South (seed {seed}). Partner North bids the system; {opponents}.");
    println!("Type calls like 1H, 2NT or P. q quits.");
    for number in 1.. {
        let dealer = Seat::ALL[(number - 1) % 4];
        let mut board = Board::new(dealer, AbsoluteVulnerability::NONE, full_deal(&mut rng));
        let hand = board.deal[Seat::South];
        let state = HandState::of(hand)?;
        println!("\nDeal {number}, {dealer} deals");
        println!("South  {hand}  {}", brief(hand)?);

        while let Some(seat) = board.to_act() {
            let calls = board.auction.to_vec();
            let call = match seat {
                Seat::East | Seat::West if silent => Call::Pass,
                Seat::North | Seat::East | Seat::West => advise(&loaded, &calls, &HandState::of(board.deal[seat])?).call,
                Seat::South => {
                    let advice = advise(&loaded, &calls, &state);
                    let typed = loop {
                        print!("{}South? ", auction_table(&board, true));
                        std::io::stdout().flush()?;
                        let Some(line) = input.next().transpose()? else {
                            println!();
                            return Ok(summary(asked, matched));
                        };
                        if line.trim().eq_ignore_ascii_case("q") {
                            return Ok(summary(asked, matched));
                        }
                        match parse_typed_call(&line) {
                            Some(call) if board.auction.clone().try_push(call).is_ok() => break call,
                            Some(call) => println!("{call} isn't legal here"),
                            None => println!("didn't understand {:?}: try 1H, 2NT or P", line.trim()),
                        }
                    };
                    asked += 1;
                    if typed == advice.call {
                        matched += 1;
                        println!("  ✓ {typed}: {}", describe_node(&loaded, advice.node.as_deref()));
                    } else {
                        println!("  ✗ you bid {typed}; the system bids {}", advice.call);
                        println!("    because {}", advice.reason);
                        println!("    {}", describe_node(&loaded, advice.node.as_deref()));
                        println!("    {} {}", advice.call, proves(&loaded, &calls, advice.call));
                        println!("    {typed} {}", proves(&loaded, &calls, typed));
                        println!("    (the auction goes on with {})", advice.call);
                    }
                    advice.call
                }
            };
            board.auction.try_push(call)?;
        }

        println!();
        for seat in Seat::ALL {
            println!("{seat}  {:<19} {}", board.deal[seat].to_string(), brief(board.deal[seat])?);
        }
        println!();
        print!("{}", auction_table(&board, false));
        println!("{}", outcome(&board));
        println!("What each call proved:");
        let calls = board.auction.to_vec();
        let mut seat = dealer;
        for (index, call) in calls.iter().enumerate() {
            if matches!(seat, Seat::North | Seat::South) {
                println!("  {seat} {call} {}", proves(&loaded, &calls[..index], *call));
            }
            seat = seat.lho();
        }
        print!("Enter for the next deal, q to quit: ");
        std::io::stdout().flush()?;
        match input.next().transpose()? {
            Some(line) if !line.trim().eq_ignore_ascii_case("q") => {}
            _ => return Ok(summary(asked, matched)),
        }
    }
    Ok(summary(asked, matched))
}

fn summary(asked: usize, matched: usize) -> ExitCode {
    println!("\n{matched} of {asked} calls matched the system.");
    ExitCode::SUCCESS
}

/// A hand's HCP and shape, without the losing-trick counts
fn brief(hand: Hand) -> Result<String, Box<dyn Error>> {
    let facts = HandFacts::new(hand)?;
    let full = facts.to_string();
    // "12 HCP  LTC 7  NLTC 7.5  4=3=3=3 (...)": keep HCP and the shape.
    let shape = full.split("  ").skip(3).collect::<Vec<_>>().join("  ");
    Ok(format!("{:>2} HCP  {shape}", facts.hcp))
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

    let rules = &loaded.system.positions.iter().find(|node| node.auction == calls).ok_or("no rules")?.rules;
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
    match &branch.condition {
        Some(pred) => println!("{}  because {pred}", branch.call),
        None => println!("{}  because no earlier call applies", branch.call),
    }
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
