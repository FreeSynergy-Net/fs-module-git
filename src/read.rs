//! The set `git.read`: four questions about a LOCAL repository. Facts only; no write, no fetch, no config read, no file contents.
//!
//! Pattern: Strategy (kinds behind one trait) with Value objects for everything that crosses it.

use fs_kernel_types::Utc;

use crate::commit_id::CommitId;
use crate::range_and_names::{CommitRange, Identity, Limit, TreePath};
use crate::ref_name::RefName;
use crate::refusal::GitRefusal;
use crate::text::Subject;

/// Whether `a` is an ancestor of `b` (a commit is its own ancestor), and where the two histories meet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ancestry {
    /// `a` is reachable from `b`.
    pub is_ancestor: bool,
    /// The merge base of the two, when there is one.
    pub merge_base: Option<CommitId>,
}

/// One commit as the repository says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitFact {
    /// The commit.
    pub id: CommitId,
    /// Its parents, in order.
    pub parents: Vec<CommitId>,
    /// Who wrote it.
    pub author: Identity,
    /// Who committed it.
    pub committer: Identity,
    /// When it was written.
    pub authored_at: Utc,
    /// When it was committed.
    pub committed_at: Utc,
    /// The first line of its message.
    pub subject: Subject,
}

/// What happened to a path between two commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// New in `head`.
    Added,
    /// Different content or mode.
    Modified,
    /// Gone in `head`.
    Deleted,
    /// Moved; the path of the entry is the NEW side, `from` the old side (both sides are reported, Advisor4 G4).
    Renamed {
        /// The old path.
        from: TreePath,
    },
}

/// One entry of the tree diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedPath {
    /// The path (the new side of a rename).
    pub path: TreePath,
    /// What happened to it.
    pub change: Change,
}

/// The four read words. A kind that cannot offer the set answers [`GitRefusal::DeclaredAway`] to each.
pub trait GitRead {
    /// Whether `a` is an ancestor of `b`.
    ///
    /// # Errors
    /// [`GitRefusal::MixedHash`] for ids of two hash kinds; [`GitRefusal::UnknownCommit`]; the refusals of an unreadable repository.
    fn ancestor(&self, a: &CommitId, b: &CommitId) -> Result<Ancestry, GitRefusal>;

    /// The commits of `range`, in topological order, newest first, ties by committer time then id (one fixed order, a row of the kit).
    ///
    /// # Errors
    /// [`GitRefusal::TooMany`] when the range has more commits than `limit` (never a cut list); [`GitRefusal::Oversize`];
    /// [`GitRefusal::MixedHash`]; [`GitRefusal::UnknownCommit`].
    fn log(&self, range: &CommitRange, limit: Limit) -> Result<Vec<CommitFact>, GitRefusal>;

    /// The tree diff of `range.base` against `range.head` (not the union of the single commits), sorted by path bytes.
    ///
    /// # Errors
    /// As [`Self::log`].
    fn changed_paths(
        &self,
        range: &CommitRange,
        limit: Limit,
    ) -> Result<Vec<ChangedPath>, GitRefusal>;

    /// The commit a LOCAL ref points to. A remote-tracking ref is only as fresh as the last fetch and this crate has no fetch: a rule
    /// that needs the host's state asks the host (`HostCiRead::ref_of`), never this word (Advisor1 R1).
    ///
    /// # Errors
    /// [`GitRefusal::UnknownRef`] and the refusals of an unreadable repository.
    fn resolve(&self, r: &RefName) -> Result<CommitId, GitRefusal>;
}
