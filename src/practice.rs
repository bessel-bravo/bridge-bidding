//! Practice: bid South against the system, on one screen redrawn in place.
//!
//! The screen shows, top to bottom: the deal's header, my hand (or all four
//! once the bidding is over), a table per player of what their calls have
//! proved publicly, the auction, what was said about the latest call, the
//! result once the bidding is over (the contract's score and what makes
//! double dummy), and the prompt.  Every call redraws it, so the prompt stays in one place.

use crate::{Loaded, auction_table, double_dummy, parse_typed_call};
use bridge_bidding::abstractions::state::{HandState, MAX_HCP, MAX_POINTS, Summary};
use bridge_bidding::board::Board;
use bridge_bidding::system::compile::UNAUTHORED_PASS;
use bridge_bidding::system::dstar::{self, DStar};
use bridge_bidding::system::view::{Stage, Who};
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
  explain            walk through the bidding a call at a time (Enter: next call)
  feedback           write feedback on this deal to notes/feedback.md, with the
                     deal's facts (an empty line saves it; a line of just <
                     removes the line before)";

/// The top of a new feedback file
const FEEDBACK_HEADER: &str = "\
# Practice feedback

Written by `practice` (type `feedback` once the bidding is over). Each entry has the deal's facts: the hands, the \
auction, what the system said about each call, and the result.

**Status** goes at the start of each heading:

