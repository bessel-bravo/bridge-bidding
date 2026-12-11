//! The facts of bridge that every system shares: what hands are, and what
//! bidding can say about them.
//!
//! [`state`] is the hidden base: every hand reduced to HCP and exact suit
//! lengths.  An [`abstraction`] partitions that base into named classes, and
//! [`vocabulary`] lists the ones rules may read (balanced, a stopper, a
//! suit's length).  [`fit`] compares two hands, [`knowledge`] says what a set
//! of possible hands proves, and [`tricks`] holds what a partnership expects
//! to take.  Systems are built on these, as blocks ([`crate::blocks`]).

pub mod abstraction;
pub mod fit;
pub mod knowledge;
pub mod private;
pub mod state;
pub mod tricks;
pub mod vocabulary;
