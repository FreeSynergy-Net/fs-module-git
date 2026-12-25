//! The git read standard: what the release flow needs to read, as FACTS.
//!
//! * Checked values: [`CommitId`] (sha1 and sha256 never mix), [`RefName`] (full form only), [`RefPrefix`], [`CommitRange`], [`Limit`],
//!   [`RepoPath`], [`HostRepo`], [`TreePath`] (exact bytes), [`Identity`], [`Subject`]. Never cut, never masked: a hostile value is refused.
//! * [`GitRead`]: `ancestor`, `log`, `changed_paths`, `resolve` over a local repository; a list over the limit is `TooMany`.
//! * [`HostCiRead`]: `runs` of a commit and `ref_of` on the host, as the open [`Answer`] (facts, `Pending`, refusal).
//! * Refusals are stable codes ([`GitRefusal`], [`HostRefusal`], [`ValueRefusal`]); no sentence, no response body.
//! * Feature `kit`: the conformance kit every kind of `GitRead` runs, and fakes ([`kit::FakeRepository`], [`kit::FakeHost`]).
//!
//! Deliberately not here: any write (push, start a run), fetch, config, file contents, a green/red verdict (`fs-lib-release-steps`),
//! tokens or credentials of any kind (a kind takes a lease per call from the vault door), and everything about deployment reviews.
//!
//! Pattern: Strategy (kinds behind traits) with Value objects. Deviation: none.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod ci;
mod commit_id;
mod inspect;
mod range_and_names;
mod read;
mod reads;
mod ref_name;
mod refusal;
mod text;
mod version_control;

#[cfg(feature = "kit")]
pub mod kit;

pub use ci::{
    Answer, CiEvent, CiJob, CiRun, CiScope, CiState, Cost, HostCiRead, Outcome, Pending,
    PendingWhy, WorkflowRef,
};
pub use commit_id::{CommitId, HashKind};
pub use inspect::{DiffBounds, DiffKind, FileDiff, Status, StatusClass, StatusEntry};
pub use range_and_names::{CommitRange, HostRepo, Identity, Limit, RepoPath, TreePath};
pub use read::{Ancestry, Change, ChangedPath, CommitFact, GitRead};
pub use reads::{
    Content, EntryKind, FileEntry, Files, RefFact, RefKind, Refs, VersionControlRead,
    is_hidden_path, looks_binary,
};
pub use ref_name::{RefName, RefPrefix};
pub use refusal::{GitRefusal, HostRefusal, SetName, ValueRefusal};
pub use text::{MAX_TEXT_BYTES, Subject, is_hidden};
pub use version_control::{
    Bound, CAPABILITY_READ, CeilingRefusal, Ceilings, SET, SET_VERSION, Word, bounded, window,
};