- **OPEN**: not yet looked at.
- **ADDRESSED**: changed in the system. The response says how, and when.
- **CLOSED**: decided not to change it. The response says why.
";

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
    /// Once the bidding is over: the contract's score and what makes
    result: Vec<String>,
    /// The practice seed and the deal's number, to find it again
    seed: u64,
    number: usize,
    /// Where South's call differed from the system's: the call's index,
    /// what South bid (the auction went on with the system's call)
    south_missed: Vec<(usize, Call)>,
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
        let mut deal = Deal { loaded: &loaded, header, board, shown: 0, revealed: false, feedback: vec!["help lists the commands".to_owned()], result: Vec::new(), seed, number, south_missed: Vec::new() };
        let state = HandState::of(deal.board.deal[Seat::South])?;

        while let Some(seat) = deal.board.to_act() {
            let calls = deal.board.auction.to_vec();
            let call = match seat {
                Seat::East | Seat::West if silent => Call::Pass,
                Seat::North | Seat::East | Seat::West => {
                    let state = HandState::of(deal.board.deal[seat])?;
                    loaded.system.choose(&calls, &state).map_or(Call::Pass, |rule| rule.call)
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
                        deal.south_missed.push((deal.board.auction.len(), typed));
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
        deal.result = double_dummy::result(&deal.board);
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
                "feedback" => {
                    // A typed line can't be edited once entered, so `<`
                    // takes the last one back; the screen shows the text so far.
                    let mut text: Vec<String> = Vec::new();
                    loop {
                        let mut shown = vec!["Type your feedback: an empty line saves it, a line of just < removes the line before (nothing typed: nothing written).".to_owned()];
                        shown.extend(text.iter().map(|line| format!("  | {line}")));
                        deal.feedback = shown;
                        deal.draw("feedback> ")?;
                        let Some(line) = input.next().transpose()? else { break };
                        match line.trim() {
                            "" => break,
                            "<" => {
                                text.pop();
                            }
                            _ => text.push(line.trim_end().to_owned()),
                        }
                    }
                    deal.feedback = if text.is_empty() {
                        vec!["no feedback written".to_owned()]
                    } else {
                        match deal.write_feedback(&text) {
                            Ok((number, path)) => vec![format!("feedback F{number} written to {}", path.display())],
                            Err(error) => vec![format!("couldn't write the feedback: {error}")],
                        }
                    };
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
                lines.extend(advice.full());
            } else {
                // A silent opponent, or South's own miss (the auction went on
                // with the system's call, so this doesn't happen for South).
                lines.push(format!("the system would bid {} with this hand ({seat} called {call} instead)", advice.call));
                lines.extend(advice.full());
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
        self.feedback.clear();
        Ok(true)
    }

    /// Append feedback on this deal to the feedback file, with the deal's
    /// facts: the hands, the auction, what each call meant, where South
    /// differed, and the result.  Returns the entry's number and the file.
    fn write_feedback(&self, text: &[String]) -> Result<(usize, std::path::PathBuf), Box<dyn Error>> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("notes").join("feedback.md");
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let number = existing
            .lines()
            .filter_map(|line| line.strip_prefix("### F")?.split(['.', ' ']).next()?.parse::<usize>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let calls = self.board.auction.to_vec();
        let mut entry = String::new();
        let title: String = text[0].chars().take(80).collect();
        entry.push_str(&format!("\n### F{number}. OPEN: {title}\n\n"));
        entry.push_str(&format!(
            "- **Deal:** {}, practice seed {}, deal {}, {} deals, nobody vulnerable (`practice {}`, then deal {}).\n",
            today(),
            self.seed,
            self.number,
            self.board.dealer,
            self.seed,
            self.number
        ));
        entry.push_str("- **Feedback:**\n");
        for line in text {
            entry.push_str(&format!("  > {line}\n"));
        }
        entry.push_str("- **Hands:**\n");
        for seat in [Seat::North, Seat::East, Seat::South, Seat::West] {
            let hand = self.board.deal[seat];
            let state = HandState::of(hand)?;
            let shape = SUITS.iter().map(|suit| state.len(*suit).to_string()).collect::<Vec<_>>().join("=");
            entry.push_str(&format!("  - {seat}: `{}` ({} TP, {} HCP, {shape})\n", hand_text(hand), state.points(), state.hcp));
        }
        entry.push_str("- **Auction:**\n\n```\n");
        entry.push_str(&auction_table(&self.board, false));
        if !entry.ends_with('\n') {
            entry.push('\n');
        }
        entry.push_str("```\n\n- **Each call** (seat, call, what the system said about it):\n");
        for index in 0..calls.len() {
            let seat = seat_of(self.board.dealer, index);
            let advice = advise(self.loaded, &calls[..index], &HandState::of(self.board.deal[seat])?);
            let said = advice.line.clone().unwrap_or_else(|| {
                format!("{}: {} ({})", advice.call, advice.node.as_deref().unwrap_or(UNAUTHORED_PASS), advice.reason)
            });
            let missed = self
                .south_missed
                .iter()
                .find(|(at, _)| *at == index)
                .map(|(_, typed)| format!(" **South bid {typed}; the system's call was kept.**"))
                .unwrap_or_default();
            entry.push_str(&format!("  {}. {seat} {}: `{}`{missed}\n", index + 1, calls[index], said.trim_start_matches("→ ")));
        }
        if !self.result.is_empty() {
            entry.push_str("- **Result:**\n\n```\n");
            for line in &self.result {
                entry.push_str(&format!("{}\n", line.replace(BOLD, "").replace(PLAIN, "")));
            }
            entry.push_str("```\n\n");
        }
        entry.push_str("- **Response:** \n");

        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
        if existing.is_empty() {
            file.write_all(FEEDBACK_HEADER.as_bytes())?;
        }
        file.write_all(entry.as_bytes())?;
        Ok((number, path))
    }

    /// Redraw the whole screen, ending with the prompt
    ///
    /// The tables sit like a bridge diagram, about 80 columns wide: North
    /// on top, West and East side by side, South below, then the auction.
    /// Each hand sits to the right of its table (mine always, everyone's
    /// once the bidding ends), its TP|HCP and shape level with TP|HCP and each
    /// suit level with that suit's row.
    fn draw(&self, prompt: &str) -> Result<(), Box<dyn Error>> {
        let calls = &self.board.auction.to_vec()[..self.shown];
        let block = |seat: Seat| -> Result<Vec<String>, Box<dyn Error>> {
            let table = self.table(seat, calls)?;
            if !(self.revealed || seat == Seat::South) {
                return Ok(table);
            }
            let hand = self.board.deal[seat];
            let state = HandState::of(hand)?;
            let shape = SUITS.iter().map(|suit| state.len(*suit).to_string()).collect::<Vec<_>>().join("-");
            let mut beside = vec![String::new(); TABLE_HEAD - 1];
            beside.push(if seat == Seat::South { self.dstar_line(calls, &state) } else { String::new() });
            beside.push(format!("{}/{} TP|HCP  {shape}", state.points(), state.hcp));
            beside.push(String::new());
            beside.extend(newspaper(hand));
            Ok(table
                .iter()
                .enumerate()
                .map(|(row, line)| match beside.get(row).filter(|text| !text.is_empty()) {
                    Some(text) => format!("{line}  {text}"),
                    None => line.clone(),
                })
                .collect())
        };
        let mut shown = self.board.clone();
        shown.auction = contract_bridge::auction::Auction::new();
        for call in calls {
            shown.auction.try_push(*call)?;
        }
        let auction = auction_table(&shown, !self.revealed);

        let mut out = String::from(CLEAR);
        out.push_str(&self.header);
        out.push_str("\n\n");
        let indent = " ".repeat(COLUMN / 2);
        for line in block(Seat::North)? {
            out.push_str(&format!("{indent}{line}\n"));
        }
        let (west, east) = (block(Seat::West)?, block(Seat::East)?);
        let cell = |lines: &[String], row: usize| lines.get(row).cloned().unwrap_or_default();
        for row in 0..west.len().max(east.len()) {
            let line = format!("{}{}", pad(&cell(&west, row)), cell(&east, row));
            out.push_str(line.trim_end());
            out.push('\n');
        }
        for line in block(Seat::South)? {
            out.push_str(&format!("{indent}{line}\n"));
        }
        out.push('\n');
        for line in auction.lines() {
            out.push_str(&format!("  {line}\n"));
        }
        // The result waits for the whole auction, so a walk through it isn't
        // crowded.
        let over = self.shown == self.board.auction.len();
        for lines in [&self.feedback, &self.result].into_iter().take(if over { 2 } else { 1 }) {
            if !lines.is_empty() {
                out.push('\n');
            }
            for line in lines {
                out.push_str(format!("  {line}").trim_end());
                out.push('\n');
            }
        }
        out.push('\n');
        out.push_str(prompt);
        print!("{out}");
        std::io::stdout().flush()?;
        Ok(())
    }

    /// A seat's shown TP range, or `None` before its first call
    fn seat_range(&self, seat: Seat, calls: &[Call]) -> Option<(u8, u8)> {
        let called = (0..calls.len()).any(|index| seat_of(self.board.dealer, index) == seat);
        called.then(|| proved(self.loaded, self.board.dealer, seat, calls).map_or((0, MAX_POINTS), |summary| summary.points))
    }

    /// Whether a seat's latest call was a pass
    fn passed_last(&self, seat: Seat, calls: &[Call]) -> bool {
        (0..calls.len()).rev().find(|index| seat_of(self.board.dealer, *index) == seat).is_some_and(|index| calls[index] == Call::Pass)
    }

    /// d* for South (partner's expected TP less 10) and, at South's turn
    /// in the overcalling and reopening stages, the LOTT discount
    fn dstar_line(&self, calls: &[Call], state: &HandState) -> String {
        let ranges = [Seat::South, Seat::West, Seat::North, Seat::East].map(|seat| self.seat_range(seat, calls));
        let south = (0..4).find(|index| seat_of(self.board.dealer, *index) == Seat::South).unwrap_or(0);
        let star = DStar::new(ranges)
            .with_passes([Seat::South, Seat::West, Seat::North, Seat::East].map(|seat| self.passed_last(seat, calls)))
            .with_declined(dstar::declined_overcalls(calls, south));
        let d_me = f32::from(state.points()) - dstar::EVEN;
        let south_to_act = seat_of(self.board.dealer, calls.len()) == Seat::South && self.board.to_act().is_some();
        let partner = format!("(partner has ~{:.0} TP)", dstar::EVEN + star.value(d_me));
        // Against the index hand's d*, where the stage is priced by one:
        // `d* /Δd* -4.7/-0.7 (partner has ~5 TP)`.
        let mut line = match dstar::index_for(Stage::after(calls), dstar::advancing(calls)).filter(|_| south_to_act) {
            Some(index) => format!("d* /Δd* {:+.1}/{:+.1} {partner}", star.value(d_me), dstar::delta(&star, index)),
            None => format!("d* {:+.1} {partner}", star.value(d_me)),
        };
        if south_to_act && matches!(Stage::after(calls), Stage::Overcalling | Stage::Reopening) {
            let shortest = |seat: Seat, suit: Suit| proved(self.loaded, self.board.dealer, seat, calls).map_or(0, |summary| summary.length(suit).0);
            let fit = SUITS.iter().map(|suit| shortest(Seat::East, *suit) + shortest(Seat::West, *suit)).max().unwrap_or(0);
            let law = dstar::lott_of(fit);
            if law != 0 {
                line.push_str(&format!("  LOTT {law:+} (their {fit}-card fit)"));
            }
        }
        line
    }

    /// One player's table, boxed: a header, then TP|HCP and the four suits
    /// with what's proved, the informative bounds (not 0, 10 or the top) in bold
    fn table(&self, seat: Seat, calls: &[Call]) -> Result<Vec<String>, Box<dyn Error>> {
        let proved = proved(self.loaded, self.board.dealer, seat, calls);
        let row = |label: &str, value: &str| {
            let width = value.replace(BOLD, "").replace(PLAIN, "").chars().count();
            format!("│ {label:<6} │ {value}{} │", " ".repeat(VALUE.saturating_sub(width)))
        };
        let rule = |left: &str, middle: &str, right: &str| {
            format!("{left}{}{middle}{}{right}", "─".repeat(8), "─".repeat(VALUE + 2))
        };
        let mut rows = vec![rule("┌", "┬", "┐"), row(&seat.to_string(), "proved"), rule("├", "┼", "┤")];
        let points = proved.as_ref().map_or((0, MAX_POINTS), |summary| summary.points);
        let hcp = proved.as_ref().map_or((0, MAX_HCP), |summary| summary.hcp);
        let (points, hcp) = (range(points, MAX_POINTS), range(hcp, MAX_HCP));
        rows.push(row("TP|HCP", &format!("{points}/{hcp}")));
        let at = (0..4).find(|index| seat_of(self.board.dealer, *index) == seat).unwrap_or(0);
        let star = DStar::new([self.seat_range(seat, calls), None, None, None])
            .with_passes([self.passed_last(seat, calls), false, false, false])
            .with_declined(dstar::declined_overcalls(calls, at));
        rows.push(row("d", &self.seat_range(seat, calls).map_or_else(|| "0".to_owned(), |_| format!("{:+.1}", star.d(Who::Me)))));
        for suit in SUITS {
            let length = proved.as_ref().map_or((0, 13), |summary| summary.length(suit));
            rows.push(row(&suit.to_string(), &range((length.0, length.1.min(10)), 10)));
        }
        rows.push(rule("└", "┴", "┘"));
        Ok(rows)
    }
}

/// Rows above TP|HCP in a table: the top rule, the header and its rule
const TABLE_HEAD: usize = 3;

/// The width of a table's value column
const VALUE: usize = 11;

/// A range as "low-high", or one number when exact; the bounds other than
/// 0 and the top are in bold
fn range((low, high): (u8, u8), top: u8) -> String {
    let show = |value: u8| {
        if value == 0 || value == top { value.to_string() } else { format!("{BOLD}{value}{PLAIN}") }
    };
    if low == high { show(low) } else { format!("{}-{}", show(low), show(high)) }
}

/// Who made the call at this index
fn seat_of(dealer: Seat, index: usize) -> Seat {
    (0..index).fold(dealer, |seat, _| seat.lho())
}

/// What this player's calls so far prove: the hands of its latest call the
/// system has a proof for (each proof already holds what came before), or
/// nothing if none
fn proved(loaded: &Loaded, dealer: Seat, seat: Seat, calls: &[Call]) -> Option<Summary> {
    (0..calls.len()).rev().filter(|index| seat_of(dealer, *index) == seat).find_map(|index| {
        let proof = loaded.analysis.proof(&calls[..index], calls[index])?;
        loaded.universe.layer(proof.layer).summary(&proof.hands)
    })
}

/// A hand as `♠.♥.♦.♣`, spades first (`AKQ2.KJ3.Q72.J54`)
fn hand_text(hand: Hand) -> String {
    hand.to_string()
}

/// Today's date (UTC), as 2026-12-27
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() / 86_400);
    // Civil from days (Howard Hinnant's algorithm).
    #[allow(clippy::cast_possible_wrap, reason = "days since 1970 fit")]
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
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

/// The width of each of the diagram's two columns
const COLUMN: usize = 42;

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
    /// The call's described line this hand falls in, `→ call: nodes | line`
    line: Option<String>,
    /// Every call's lines at the position, the hand's marked `→`
    menu: Vec<String>,
}

