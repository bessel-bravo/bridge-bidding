//! Practice: bid South against the system, on one screen redrawn in place.
//!
//! The screen shows, top to bottom: the deal's header, my hand (or all four
//! once the bidding is over), a table per player of what their calls have
//! proved publicly, the auction, what was said about the latest call, and
//! the prompt.  Every call redraws it, so the prompt stays in one place.

use crate::{Loaded, auction_table, outcome, parse_typed_call};
use bridge_bidding::abstractions::state::{HandState, Summary};
use bridge_bidding::board::Board;
use bridge_bidding::system::compile::UNAUTHORED_PASS;
use contract_bridge::auction::Call;
use contract_bridge::deck::full_deal;
use contract_bridge::{AbsoluteVulnerability, Hand, Seat, Suit};
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::error::Error;
use std::io::{BufRead, Write};
use std::process::ExitCode;

const BOLD: &str = "\x1b[1m";
const PLAIN: &str = "\x1b[0m";
const CLEAR: &str = "\x1b[2J\x1b[H";

const HELP: &str = "\
Commands:
  1H, 2NT, P, X ...  make a call (pass, double and redouble too)
  help, -help, ?     this list
  q                  quit
Once the bidding is over:
  Enter              the next deal
  explain            walk through the bidding a call at a time (Enter: next call)";

/// The suits top down, as tables and hands show them
const SUITS: [Suit; 4] = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs];

/// One deal being practised
struct Deal<'a> {
    loaded: &'a Loaded,
    header: String,
    board: Board,
    /// How many of the auction's calls the tables reflect
    shown: usize,
    /// Whether the true values and all four hands are shown
    revealed: bool,
    /// What was said about the latest call
    feedback: Vec<String>,
}

/// Bid as South against the system: North follows it, and East and West do
/// too unless `silent`
pub fn practice(seed: Option<&str>, silent: bool) -> Result<ExitCode, Box<dyn Error>> {
    let seed: u64 = match seed {
        Some(seed) => seed.parse()?,
        None => rand::random(),
    };
    let mut rng = StdRng::seed_from_u64(seed);
    let loaded = Loaded::mine();
    let mut input = std::io::stdin().lock().lines();
    let (mut asked, mut matched) = (0, 0);
    let opponents = if silent { "East and West pass" } else { "East and West bid it too" };

    for number in 1.. {
        let dealer = Seat::ALL[(number - 1) % 4];
        let board = Board::new(dealer, AbsoluteVulnerability::NONE, full_deal(&mut rng));
        let header = format!("Practice as South (seed {seed}): partner bids the system; {opponents}.  Deal {number}, {dealer} deals.");
        let mut deal = Deal { loaded: &loaded, header, board, shown: 0, revealed: false, feedback: vec!["help lists the commands".to_owned()] };
        let state = HandState::of(deal.board.deal[Seat::South])?;

        while let Some(seat) = deal.board.to_act() {
            let calls = deal.board.auction.to_vec();
            let call = match seat {
                Seat::East | Seat::West if silent => Call::Pass,
                Seat::North | Seat::East | Seat::West => {
                    advise(&loaded, &calls, &HandState::of(deal.board.deal[seat])?).call
                }
                Seat::South => {
                    let advice = advise(&loaded, &calls, &state);
                    let typed = loop {
                        deal.shown = deal.board.auction.len();
                        deal.draw(&format!("[{matched}/{asked} matched] South? "))?;
                        let Some(line) = input.next().transpose()? else {
                            println!();
                            return Ok(summary(asked, matched));
                        };
                        let line = line.trim();
                        if line.eq_ignore_ascii_case("q") {
                            return Ok(summary(asked, matched));
                        }
                        if ["help", "-help", "?"].contains(&line.to_ascii_lowercase().as_str()) {
                            deal.feedback = HELP.lines().map(ToOwned::to_owned).collect();
                            continue;
                        }
                        match parse_typed_call(line) {
                            Some(call) if deal.board.auction.clone().try_push(call).is_ok() => break call,
                            Some(call) => deal.feedback = vec![format!("{call} isn't legal here")],
                            None => deal.feedback = vec![format!("didn't understand {line:?}: try 1H, 2NT or P (help lists commands)")],
                        }
                    };
                    asked += 1;
                    deal.feedback = if typed == advice.call {
                        matched += 1;
                        let mut lines = vec![format!("✓ {typed}")];
                        lines.extend(advice.lines());
                        lines
                    } else {
                        let mut lines = vec![format!("✗ you bid {typed}; the system bids {}", advice.call)];
                        lines.extend(advice.lines());
                        lines.push(format!("(the auction goes on with {})", advice.call));
                        lines
                    };
                    advice.call
                }
            };
            deal.board.auction.try_push(call)?;
        }

        // The bidding is over: reveal, then the next deal or a walk through.
        deal.revealed = true;
        deal.shown = deal.board.auction.len();
        deal.feedback.push(outcome(&deal.board));
        loop {
            deal.draw("Enter for the next deal, explain to walk through the bidding, q to quit: ")?;
            let Some(line) = input.next().transpose()? else { return Ok(summary(asked, matched)) };
            match line.trim().to_ascii_lowercase().as_str() {
                "q" => return Ok(summary(asked, matched)),
                "explain" => {
                    if !deal.explain(&mut input)? {
                        return Ok(summary(asked, matched));
                    }
                }
                "help" | "-help" | "?" => deal.feedback = HELP.lines().map(ToOwned::to_owned).collect(),
                _ => break,
            }
        }
    }
    Ok(summary(asked, matched))
}

