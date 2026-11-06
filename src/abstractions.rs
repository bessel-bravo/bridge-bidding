//! Logic that turns raw hands and auctions into the facts bidding cares about.
//!
//! [`state`] is the hidden base: every hand reduced to HCP and exact suit
//! lengths.  An [`abstraction`] partitions that base into named classes, and
//! [`vocabulary`] lists the ones rules may read.  [`fit`] compares two hands.

pub mod abstraction;
pub mod fit;
pub mod private;
pub mod state;
pub mod vocabulary;
