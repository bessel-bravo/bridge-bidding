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
fn check_proves_the_demo_system() {
    let output = run(&["check"]);
    assert!(output.status.success());
    assert!(stdout(&output).contains("over 15152 hand states"));
}

#[test]
fn proofs_show_what_pass_denies() {
    let text = stdout(&run(&["proofs"]));
    assert!(text.contains("proves 0-11 HCP"), "{text}");
}

#[test]
fn bid_picks_a_call_and_says_why() {
    let text = stdout(&run(&["bid", "A2.AKQ32.K32.432"]));
    assert!(text.starts_with("1♥  because 12+ HCP"), "{text}");

    let text = stdout(&run(&["bid", "K32.K432.A432.32", "1H", "P"]));
    assert!(text.starts_with("P"), "{text}");
    let text = stdout(&run(&["bid", "K32.K432.A432.A2", "1H", "P"]));
    assert!(text.starts_with("4♥"), "{text}");
}

#[test]
fn bid_rejects_an_unparsable_call_without_panicking() {
    let output = run(&["bid", "A2.AKQ32.K32.432", "♠1"]);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn bad_arguments_print_usage() {
    let output = run(&["frobnicate"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
}