fn summary(asked: usize, matched: usize) -> ExitCode {
    println!("\n{matched} of {asked} calls matched the system.");
    ExitCode::SUCCESS
}

impl Deal<'_> {
    /// Step through the auction a call at a time; false if the player quit
    fn explain(&mut self, input: &mut impl Iterator<Item = std::io::Result<String>>) -> Result<bool, Box<dyn Error>> {
        let calls = self.board.auction.to_vec();
        for index in 0..calls.len() {
            let seat = seat_of(self.board.dealer, index);
            let call = calls[index];
            let advice = advise(self.loaded, &calls[..index], &HandState::of(self.board.deal[seat])?);
            let mut lines = vec![format!("Call {} of {}: {seat} {call}", index + 1, calls.len())];
            if advice.call == call {
                lines.extend(advice.lines());
            } else {
                // A silent opponent, or South's own miss (the auction went on
                // with the system's call, so this doesn't happen for South).
                lines.push(format!("the system would bid {} with this hand ({seat} called {call} instead)", advice.call));
                lines.extend(advice.lines());
            }
            self.feedback = lines;
            self.shown = index + 1;
            self.draw("Enter for the next call, q to stop: ")?;
            match input.next().transpose()? {
                Some(line) if line.trim().eq_ignore_ascii_case("q") => break,
                Some(_) => {}
                None => return Ok(false),
            }
        }
        self.shown = calls.len();
        self.feedback = vec![outcome(&self.board)];
        Ok(true)
    }

    /// Redraw the whole screen, ending with the prompt
    ///
    /// The tables sit like a bridge diagram, about 80 columns wide: North
    /// on top, West and East either side of the auction, South below, each
    /// hand under its table (mine always, everyone's once the bidding ends).
    fn draw(&self, prompt: &str) -> Result<(), Box<dyn Error>> {
        let calls = &self.board.auction.to_vec()[..self.shown];
        let block = |seat: Seat| -> Result<Vec<String>, Box<dyn Error>> {
            let mut lines = self.table(seat, calls)?;
            if self.revealed || seat == Seat::South {
                // "18 HCP  3=4=3=3", without the pattern and class, to fit a column
                let brief = crate::brief(self.board.deal[seat])?;
                lines.push(brief.split(" (").next().unwrap_or_default().trim().to_owned());
                lines.extend(newspaper(self.board.deal[seat]));
            }
            Ok(lines)
        };
        let mut shown = self.board.clone();
        shown.auction = contract_bridge::auction::Auction::new();
        for call in calls {
            shown.auction.try_push(*call)?;
        }
        let auction: Vec<String> = auction_table(&shown, !self.revealed).lines().map(ToOwned::to_owned).collect();

        let mut out = String::from(CLEAR);
        out.push_str(&self.header);
        out.push_str("\n\n");
        let indent = " ".repeat(COLUMN);
        for line in block(Seat::North)? {
            out.push_str(&format!("{indent}{line}\n"));
        }
        out.push('\n');
        let (west, east) = (block(Seat::West)?, block(Seat::East)?);
        let cell = |lines: &[String], row: usize| lines.get(row).cloned().unwrap_or_default();
        for row in 0..west.len().max(east.len()).max(auction.len()) {
            let line = format!("{}{}{}", pad(&cell(&west, row)), pad(&cell(&auction, row)), cell(&east, row));
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out.push('\n');
        for line in block(Seat::South)? {
            out.push_str(&format!("{indent}{line}\n"));
        }
        out.push('\n');
        for line in &self.feedback {
            out.push_str(&format!("  {line}\n"));
        }
        out.push('\n');
        out.push_str(prompt);
        print!("{out}");
        std::io::stdout().flush()?;
        Ok(())
    }

    /// One player's table: a header, then TP|HCP and the four suits, each
    /// with what's proved and (once shown) the true value
    fn table(&self, seat: Seat, calls: &[Call]) -> Result<Vec<String>, Box<dyn Error>> {
        let proved = proved(self.loaded, self.board.dealer, seat, calls);
        let truth = (self.revealed || seat == Seat::South)
            .then(|| HandState::of(self.board.deal[seat]))
            .transpose()?;
        let made = seat_calls(self.board.dealer, seat, calls);
        let bid = made.iter().any(|call| matches!(call, Call::Bid(_)));
        let bid_suit = |suit: Suit| made.iter().any(|call| matches!(call, Call::Bid(bid) if bid.strain.suit() == Some(suit)));

        let cell = |label: &str, range: String, true_value: Option<String>, bold: bool| {
            let text = format!("{label:<6} {range:<11} {:>2}", true_value.unwrap_or_default());
            if bold { format!("{BOLD}{text}{PLAIN}") } else { text }
        };
        let mut rows = vec![format!("{:<6} {:<11} {:>2}", seat.to_string(), "proved", if truth.is_some() { "is" } else { "" })];
        let hcp = proved.as_ref().map_or_else(|| "0-37/0-37".to_owned(), |summary| {
            let (low, high) = summary.hcp;
            let range = if low == high { low.to_string() } else { format!("{low}-{high}") };
            format!("{range}/{range}")
        });
        rows.push(cell("TP|HCP", hcp, truth.map(|state| state.hcp.to_string()), bid));
        for suit in SUITS {
            let range = proved.as_ref().map_or((0, 13), |summary| summary.length(suit));
            rows.push(cell(&suit.to_string(), length(range), truth.map(|state| state.len(suit).to_string()), bid_suit(suit)));
        }
        Ok(rows)
    }
}

