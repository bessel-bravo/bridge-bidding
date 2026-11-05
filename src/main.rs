//! Command-line interface.

use bridge_bidding::abstractions::private::HandFacts;
use bridge_bidding::board::Board;
use bridge_bidding::io::pbn::{self, PbnBoard};
use contract_bridge::{FullDeal, Hand, Seat};
use std::error::Error;
use std::process::ExitCode;

const USAGE: &str = "\
Usage:
  bridge-bidding hand <HAND>      Print facts about a hand, e.g. AKQ2.KJ3.Q72.J54
  bridge-bidding deal <DEAL>      Print facts about each hand of a PBN deal string
  bridge-bidding replay <FILE>    Replay every board in a PBN file";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let result = match args[..] {
        ["hand", hand] => print_hand(hand),
        ["deal", deal] => print_deal(deal),
        ["replay", path] => replay_file(path),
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
