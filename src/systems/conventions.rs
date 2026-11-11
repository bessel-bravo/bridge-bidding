//! Conventions: bidding lines that aren't any one system's own.
//!
//! Each module offers packages: generic nodes and discriminators as an
//! [`Authored`](crate::system::author::Authored), consistent on its own, that a
//! system adds with `with`.  Where packages are alternatives (natural or multi
//! weak twos, say), a system takes one, and the checker proves the result.

pub mod notrump;
pub mod weak_twos;
