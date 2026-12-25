//! The answers of the two inspecting reads: `status` of a working tree and `diff` of one path.
//!
//! Pattern: Value objects (non-exhaustive, made by `new`). A list over its limit is `TooMany`, a diff over its bounds is refused, never cut.

use crate::{CommitId, TreePath};

/// What the working tree says of one path.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusClass {
    /// Changed in the working tree against the index (another content or kind).
    Modified,
    /// Gone from the working tree.
    Deleted,
    /// In the working tree and in neither the index nor the head, and not ignored.
    Untracked,
    /// Changed in the index against the head (staged).
    Staged,
    /// An unresolved merge conflict.
    Conflict,
}

/// One path of the status.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusEntry {
    /// The path (an untracked folder is named without its trailing slash).
    pub path: TreePath,
    /// What it is.
    pub class: StatusClass,
}

impl StatusEntry {
    /// A status entry.
    #[must_use]
    pub fn new(path: TreePath, class: StatusClass) -> Self {
        Self { path, class }
    }
}

/// The state of a working tree: the head and the paths that differ. No content, no file system path, no ignored file.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// The commit the checked-out head points to, when it points to one.
    pub head: Option<CommitId>,
    /// The paths that differ, sorted by path bytes then class; the hidden set is not among them.
    pub entries: Vec<StatusEntry>,
}

impl Status {
    /// The status answer.
    #[must_use]
    pub fn new(head: Option<CommitId>, entries: Vec<StatusEntry>) -> Self {
        Self { head, entries }
    }
}

/// What happened to the one path between two commits.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    /// The path is new in the head.
    Added,
    /// The path is gone in the head.
    Deleted,
    /// Another object (or another kind of entry).
    Modified,
    /// The same object on both sides.
    Unchanged,
}

/// The limits of one diff: the bytes and the lines of its text. A diff over either is refused, never cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffBounds {
    /// The most bytes of the unified text.
    pub bytes: u32,
    /// The most lines of the unified text.
    pub lines: u32,
}

/// The diff of ONE path between two commits of a range (the base absent: against nothing).
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiff {
    /// The base commit, when the range has one.
    pub base: Option<CommitId>,
    /// The head commit every new side was read from.
    pub head: CommitId,
    /// The path.
    pub path: TreePath,
    /// What happened.
    pub change: DiffKind,
    /// The size of the old side, when there is one.
    pub old_size: Option<u64>,
    /// The size of the new side, when there is one.
    pub new_size: Option<u64>,
    /// A side is not text (a NUL in its first 8 KiB or not valid UTF-8): there is no text, only the sizes.
    pub binary: bool,
    /// The unified diff (three lines of context); empty for a binary file, an unchanged file or a pure add of an empty file.
    pub unified: String,
}

impl FileDiff {
    /// A diff answer.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        base: Option<CommitId>,
        head: CommitId,
        path: TreePath,
        change: DiffKind,
        old_size: Option<u64>,
        new_size: Option<u64>,
        binary: bool,
        unified: String,
    ) -> Self {
        Self {
            base,
            head,
            path,
            change,
            old_size,
            new_size,
            binary,
            unified,
        }
    }
}
