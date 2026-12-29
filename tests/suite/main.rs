//! Every integration test, as one binary: the system compiles once for
//! all of them (see `common`).  Filter by module, e.g.
//! `cargo test --release responses::`.

mod authoring;
mod cli;
mod common;
mod competition;
mod consistency;
mod controls;
mod dont;
mod escapes;
mod game_lines;
mod jacoby;
mod major_games;
mod major_responses;
mod notrump;
mod opening;
mod overcalls;
mod passed_hand;
mod prove;
mod responses;
mod slam;
mod strong_two_clubs;
mod weak_twos;
