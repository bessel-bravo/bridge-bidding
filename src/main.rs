//! Command-line interface.

use bridge_bidding::abstractions::fit::{FIT_KINDS, FitStatus, sided_status};
use bridge_bidding::abstractions::private::HandFacts;
use bridge_bidding::abstractions::state::{HandState, Universe};
use bridge_bidding::abstractions::vocabulary;
use bridge_bidding::board::Board;
use bridge_bidding::check::{Analysis, Proof, check, node_name};
use bridge_bidding::io::pbn::{self, PbnBoard};
use bridge_bidding::system::{System, When, demo};
use contract_bridge::auction::Call;
use contract_bridge::{FullDeal, Hand, Seat, Suit};
use std::error::Error;
use std::process::ExitCode;

const USAGE: &str = "\
Usage:
  bridge-bidding hand <HAND>      Print facts about a hand, e.g. AKQ2.KJ3.Q72.J54
  bridge-bidding deal <DEAL>      Print facts about each hand of a PBN deal string
  bridge-bidding replay <FILE>    Replay every board in a PBN file
  bridge-bidding check            Prove the demo system consistent, or list why not
  bridge-bidding proofs           Print what each call of the demo system proves
  bridge-bidding bid <HAND> [CALL...]
                                  Choose a call for a hand after these calls";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let result = match args[..] {
        ["hand", hand] => print_hand(hand),
        ["deal", deal] => print_deal(deal),
        ["replay", path] => replay_file(path),
        ["check"] => print_check(),
        ["proofs"] => print_proofs(),
        ["bid", hand, ref calls @ ..] => print_bid(hand, calls),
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

fn analyze(universe: &Universe) -> Analysis {
    check(&demo::system(), &vocabulary::all(), universe)
}

fn print_check() -> Result<ExitCode, Box<dyn Error>> {
    let universe = Universe::new();
    let analysis = analyze(&universe);

    if analysis.findings.is_empty() {
        println!(
            "Consistent: {} calls checked over {} hand states.",
            analysis.proofs.len(),
            universe.len()
        );
        return Ok(ExitCode::SUCCESS);
    }
    for finding in &analysis.findings {
        println!("{finding}");
    }
    Ok(ExitCode::FAILURE)
}

fn print_proofs() -> Result<ExitCode, Box<dyn Error>> {
    let universe = Universe::new();
    let system = demo::system();
    let mut last = None;

    for proof in analyze(&universe).proofs {
        if last.as_ref() != Some(&proof.auction) {
            println!("\n{}", node_name(&proof.auction));
            last = Some(proof.auction.clone());
        }
        print_proof(&universe, &system, &proof);
    }
    Ok(ExitCode::SUCCESS)
}

fn print_proof(universe: &Universe, system: &System, proof: &Proof) {
    let rule = system
        .nodes
        .iter()
        .find(|node| node.auction == proof.auction)
        .and_then(|node| node.rules.iter().find(|rule| rule.call == proof.call));

    let when = match rule.map(|rule| &rule.when) {
        Some(When::Pred(pred)) => pred.to_string(),
        _ => "otherwise".to_owned(),
    };
    println!("  {:<4} when {when}", proof.call.to_string());

    if let Some(summary) = universe.summary(&proof.hands) {
        println!("       proves {summary}");
    }

    let mut settled = Vec::new();
    for suit in Suit::DESC {
        for kind in FIT_KINDS {
            let mut note = |this, other, side: &str| {
                match sided_status(universe, this, other, suit, kind) {
                    FitStatus::Proven => settled.push(format!("{suit} {kind}{side} proven")),
                    FitStatus::Denied => settled.push(format!("{suit} {kind}{side} denied")),
                    FitStatus::Open => {}
                }
            };
            if kind.is_symmetric() {
                note(&proof.hands, &proof.partner, "");
            } else {
                note(&proof.hands, &proof.partner, " (long here)");
                note(&proof.partner, &proof.hands, " (short here)");
            }
        }
    }
    if !settled.is_empty() {
        println!("       fits   {}", settled.join(", "));
    }
}

fn print_bid(hand: &str, calls: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let state = HandState::of(hand.parse()?)?;
    let calls = calls
        .iter()
        .map(|call| match call.as_bytes().first() {
            Some(byte) if byte.is_ascii() => Ok(call.parse::<Call>()?),
            _ => Err(format!("invalid call {call:?}").into()),
        })
        .collect::<Result<Vec<Call>, Box<dyn Error>>>()?;

    let system = demo::system();
    let Some(rule) = system.choose(&calls, &state) else {
        return Err(format!("no rules after {}", node_name(&calls)).into());
    };

    match &rule.when {
        When::Pred(pred) => println!("{}  because {pred}", rule.call),
        When::Otherwise => println!("{}  because no other call applies", rule.call),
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
