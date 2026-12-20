//! End-to-end checks of the command-line interface.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bridge-bidding"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn hand_prints_its_facts() {
    let output = run(&["hand", "AKQ2.KJ3.Q72.J54"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("16 HCP  LTC 7  NLTC 7.5  4=3=3=3 (4333, balanced)"), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn deal_prints_all_four_seats() {
    let deal = "N:AKQ2.KJ3.Q72.J54 JT98.AQT.AK.AKQT 765.98765.JT9.98 43.42.86543.7632";
    let text = stdout(&run(&["deal", deal]));
    assert_eq!(text.lines().count(), 4);
    assert!(text.contains("2=2=5=4 (5422, unbalanced)"), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn a_short_hand_is_an_error_not_a_panic() {
    let output = run(&["hand", "AKQ.KJ3.Q72.J54"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("got 12 cards"));
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn replay_reports_each_board_and_fails_on_the_illegal_one() {
    let output = run(&["replay", "data/sample.pbn"]);
    assert_eq!(output.status.code(), Some(1));

    let text = stdout(&output);
    assert!(text.contains("N     E     S     W\n1NT   X     2♥    P\nP     P\n"), "{text}");
    assert!(text.contains("N     E     S     W\n                  P\n1♣    X"), "{text}");
    assert!(text.contains("Contract: 2♥ by S"), "{text}");
    assert!(text.contains("Auction unfinished: E to act"), "{text}");
    assert!(
        text.contains("Illegal: call 3 (1♣ by W) is illegal: Law 27: insufficient bid"),
        "{text}"
    );
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn ambiguity_lists_the_discriminators_the_openings_need() {
    let text = stdout(&run(&["ambiguity"]));
    // Counts move whenever hand states widen, so only the findings are pinned.
    assert!(text.contains("major opening  1♠ vs 1♥: "), "{text}");
    assert!(text.contains("1NT opening vs major opening: "), "{text}");
    let never = &text[text.find("Never contested: no discriminator needed\n").expect("never contested")..];
    assert!(never.contains("\n  1NT opening vs 2NT opening\n"), "{text}");
}

#[test]
#[ignore = "slow: recompiles the whole system once per discriminator; run with --ignored"]
fn check_reports_ties_discriminators_and_forcing() {
    let output = run(&["check"]);
    assert_eq!(output.status.code(), Some(1));

    let text = stdout(&output);
    assert!(text.starts_with("1♦ P: 3♣ and 2♦ need a discriminator for "), "{text}");
    assert!(!text.contains("\nopening: "), "{text}");
    assert!(text.contains("2♦ P 2NT P: 3♥ and 3♠ need a discriminator for "), "{text}");
    // Every forcing bid is answered now, Jacoby included.
    assert!(text.contains("1♥ P 2NT [Jacoby 2NT, game forcing]\n      points ok; outcome ok"), "{text}");
    // Longest suit takes priority: without it, other rules pick differently (6♥-5♠).
    assert!(text.contains("decides     major opening: longest suit"), "{text}");
    assert!(text.contains("needed      major opening: higher-ranking suit"), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn tree_prints_a_position_as_an_if_else_list() {
    let text = stdout(&run(&["tree"]));
    assert!(text.starts_with("opening\n  if 15-17 TP, balanced: 1NT\n"), "{text}");
    assert!(text.contains("  else: P"), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn proofs_show_what_each_opening_proves() {
    let text = stdout(&run(&["proofs"]));
    assert!(text.contains("proves 12-21 TP  ♠ 0-4  ♥ 0-4  ♦ 3-13  ♣ 0-6"), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn bid_picks_a_call_and_says_why() {
    let text = stdout(&run(&["bid", "A2.AQJ32.Q32.432"]));
    assert!(text.starts_with("1♥  because 12+ TP, ♥ 5+"), "{text}");

    // 16 HCP (17 TP) and 5-3-3-2: 1NT outranks the major.
    let text = stdout(&run(&["bid", "A2.AKQ32.K32.432"]));
    assert!(text.starts_with("1NT  because 15-17 TP, balanced"), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn tree_says_which_nodes_are_available_and_why() {
    let text = stdout(&run(&["tree"]));
    assert!(text.contains("  nodes available here:\n"), "{text}");
    assert!(text.contains("\n    1NT opening (when nobody has bid)\n"), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn deals_bid_the_same_way_for_the_same_seed() {
    let first = run(&["deals", "3", "7"]);
    assert!(first.status.success());
    let text = stdout(&first);

    assert!(text.starts_with("3 deals, North dealing, nobody vulnerable (seed 7)"), "{text}");
    assert_eq!(text.matches("\nDeal ").count(), 3, "{text}");
    assert_eq!(text, stdout(&run(&["deals", "3", "7"])));
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn frequency_counts_node_use_and_lists_unused_nodes() {
    let output = run(&["frequency", "5", "3"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.starts_with("5 deals, North dealing, nobody vulnerable (seed 3)"), "{text}");
    assert!(text.contains("  node\n"), "{text}");
    assert!(text.contains("\nNever used ("), "{text}");
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn tree_rejects_an_unauthored_position() {
    let output = run(&["tree", "7N"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no rules after"));
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn bid_rejects_an_unparsable_call_without_panicking() {
    let output = run(&["bid", "A2.AKQ32.K32.432", "♠1"]);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn a_system_can_be_chosen_by_name() {
    let output = run(&["--system", "alex_experimental", "tree"]);
    assert!(output.status.success());
    assert!(stdout(&output).starts_with("opening\n"));

    let output = run(&["--system", "nope", "tree"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown system"));
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn bad_arguments_print_usage() {
    let output = run(&["frobnicate"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
}

#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn games_lists_games_reached_and_missed() {
    let output = run(&["games"]);
    assert!(output.status.success());
    let text = stdout(&output);
    // The last pass may be authored or implicit, "P" or "(P)".
    assert!(text.lines().any(|line| line.contains("1♥ P 2♥ P 3♥ P 4♥ P") && line.contains("reaches game")), "{text}");
    assert!(text.contains("1♠ P 3♠ P P: missed game"), "{text}");
}

/// Practice: a miss names the system's call, its node and the logic; the end
/// of the auction shows the deal, and `explain` walks through the calls
#[test]
#[ignore = "slow tier: cargo test --release -- --ignored"]
fn practice_marks_misses_and_shows_proofs() {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_bridge-bidding"))
        .args(["practice", "7", "--silent"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Seed 7, deal 1, East-West silent: South holds a weak two in spades and
    // opens the multi.
    child.stdin.take().unwrap().write_all(b"1h\nhelp\n2s\nexplain\nq\n\nq\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());

    let text = stdout(&output);
    assert!(text.contains("✗ you bid 1♥; the system bids 2♦"), "{text}");
    assert!(text.contains("node: multi 2♦"), "{text}");
    assert!(text.contains("because a weak two in a major or 22-23 balanced"), "{text}");
    assert!(text.contains("explain"), "{text}"); // help, and the end-of-deal prompt
    assert!(text.contains("✓ 2♠"), "{text}");
    assert!(text.contains("Contract: 2♠ by S"), "{text}");
    assert!(text.contains("Makes double dummy, by declarer:"), "{text}");
    assert!(text.contains("IMPs vs par"), "{text}");
    assert!(text.contains("Call 1 of 10: N P"), "{text}");
    assert!(text.contains("Enter for the next deal, explain to walk through the bidding, q to quit"), "{text}");
    assert!(text.contains("1 of 2 calls matched the system."), "{text}");
}
