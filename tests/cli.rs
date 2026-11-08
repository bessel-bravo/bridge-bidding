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
fn hand_prints_its_facts() {
    let output = run(&["hand", "AKQ2.KJ3.Q72.J54"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("16 HCP  LTC 7  NLTC 7.5  4=3=3=3 (4333, balanced)"), "{text}");
}

#[test]
fn deal_prints_all_four_seats() {
    let deal = "N:AKQ2.KJ3.Q72.J54 JT98.AQT.AK.AKQT 765.98765.JT9.98 43.42.86543.7632";
    let text = stdout(&run(&["deal", deal]));
    assert_eq!(text.lines().count(), 4);
    assert!(text.contains("2=2=5=4 (5422, unbalanced-unlong)"), "{text}");
}

#[test]
fn a_short_hand_is_an_error_not_a_panic() {
    let output = run(&["hand", "AKQ.KJ3.Q72.J54"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("got 12 cards"));
}

#[test]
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
fn ambiguity_lists_the_discriminators_the_openings_need() {
    let text = stdout(&run(&["ambiguity"]));
    assert!(text.contains("major opening  1♠ vs 1♥: 288 states"), "{text}");
    assert!(text.contains("1NT opening vs major opening: 18 states"), "{text}");
    assert!(text.contains("Never contested: no discriminator needed\n  1NT opening vs weak opening"), "{text}");
}

#[test]
fn check_reports_ties_discriminators_and_forcing() {
    let output = run(&["check"]);
    assert_eq!(output.status.code(), Some(1));

    let text = stdout(&output);
    assert!(text.starts_with("3NT over a minor: 3NT can never be made"), "{text}");
    assert!(!text.contains("need a discriminator"), "{text}");
    assert!(text.contains("1♥ P 2NT [Jacoby 2NT, game forcing]\n      points ok; outcome FAILS"), "{text}");
    assert!(text.contains("not needed  major opening: longest suit"), "{text}");
    assert!(text.contains("needed      major opening: higher-ranking suit"), "{text}");
}

#[test]
fn tree_prints_a_position_as_an_if_else_list() {
    let text = stdout(&run(&["tree"]));
    assert!(text.starts_with("opening\n  if 15-17 HCP, balanced: 1NT\n"), "{text}");
    assert!(text.contains("  else: P"), "{text}");
}

#[test]
fn proofs_show_what_each_opening_proves() {
    let text = stdout(&run(&["proofs"]));
    assert!(text.contains("proves 12-37 HCP  ♠ 0-4  ♥ 0-4  ♦ 4-12  ♣ 0-6"), "{text}");
}

#[test]
fn bid_picks_a_call_and_says_why() {
    let text = stdout(&run(&["bid", "A2.AKJ32.Q32.432"]));
    assert!(text.starts_with("1♥  because 12+ HCP, ♥ 5+"), "{text}");

    // 16 HCP and 5-3-3-2: 1NT outranks the major.
    let text = stdout(&run(&["bid", "A2.AKQ32.K32.432"]));
    assert!(text.starts_with("1NT  because 15-17 HCP, balanced"), "{text}");
}

#[test]
fn tree_says_which_nodes_are_available_and_why() {
    let text = stdout(&run(&["tree"]));
    assert!(text.contains("  nodes available here:\n    1NT opening (when nobody has bid)"), "{text}");
}

#[test]
fn deals_bid_the_same_way_for_the_same_seed() {
    let first = run(&["deals", "3", "7"]);
    assert!(first.status.success());
    let text = stdout(&first);

    assert!(text.starts_with("3 deals, North dealing, nobody vulnerable (seed 7)"), "{text}");
    assert_eq!(text.matches("\nDeal ").count(), 3, "{text}");
    assert_eq!(text, stdout(&run(&["deals", "3", "7"])));
}

#[test]
fn tree_rejects_an_unauthored_position() {
    let output = run(&["tree", "7N"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no rules after"));
}

#[test]
fn bid_rejects_an_unparsable_call_without_panicking() {
    let output = run(&["bid", "A2.AKQ32.K32.432", "♠1"]);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn a_system_can_be_chosen_by_name() {
    let output = run(&["--system", "alex_experimental", "tree"]);
    assert!(output.status.success());
    assert!(stdout(&output).starts_with("opening\n"));

    let output = run(&["--system", "nope", "tree"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown system"));
}

#[test]
fn bad_arguments_print_usage() {
    let output = run(&["frobnicate"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
}
