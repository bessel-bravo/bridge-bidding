//! Minimal reader for PBN files.
//!
//! Reads only what a [`Board`] needs: the `Board`, `Dealer`, `Vulnerable`,
//! `Deal`, and `Auction` tags plus the auction's calls.  Other tags and
//! sections are skipped.  Games are separated by blank lines.  Anything in
//! those tags that we can't read is an error rather than a guess.

use crate::board::Board;
use contract_bridge::auction::Call;
use contract_bridge::{AbsoluteVulnerability, FullDeal, Seat};
use thiserror::Error;

/// A board read from a PBN file
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PbnBoard {
    /// The value of the `Board` tag, if any
    pub name: Option<String>,
    /// The board, with an empty auction
    pub board: Board,
    /// The calls listed in the file, not yet checked for legality
    ///
    /// Legality is left to [`Board::replay`] so that a caller can show the
    /// auction up to the illegal call.
    pub calls: Vec<Call>,
}

/// Error returned when reading a PBN file fails
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("line {line}: {message}")]
pub struct PbnError {
    /// The line at fault, counting from 1
    pub line: usize,
    /// What is wrong with it
    pub message: String,
}

/// A tag value and the line it was on
type Tag = Option<(usize, String)>;

/// The parts of one game seen so far
#[derive(Default)]
struct Game {
    start: usize,
    board: Tag,
    dealer: Tag,
    vulnerable: Tag,
    deal: Tag,
    auction: Tag,
    calls: Vec<Call>,
}

/// Read every board in a PBN file
///
/// # Errors
///
/// When a tag is malformed, repeated, or missing, or a call can't be read.
pub fn parse(text: &str) -> Result<Vec<PbnBoard>, PbnError> {
    let mut boards = Vec::new();
    let mut game = Game::default();
    let mut in_auction = false;
    let mut in_comment = false;

    for (index, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let number = index + 1;
        let line = raw.trim();

        if !in_comment {
            if line.is_empty() {
                game.finish_into(&mut boards)?;
                in_auction = false;
                continue;
            }
            if line.starts_with('%') {
                continue;
            }
            if line.starts_with('[') {
                in_auction = game.read_tag(line, number)?;
                continue;
            }
        }

        let body = strip_comments(line, &mut in_comment);

        if in_auction {
            for token in body.split_whitespace() {
                read_token(token, &mut game.calls).map_err(|message| PbnError {
                    line: number,
                    message,
                })?;
            }
        }
    }

    game.finish_into(&mut boards)?;
    Ok(boards)
}

/// Remove `{...}` comments, which may span lines, and `;` line comments
fn strip_comments(line: &str, in_comment: &mut bool) -> String {
    let mut body = String::new();

    for c in line.chars() {
        if *in_comment {
            *in_comment = c != '}';
        } else if c == '{' {
            *in_comment = true;
            body.push(' ');
        } else if c == ';' {
            break;
        } else {
            body.push(c);
        }
    }
    body
}

/// Split `[Name "value"]` into its name and value
fn split_tag(line: &str) -> Option<(&str, &str)> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (name, value) = inner.split_once(char::is_whitespace)?;
    let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some((name, value))
}

/// Read one token of an auction section into `calls`
fn read_token(token: &str, calls: &mut Vec<Call>) -> Result<(), String> {
    // Drop note references (`=1=`), NAGs (`$1`), and suffixes (`!`, `?`).
    let call = token.split(['=', '$']).next().unwrap_or_default();
    let call = call.trim_end_matches(['!', '?']);

    if call.is_empty() {
        return Ok(());
    }
    if call.eq_ignore_ascii_case("AP") {
        calls.extend(core::iter::repeat_n(Call::Pass, passes_to_end(calls)));
        return Ok(());
    }

    // `Call::from_str` reads `-` as a pass, which is not what it means in a PBN
    // auction.  It also panics on a token starting with a multi-byte character.
    if call == "-" || !call.as_bytes()[0].is_ascii() {
        return Err(format!("unsupported auction token {token:?}"));
    }
    calls.push(
        call.parse()
            .map_err(|_| format!("unsupported auction token {token:?}"))?,
    );
    Ok(())
}

/// The number of passes `AP` stands for after these calls
fn passes_to_end(calls: &[Call]) -> usize {
    let trailing = calls.iter().rev().take_while(|&&c| c == Call::Pass).count();
    let needed = if trailing == calls.len() { 4 } else { 3 };
    needed - trailing.min(needed)
}

fn parse_vulnerability(value: &str) -> Option<AbsoluteVulnerability> {
    match value {
        "Love" | "-" => Some(AbsoluteVulnerability::NONE),
        _ => value.parse().ok(),
    }
}

impl Game {
    /// Record a tag line, returning whether it opens the auction section
    fn read_tag(&mut self, line: &str, number: usize) -> Result<bool, PbnError> {
        let error = |message| PbnError {
            line: number,
            message,
        };
        let (name, value) =
            split_tag(line).ok_or_else(|| error(format!("malformed tag {line:?}")))?;

        let slot = match name {
            "Board" => &mut self.board,
            "Dealer" => &mut self.dealer,
            "Vulnerable" => &mut self.vulnerable,
            "Deal" => &mut self.deal,
            "Auction" => &mut self.auction,
            _ => return Ok(false),
        };

        if slot.is_some() {
            return Err(error(format!(
                "repeated [{name}] tag; are two games missing a blank line between them?"
            )));
        }
        *slot = Some((number, value.to_owned()));
        self.start = if self.start == 0 { number } else { self.start };
        Ok(name == "Auction")
    }

