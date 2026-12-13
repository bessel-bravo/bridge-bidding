//! Blocks: generic nodes, and the discriminators between them, that any
//! system can opt in to.
//!
//! Each block is a module of plain functions returning nodes, and offers its
//! whole content as a package ([`Authored`](crate::system::author::Authored))
//! through `package()`, consistent on its own.  A system is a recipe
//! ([`systems`](crate::systems)): which packages, in what order, and the few
//! discriminators and margins that order one block against another.
//!
//! Blocks refer to each other's nodes by the names their defining blocks
//! export as constants (`openings::MAJOR_OPENING`, say): those are the hooks
//! one block hangs off another by.  A block that follows other nodes takes
//! their names as parameters where it can (Stayman and transfers after
//! whichever notrump bids a system names).
//!
//! - [`constructive`]: our side's auction while the opponents are silent.
//! - [`notrump`]: responding to our notrump bids.
//! - [`weak_twos`]: weak two openings (natural, or the multi) and the answers.
//! - [`preempts`]: answering a three-level pre-empt.
//! - [`competitive`]: overcalls, first answers once both sides have acted,
//!   and part scores.
//! - [`games`]: the generic game and notrump slam nodes that end every line.
//! - [`slam`]: key cards and cue bids, in the slam layer.
//! - [`passes`]: what each pass means: to play, can't compete, or authored.

pub mod competitive;
pub mod constructive;
pub mod games;
pub mod notrump;
pub mod passes;
pub mod preempts;
pub mod slam;
pub mod weak_twos;