/// A suit's length range: "4" exactly, "8-" from none, "5+" up to ten or
/// more, "any", else "3-5"
fn length((low, high): (u8, u8)) -> String {
    match (low, high) {
        (low, high) if low == high => low.to_string(),
        (0, high) if high >= 10 => "any".to_owned(),
        (0, high) => format!("{high}-"),
        (low, high) if high >= 10 => format!("{low}+"),
        (low, high) => format!("{low}-{high}"),
    }
}

/// Who made the call at this index
fn seat_of(dealer: Seat, index: usize) -> Seat {
    (0..index).fold(dealer, |seat, _| seat.lho())
}

/// This player's calls among these
fn seat_calls(dealer: Seat, seat: Seat, calls: &[Call]) -> Vec<Call> {
    calls.iter().enumerate().filter(|(index, _)| seat_of(dealer, *index) == seat).map(|(_, call)| *call).collect()
}

/// What this player's calls so far prove: the hands of its latest call the
/// system has a proof for (each proof already holds what came before), or
/// nothing if none
fn proved(loaded: &Loaded, dealer: Seat, seat: Seat, calls: &[Call]) -> Option<Summary> {
    (0..calls.len()).rev().filter(|index| seat_of(dealer, *index) == seat).find_map(|index| {
        let proof = loaded.analysis.proofs.iter().find(|proof| proof.auction == calls[..index] && proof.call == calls[index])?;
        loaded.universe.layer(proof.layer).summary(&proof.hands)
    })
}

