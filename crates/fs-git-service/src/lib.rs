//! The reading core of the module git: the `GitRead` words and the `version-control.*` reads of a LOCAL repository through gix, in
//! process. No git program is started, no network is used, no hook, filter or configured command ever runs (gix does not run them and
//! the repository is opened with the isolated configuration), and every list is bounded.
//!
//! Pattern: Adapter (gix behind the `GitRead` port of `fs-module-git`). Deviation: none.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod bounded;
mod browse;
mod changes;
mod inspect;
mod local;
mod tree_walk;

pub use bounded::{Bounded, MAX_WORKERS};
pub use local::LocalRepository;
