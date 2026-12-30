//! The git read standard: what the release flow needs to read, as FACTS.
//!
//! * Checked values: [`CommitId`] (sha1 and sha256 never mix), [`RefName`] (full form only), [`RefPrefix`], [`CommitRange`], [`Limit`],
//!   [`RepoPath`], [`HostRepo`], [`TreePath`] (exact bytes), [`Identity`], [`Subject`]. Never cut, never masked: a hostile value is refused.
//! * [`GitRead`]: `ancestor`, `log`, `changed_paths`, `resolve` over a local repository; a list over the limit is `TooMany`.
//! * [`HostCiRead`]: `runs` of a commit and `ref_of` on the host, as the open [`Answer`] (facts, `Pending`, refusal).
//! * Refusals are stable codes ([`GitRefusal`], [`HostRefusal`], [`ValueRefusal`]); no sentence, no response body.
//! * [`GitAct`] (set `git.act`): `push_branch` (only `refs/heads/unreviewed/`), `advance_fast_forward`, `tag_annotated`, with their checked values and [`ActRefusal`]; no force, no delete, no URL, no token.
//! * [`GitCommit`] (set `git.commit`): `commit_files`, one commit in a local repository from files given as bytes (checked [`TreeChange`]); nothing is pushed.
//! * [`GitFetch`] (set `git.fetch`): `fetch_head`, the objects of a branch head on the host into the local repository; [`publish_files`] builds on it: fetch, ONE commit from files, fast-forward under a lease.
//! * [`read_tree_texts`] and [`change_between`]: a whole tree of text files at one commit (bounded, never cut) and the change from one tree to another (what `publish_files` commits).
//! * [`RemoteRead`] (set `git.remote`): `remote_ref`, what a host says a full ref name points at (a commit, an annotated tag peeled one level, or nothing: free).
//! * Feature `kit`: the conformance kit every kind of `GitRead` runs, and fakes ([`kit::FakeRepository`], [`kit::FakeHost`]).
//!
//! Deliberately not here: any other write (start a run, force, delete), fetch, config, file contents, a green/red verdict (`fs-lib-release-steps`),
//! tokens or credentials of any kind (a kind takes a lease per call from the vault door), and everything about deployment reviews.
//!
//! Pattern: Strategy (kinds behind traits) with Value objects. Deviation: none.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod act;
mod ci;
mod commit;
mod commit_id;
mod fetch;
mod inspect;
mod publish;
mod range_and_names;
mod read;
mod reads;
mod ref_name;
mod refusal;
mod remote;
mod text;
mod tree_texts;
mod version_control;

#[cfg(feature = "kit")]
pub mod kit;

pub use act::{Branch, GitAct, Pushed, TagRequest, UnreviewedBranch};
pub use ci::{
    Answer, CiEvent, CiJob, CiRun, CiScope, CiState, Cost, HostCiRead, Outcome, Pending,
    PendingWhy, WorkflowRef,
};
pub use commit::{GitCommit, MAX_CHANGED_BYTES, MAX_CHANGED_FILES, TreeChange};
pub use commit_id::{CommitId, HashKind};
pub use fetch::GitFetch;
pub use inspect::{DiffBounds, DiffKind, FileDiff, Status, StatusClass, StatusEntry};
pub use publish::{PublishRefusal, publish_files};
pub use range_and_names::{CommitRange, HostRepo, Identity, Limit, RepoPath, TreePath};
pub use read::{Ancestry, Change, ChangedPath, CommitFact, GitRead};
pub use reads::{
    Content, EntryKind, FileEntry, Files, RefFact, RefKind, Refs, VersionControlRead,
    is_hidden_path, looks_binary,
};
pub use ref_name::{RefName, RefPrefix};
pub use refusal::{ActRefusal, GitRefusal, HostRefusal, SetName, ValueRefusal};
pub use remote::{RemoteRead, RemoteRef, is_branch_or_tag};
pub use text::{MAX_TEXT_BYTES, Subject, is_hidden};
pub use tree_texts::{
    TreeLimits, TreeReadRefusal, change_between, change_between_bytes, read_tree_bytes,
    read_tree_texts,
};
pub use version_control::{
    Bound, CAPABILITY_READ, CeilingRefusal, Ceilings, SET, SET_VERSION, Word, bounded, window,
};