/// A hand as newspapers print it: a suit a line, spades first
fn newspaper(hand: Hand) -> Vec<String> {
    let text = hand.to_string();
    let holdings: Vec<&str> = text.split('.').collect();
    SUITS
        .iter()
        .zip(holdings)
        .map(|(suit, holding)| format!("{suit} {}", if holding.is_empty() { "—" } else { holding }))
        .collect()
}

/// The width of each of the diagram's three columns
const COLUMN: usize = 27;

/// A cell padded to a column's width, ignoring bold's escape codes
fn pad(text: &str) -> String {
    let visible = text.replace(BOLD, "").replace(PLAIN, "").chars().count();
    format!("{text}{}", " ".repeat(COLUMN.saturating_sub(visible)))
}

/// The system's call for a hand here, the nodes that make it, and why
struct Advice {
    call: Call,
    /// The nodes naming the call, joined
    node: Option<String>,
    /// The flattened branch's condition, or why there's none
    reason: String,
    /// Each node's notes
    notes: Vec<(String, String)>,
}

impl Advice {
    /// The node, the logic and the notes, a line each
    fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("node: {}", self.node.as_deref().unwrap_or(UNAUTHORED_PASS))];
        lines.push(format!("because {}", self.reason));
        for (name, notes) in &self.notes {
            if !notes.is_empty() {
                lines.push(format!("{name}: {notes}"));
            }
        }
        lines
    }
}

fn advise(loaded: &Loaded, calls: &[Call], state: &HandState) -> Advice {
    let notes_of = |origin: &str| -> Vec<(String, String)> {
        origin
            .split(bridge_bidding::system::ORIGIN_SEPARATOR)
            .map(|name| {
                let notes = loaded.authored.nodes.iter().find(|node| node.name == name).map(|node| node.notes().to_owned());
                (name.to_owned(), notes.unwrap_or_default())
            })
            .collect()
    };
    let position = loaded.flat_at(calls);
    let branch = position.as_ref().and_then(|position| position.choose(state));
    let Some(branch) = branch else {
        // No compiled position: nothing was on offer, and the pass is
        // named where it was recorded.
        let origin = loaded.passes.get(calls).map_or_else(|| UNAUTHORED_PASS.to_owned(), |record| record.origin.clone());
        return Advice {
            call: Call::Pass,
            notes: notes_of(&origin),
            node: Some(origin),
            reason: "no bid is on offer here".to_owned(),
        };
    };
    let rule = loaded
        .system
        .positions
        .iter()
        .find(|position| position.auction == calls)
        .and_then(|position| position.rules.iter().find(|rule| rule.call == branch.call));
    let reason = branch.condition.as_ref().map_or_else(|| "no earlier call applies".to_owned(), ToString::to_string);
    let node = rule.and_then(|rule| rule.origin.clone());
    Advice { call: branch.call, notes: node.as_deref().map(notes_of).unwrap_or_default(), node, reason }
}
