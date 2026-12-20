//! What a deal makes double dummy, and how its final contract compares:
//! its score, par, and the IMPs against par.
//!
//! This is part of the CLI, not the library, so `build.rs` leaves it out of
//! the system cache's fingerprint.

use bridge_bidding::board::Board;
use contract_bridge::{AbsoluteVulnerability, Contract, Seat, Strain};
use pons_dds::{Par, TrickCountTable, Vulnerability, calculate_par, solve_deal};

const NS: [Seat; 2] = [Seat::North, Seat::South];

/// The point differences at which each further IMP starts
const IMP_STARTS: [u32; 24] = [
    20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900, 1100, 1300, 1500, 1750, 2000, 2250, 2500, 3000, 3500, 4000,
];

/// A finished board's result against par, then the table of what makes: for
/// each declarer and strain, the highest level that makes (— if none does).
/// Every score is to North-South.
pub fn result(board: &Board) -> Vec<String> {
    let tricks = solve_deal(board.deal);
    let par = par(board, &tricks);
    let (text, score) = final_contract(board, &tricks);
    let mut lines = vec![
        format!("{text}: {} for N-S, {} IMPs vs par", signed(score), signed(imps(score - par.score))),
        format!("Par: {}", par_text(&par)),
        String::new(),
        "Makes double dummy, by declarer:".to_owned(),
    ];
    let row = |label: &str, cells: [String; 5]| {
        format!("{label}{}", cells.iter().map(|cell| format!("{cell:>4}")).collect::<String>())
    };
    lines.push(row(" ", Strain::ASC.map(|strain| strain.to_string())));
    for seat in [Seat::North, Seat::South, Seat::East, Seat::West] {
        let level = |strain: Strain| match tricks[strain].get(seat).get() {
            made @ 7.. => (made - 6).to_string(),
            _ => "—".to_owned(),
        };
        lines.push(row(&seat.to_string(), Strain::ASC.map(level)));
    }
    lines
}

/// A point difference in IMPs, with its sign
fn imps(difference: i32) -> i32 {
    let size = difference.unsigned_abs();
    IMP_STARTS.iter().filter(|start| size >= **start).map(|_| difference.signum()).sum()
}

/// A number with its sign, zero without one
fn signed(score: i32) -> String {
    if score == 0 { "0".to_owned() } else { format!("{score:+}") }
}

/// A contract's score to North-South when its declarer takes these tricks
fn score(board: &Board, contract: Contract, declarer: Seat, taken: u8) -> i32 {
    let ours = NS.contains(&declarer);
    let side = if ours { AbsoluteVulnerability::NS } else { AbsoluteVulnerability::EW };
    let score = contract.score(taken, board.vul.contains(side));
    if ours { score } else { -score }
}

/// How a contract fares: makes, makes +1, down 1
fn fate(overtricks: i32) -> String {
    match overtricks {
        0 => "makes".to_owned(),
        1.. => format!("makes +{overtricks}"),
        _ => format!("down {}", -overtricks),
    }
}

/// The board's contract with its double-dummy tricks, and its score
fn final_contract(board: &Board, tricks: &TrickCountTable) -> (String, i32) {
    let (Some(contract), Some(declarer)) = (board.contract(), board.declarer()) else {
        return ("Passed out".to_owned(), 0);
    };
    let taken = tricks[contract.bid.strain].get(declarer).get();
    let over = i32::from(taken) - i32::from(contract.bid.level.get()) - 6;
    (format!("Contract: {contract} by {declarer}, {} ({taken} tricks)", fate(over)), score(board, contract, declarer, taken))
}

/// Par: where the bidding ends if both sides bid perfectly, seeing every card
fn par(board: &Board, tricks: &TrickCountTable) -> Par {
    let mut vul = Vulnerability::NONE;
    vul.set(Vulnerability::NS, board.vul.contains(AbsoluteVulnerability::NS));
    vul.set(Vulnerability::EW, board.vul.contains(AbsoluteVulnerability::EW));
    calculate_par(*tricks, vul, board.dealer)
}

fn par_text(par: &Par) -> String {
    let contracts = par.contracts.iter().map(|par| (par.contract, par.declarer, i32::from(par.overtricks)));
    listed(contracts, par.score).unwrap_or_else(|| "passed out: 0".to_owned())
}

