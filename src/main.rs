//! Command-line interface.

use bridge_bidding::abstractions::fit::{SIDED_FITS, sided_status};
use bridge_bidding::abstractions::knowledge::Status;
use bridge_bidding::abstractions::private::HandFacts;
use bridge_bidding::abstractions::state::{HandState, StateSet, Universe};
use bridge_bidding::abstractions::vocabulary;
use bridge_bidding::board::Board;
use bridge_bidding::check::{Analysis, Finding, Proof, check, node_name};
use bridge_bidding::io::pbn::{self, PbnBoard};
use bridge_bidding::prove::{check_forcing, necessity};
use bridge_bidding::system::flatten::{Branch, FlatPosition, flatten};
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
use std::process::ExitCode;

const USAGE: &str = "\
Usage: bridge-bidding [--system NAME] <COMMAND>
  NAME is leo_standard (the default) or alex_experimental.

  bridge-bidding hand <HAND>      Print facts about a hand, e.g. AKQ2.KJ3.Q72.J54
  bridge-bidding deal <DEAL>      Print facts about each hand of a PBN deal string
  bridge-bidding replay <FILE>    Replay every board in a PBN file
  bridge-bidding ambiguity        Show which discriminators the openings need
  bridge-bidding check            Prove the system consistent, and test its discriminators
  bridge-bidding tree [CALL...]   Print a position as an if/else list
  bridge-bidding proofs [CALL...] Print what each call at a position proves
  bridge-bidding deals <COUNT> [SEED]
                                  Bid random deals, North dealing
  bridge-bidding bid <HAND> [CALL...]
                                  Choose a call for a hand after these calls";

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
        ["bid", hand, ref calls @ ..] => print_bid(hand, calls),
        ["deals", count] => print_deals(count, None),
        ["deals", count, seed] => print_deals(count, Some(seed)),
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
        }
    }

    /// The system being built
    fn mine() -> Self {
        Self::new(&systems::by_name(system_name()).expect("the system name was checked"))
    }

    fn flat(&self) -> Vec<FlatPosition> {
        flatten(&self.system, &self.analysis, &self.universe)
    }

    fn flat_node(&self, calls: &[Call]) -> Result<FlatPosition, Box<dyn Error>> {
        self.flat()
            .into_iter()
            .find(|node| node.auction == calls)
            .ok_or_else(|| format!("no rules after {}", node_name(calls)).into())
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
        } else {
            println!(
                "  not needed  {}: a choice; dropping it changes the call for {} states",
                necessity.name, necessity.changes
            );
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

    Ok(if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn print_proofs(calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let calls = parse_calls(calls)?;
    let loaded = Loaded::mine();
    let node = loaded.flat_node(&calls)?;

    println!("{}", node_name(&calls));
    for proof in loaded.analysis.proofs.iter().filter(|proof| proof.auction == calls) {
        let branch = node.branches.iter().find(|branch| branch.call == proof.call);
        print_proof(&loaded.universe, proof, branch);
    }
    Ok(ExitCode::SUCCESS)
}

fn print_proof(universe: &Universe, proof: &Proof, branch: Option<&Branch>) {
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
    let flat = loaded.flat();

    println!("{count} deals, North dealing, nobody vulnerable (seed {seed})");
    for number in 1..=count {
        let mut board = Board::new(Seat::North, AbsoluteVulnerability::NONE, full_deal(&mut rng));
        let mut reasons = Vec::new();

        while let Some(seat) = board.to_act() {
            let calls = board.auction.to_vec();
            let state = HandState::of(board.deal[seat])?;
            let branch = flat
                .iter()
                .find(|position| position.auction == calls)
                .and_then(|position| position.choose(&state));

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