    /// Turn the finished game into a board, leaving a fresh game behind
    fn finish_into(&mut self, boards: &mut Vec<PbnBoard>) -> Result<(), PbnError> {
        let game = core::mem::take(self);

        if game.start != 0 {
            boards.push(game.build()?);
        }
        Ok(())
    }

    fn build(self) -> Result<PbnBoard, PbnError> {
        let start = self.start;
        let require = |tag: Tag, name: &str| {
            tag.ok_or_else(|| PbnError {
                line: start,
                message: format!("game is missing its [{name}] tag"),
            })
        };

        let (line, value) = require(self.dealer, "Dealer")?;
        let dealer: Seat = value.parse().map_err(|_| PbnError {
            line,
            message: format!("invalid dealer {value:?}"),
        })?;

        let (line, value) = require(self.vulnerable, "Vulnerable")?;
        let vul = parse_vulnerability(&value).ok_or_else(|| PbnError {
            line,
            message: format!("invalid vulnerability {value:?}"),
        })?;

        let (line, value) = require(self.deal, "Deal")?;
        let deal: FullDeal = value.parse().map_err(|error| PbnError {
            line,
            message: format!("invalid deal: {error}"),
        })?;

        if let Some((line, value)) = self.auction
            && !matches!(value.as_str(), "" | "?")
            && value.parse() != Ok(dealer)
        {
            return Err(PbnError {
                line,
                message: format!("auction starts with {value:?} but the dealer is {dealer}"),
            });
        }

        Ok(PbnBoard {
            name: self.board.map(|(_, value)| value),
            board: Board::new(dealer, vul, deal),
            calls: self.calls,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEAL: &str = "N:AKQ2.KJ3.Q72.J54 JT98.AQT.AK.AKQT 765.98765.JT9.98 43.42.86543.7632";

    fn game(auction: &str) -> String {
        format!(
            "[Board \"7\"]\n[Dealer \"S\"]\n[Vulnerable \"All\"]\n[Deal \"{DEAL}\"]\n[Auction \"S\"]\n{auction}\n"
        )
    }

    fn calls(auction: &str) -> Vec<String> {
        parse(&game(auction)).unwrap()[0]
            .calls
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn reads_the_board_tags() {
        let boards = parse(&game("1NT Pass 3NT Pass\nPass Pass")).unwrap();
        assert_eq!(boards.len(), 1);

        let PbnBoard { name, board, calls } = &boards[0];
        assert_eq!(name.as_deref(), Some("7"));
        assert_eq!(board.dealer, Seat::South);
        assert_eq!(board.vul, AbsoluteVulnerability::ALL);
        assert_eq!(board.deal, DEAL.parse().unwrap());
        assert_eq!(calls.len(), 6);
    }

    #[test]
    fn reads_several_games_and_skips_other_sections() {
        let text = format!(
            "% a file comment\n[Event \"Club\"]\n{}[Play \"W\"]\nSA S2 S3 S4\n*\n\n{}",
            game("1C AP"),
            game("P P P P")
        );
        let boards = parse(&text).unwrap();
        assert_eq!(boards.len(), 2);
        assert_eq!(boards[0].calls.len(), 4);
        assert_eq!(boards[1].calls.len(), 4);
    }

    #[test]
    fn ap_finishes_the_auction() {
        assert_eq!(calls("1C AP"), ["1♣", "P", "P", "P"]);
        assert_eq!(calls("1C P AP"), ["1♣", "P", "P", "P"]);
        assert_eq!(calls("AP"), ["P", "P", "P", "P"]);
        assert_eq!(calls("P P AP"), ["P", "P", "P", "P"]);
    }

    #[test]
    fn ignores_annotations_and_comments() {
        let auction = "1C! =1= X? $1 ; rest of line\n{ a comment\n\nover lines } 1H=2= P {inline} AP";
        assert_eq!(calls(auction), ["1♣", "X", "1♥", "P", "P", "P"]);
    }

    #[test]
    fn accepts_crlf_and_a_byte_order_mark() {
        let text = format!("\u{feff}{}", game("1C AP").replace('\n', "\r\n"));
        assert_eq!(parse(&text).unwrap().len(), 1);
    }

    #[test]
    fn keeps_illegal_calls_for_replay_to_reject() {
        assert_eq!(calls("1H P 1C"), ["1♥", "P", "1♣"]);
    }

    #[test]
    fn rejects_what_it_cannot_read() {
        for (text, expected) in [
            (game("1C banana"), "unsupported auction token"),
            (game("1C -"), "unsupported auction token"),
            (game("♠1 P"), "unsupported auction token"),
            (game("").replace("\"All\"", "\"Sometimes\""), "invalid vulnerability"),
            (game("").replace("[Dealer \"S\"]", "[Dealer \"Q\"]"), "invalid dealer"),
            (game("").replace("[Auction \"S\"]", "[Auction \"E\"]"), "the dealer is S"),
            (game("").replace("AKQ2", "AKQ"), "invalid deal"),
            (game("").replace("[Dealer \"S\"]\n", ""), "missing its [Dealer]"),
            (game("").replace("[Deal ", "[Deal"), "malformed tag"),
            (format!("{}{}", game("1C AP"), game("1C AP")), "repeated [Board]"),
        ] {
            let error = parse(&text).unwrap_err().to_string();
            assert!(error.contains(expected), "{expected:?} not in {error:?}");
        }
    }

    #[test]
    fn reports_the_line_at_fault() {
        assert_eq!(parse(&game("1C\nbanana")).unwrap_err().line, 7);
    }

    #[test]
    fn empty_input_has_no_boards() {
        assert_eq!(parse(""), Ok(Vec::new()));
        assert_eq!(parse("[Event \"Club\"]\n\n"), Ok(Vec::new()));
    }
}