/// Contracts worth the same, then the score, as in "3NT by E/W, makes or
/// 5♣ by E, makes: -400"; `None` for no contracts
fn listed(contracts: impl Iterator<Item = (Contract, Seat, i32)>, score: i32) -> Option<String> {
    let mut groups: Vec<(Contract, i32, Vec<Seat>)> = Vec::new();
    for (contract, declarer, over) in contracts {
        match groups.iter_mut().find(|(other, tricks, _)| (*other, *tricks) == (contract, over)) {
            Some((.., seats)) if seats.contains(&declarer) => {}
            Some((.., seats)) => seats.push(declarer),
            None => groups.push((contract, over, vec![declarer])),
        }
    }
    let texts: Vec<String> = groups
        .iter()
        .map(|(contract, over, seats)| {
            let seats: Vec<String> = seats.iter().map(ToString::to_string).collect();
            format!("{contract} by {}, {}", seats.join("/"), fate(*over))
        })
        .collect();
    (!texts.is_empty()).then(|| format!("{}: {}", texts.join(" or "), signed(score)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract_bridge::auction::Call;

    /// Each hand holds one whole suit: North spades, East hearts, South
    /// diamonds, West clubs
    fn lines(vul: AbsoluteVulnerability, calls: &str) -> Vec<String> {
        let deal = "N:AKQJT98765432... .AKQJT98765432.. ..AKQJT98765432. ...AKQJT98765432";
        let mut board = Board::new(Seat::North, vul, deal.parse().unwrap());
        let calls: Vec<Call> = calls.split_whitespace().map(|call| call.parse().unwrap()).collect();
        board.replay(&calls).unwrap();
        result(&board)
    }

    /// The contract's line without its IMPs
    fn scored(vul: AbsoluteVulnerability, calls: &str) -> String {
        lines(vul, calls)[0].split(", ").take_while(|part| !part.contains("IMPs")).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn scores_are_to_north_south() {
        let (none, ew) = (AbsoluteVulnerability::NONE, AbsoluteVulnerability::EW);
        assert_eq!(scored(none, "7S P P P"), "Contract: 7♠ by N, makes (13 tricks): +1510 for N-S");
        assert_eq!(scored(none, "4S P P P"), "Contract: 4♠ by N, makes +3 (13 tricks): +510 for N-S");
        assert_eq!(scored(none, "1NT P P P"), "Contract: 1NT by N, down 7 (0 tricks): -350 for N-S");
        // East's side is vulnerable: its game costs North-South 100 a trick,
        // and its failure pays them 100 a trick.
        assert_eq!(scored(ew, "P 4H P P P"), "Contract: 4♥ by E, makes +3 (13 tricks): -710 for N-S");
        assert_eq!(scored(ew, "P 1NT P P P"), "Contract: 1NT by E, down 7 (0 tricks): +700 for N-S");
        assert_eq!(scored(none, "P P P P"), "Passed out: 0 for N-S");
    }

    #[test]
    fn the_table_shows_the_highest_level_that_makes() {
        let lines = lines(AbsoluteVulnerability::NONE, "P P P P");
        assert_eq!(
            lines[4..],
            [
                "    ♣   ♦   ♥   ♠  NT",
                "N   —   7   —   7   —",
                "S   —   7   —   7   —",
                "E   7   —   7   —   —",
                "W   7   —   7   —   —",
            ]
        );
    }

    #[test]
    fn imps_follow_the_scale() {
        for (difference, expected) in [(0, 0), (10, 0), (20, 1), (40, 1), (50, 2), (-420, -9), (430, 10), (3990, 23), (-9000, -24)] {
            assert_eq!(imps(difference), expected, "{difference}");
        }
    }

    #[test]
    fn the_contract_is_measured_against_par() {
        // Both sides make a grand slam, and spades outrank hearts.
        assert!(lines(AbsoluteVulnerability::NONE, "7S P P P")[0].ends_with("+1510 for N-S, 0 IMPs vs par"));
        let game = lines(AbsoluteVulnerability::NONE, "4S P P P");
        assert_eq!(game[0], "Contract: 4♠ by N, makes +3 (13 tricks): +510 for N-S, -14 IMPs vs par");
        assert_eq!(game[1], "Par: 7♠ by N/S, makes: +1510");
    }

    /// On random deals at every vulnerability, each contract given as par
    /// scores par by our own scoring, and so does not depend on the order
    /// or the notation of the solver's list
    #[test]
    fn par_contracts_score_par() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        let mut sacrifices = 0;
        for number in 0..40 {
            let vul = [AbsoluteVulnerability::NONE, AbsoluteVulnerability::NS, AbsoluteVulnerability::EW, AbsoluteVulnerability::ALL][number % 4];
            let board = Board::new(Seat::ALL[number / 4 % 4], vul, contract_bridge::deck::full_deal(&mut rng));
            let tricks = solve_deal(board.deal);
            let par = par(&board, &tricks);
            for found in &par.contracts {
                let taken = tricks[found.contract.bid.strain].get(found.declarer).get();
                assert_eq!(i32::from(taken) - i32::from(found.contract.bid.level.get()) - 6, i32::from(found.overtricks), "{board:?} {par:?}");
                assert_eq!(score(&board, found.contract, found.declarer, taken), par.score, "{board:?} {par:?}");
                sacrifices += usize::from(found.overtricks < 0);
            }
        }
        assert!(sacrifices > 0);
    }
}