impl Advice {
    /// The node, the logic and the notes, a line each
    fn lines(&self) -> Vec<String> {
        self.with(self.line.iter().cloned().collect())
    }

    /// As `lines`, but every call on offer, the hand's marked
    fn full(&self) -> Vec<String> {
        if self.menu.is_empty() { self.lines() } else { self.with(self.menu.clone()) }
    }

    fn with(&self, described: Vec<String>) -> Vec<String> {
        let mut lines = if described.is_empty() {
            vec![format!("node: {}", self.node.as_deref().unwrap_or(UNAUTHORED_PASS)), format!("because {}", self.reason)]
        } else {
            described
        };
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
    let Some(rule) = loaded.system.choose(calls, state) else {
        // No compiled position: nothing was on offer, and the pass is
        // named where it was recorded.
        let origin = loaded.passes.get(calls).map_or_else(|| UNAUTHORED_PASS.to_owned(), |record| record.origin.clone());
        return Advice {
            call: Call::Pass,
            notes: notes_of(&origin),
            node: Some(origin),
            reason: "no bid is on offer here".to_owned(),
            line: None,
            menu: Vec::new(),
        };
    };
    let reason = reason(rule, state);
    let node = rule.origin.clone();
    let described = bridge_bidding::system::describe::describe_at(&loaded.system, &loaded.analysis, &loaded.universe, calls);
    let layer = loaded.system.position(calls).map(|node| node.layer);
    let (line, menu) = match (&described, layer) {
        (Some(position), Some(layer)) => {
            let universe = loaded.universe.layer(layer);
            let line = position
                .find(universe, state)
                .and_then(|(described, line)| (described.call == rule.call).then(|| format!("→ {} | {line}", described.header())));
            let menu = if line.is_some() { position.marked(universe, state) } else { Vec::new() };
            (line, menu)
        }
        _ => (None, Vec::new()),
    };
    Advice { call: rule.call, notes: node.as_deref().map(notes_of).unwrap_or_default(), node, reason, line, menu }
}

/// Why this hand makes this rule's call: the condition of the node that
/// makes it, then, for each other bid the hand could make, the
/// discriminator that decided between them
fn reason(rule: &bridge_bidding::system::Rule, state: &HandState) -> String {
    let Some(why) = rule.why.iter().find(|why| why.eligible.holds(state) && beats_all(why, state)) else {
        return "no bid on offer suits this hand".to_owned();
    };
    let mut lines = vec![why.eligible.to_string()];
    for rival in why.rivals.iter().filter(|rival| rival.eligible.holds(state)) {
        let decided = rival.steps.iter().find(|(_, ours, theirs)| ours.holds(state) || theirs.holds(state));
        let step = decided.map_or("no preference", |(name, _, _)| name.as_str());
        lines.push(format!("rather than {} ({}): {step}", rival.call, rival.node));
    }
    lines.join("\n    ")
}

/// Whether no rival this hand could make beats this node here
fn beats_all(why: &bridge_bidding::system::Why, state: &HandState) -> bool {
    why.rivals.iter().filter(|rival| rival.eligible.holds(state)).all(|rival| {
        rival.steps.iter().find(|(_, ours, theirs)| ours.holds(state) || theirs.holds(state)).is_none_or(|(_, ours, _)| ours.holds(state))
    })
}
