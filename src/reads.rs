//! The other reads of the version-control set: `refs`, `files` and `content`, as facts with the commit they were read from.
//!
//! * One snapshot per command: `files` and `content` take the commit id the command resolved at its start, and every byte of the answer
//!   comes from that id, so a repository that changes during the read never gives a mixed answer (the answer names the id).
//! * The hidden set ([`is_hidden_path`]) is never listed, read or counted, for every seat.
//! * Never cut: a list over its limit is `TooMany`; a blob over its ceiling carries its real size and `truncated`.
//!
//! Pattern: Strategy (kinds behind [`VersionControlRead`]) with Value objects. Deviation: none.

use crate::{CommitId, CommitRange, GitRead, GitRefusal, Limit, RefName, TreePath};

/// What kind of ref a name is.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    /// Under `refs/heads/`.
    Branch,
    /// Under `refs/tags/`.
    Tag,
}

/// One ref and the commit it points to (an annotated tag is peeled to its commit).
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefFact {
    /// The full name.
    pub name: RefName,
    /// Branch or tag.
    pub kind: RefKind,
    /// The commit.
    pub id: CommitId,
}

/// The refs of a repository.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refs {
    /// The commit the checked-out head points to, when it points to one (an unborn branch has none).
    pub head: Option<CommitId>,
    /// Every branch and tag, sorted by name bytes.
    pub entries: Vec<RefFact>,
}

/// What an entry of a folder is.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// A file.
    File,
    /// An executable file.
    Executable,
    /// A folder.
    Directory,
    /// A link: listed, never followed.
    Link,
    /// A submodule: listed, never opened.
    Submodule,
}

/// One entry of a folder.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    /// The path from the root of the tree.
    pub path: TreePath,
    /// What it is.
    pub kind: EntryKind,
    /// The size of a file in bytes (links and submodules have none, folders have none).
    pub size: Option<u64>,
}

/// The entries of one folder at one commit.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files {
    /// The commit every entry was read from.
    pub at: CommitId,
    /// The entries, sorted by path bytes; the hidden set is not among them.
    pub entries: Vec<FileEntry>,
}

/// The bytes of one file at one commit, under the ceiling.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    /// The commit the file was read from.
    pub at: CommitId,
    /// The real size of the file in bytes.
    pub size: u64,
    /// The bytes, at most the ceiling.
    pub bytes: Vec<u8>,
    /// The file is longer than `bytes`.
    pub truncated: bool,
    /// A NUL byte in the first 8 KiB: not text.
    pub binary: bool,
}

/// The reads of the set `version-control` over a local repository, besides [`GitRead`]. `files` and `content` read from the given
/// commit and nothing else.
pub trait VersionControlRead: GitRead {
    /// The branches and tags.
    ///
    /// # Errors
    /// [`GitRefusal::TooMany`] over `limit`, never a cut list; the refusals of an unreadable repository.
    fn refs(&self, limit: Limit) -> Result<Refs, GitRefusal>;

    /// The entries of the folder `dir` (`None`: the root) at the commit `at`, one level.
    ///
    /// # Errors
    /// [`GitRefusal::UnknownCommit`], [`GitRefusal::UnknownPath`] for a path that is not a folder there, [`GitRefusal::TooMany`].
    fn files(
        &self,
        at: &CommitId,
        dir: Option<&TreePath>,
        limit: Limit,
    ) -> Result<Files, GitRefusal>;

    /// At most `ceiling` bytes of the file `path` at the commit `at`.
    ///
    /// # Errors
    /// [`GitRefusal::UnknownCommit`], [`GitRefusal::UnknownPath`], [`GitRefusal::NotAFile`] for a folder, a link or a submodule.
    fn content(&self, at: &CommitId, path: &TreePath, ceiling: u32) -> Result<Content, GitRefusal>;

    /// The diff of the one file `path` between the base and the head of `range` (no base: against nothing), as unified text.
    ///
    /// # Errors
    /// [`GitRefusal::UnknownCommit`], [`GitRefusal::MixedHash`], [`GitRefusal::UnknownPath`] when the path is on neither side or is in the
    /// hidden set, [`GitRefusal::NotAFile`] when it is not a file on a side that has it, [`GitRefusal::Oversize`] when a side or the text is over
    /// its bound (never a cut diff).
    fn diff(
        &self,
        range: &CommitRange,
        path: &TreePath,
        bounds: DiffBounds,
    ) -> Result<FileDiff, GitRefusal>;
}

/// Whether a path is in the hidden set: a segment that is the git directory (any case, with trailing dots or spaces as some systems
/// read them) or one of the files git or the system keeps credentials in.
#[must_use]
pub fn is_hidden_path(path: &TreePath) -> bool {
    path.as_bytes().split(|b| *b == b'/').any(|segment| {
        let trimmed: Vec<u8> = {
            let mut s = segment.to_vec();
            while matches!(s.last(), Some(b'.' | b' ')) {
                s.pop();
            }
            s.make_ascii_lowercase();
            s
        };
        matches!(
            trimmed.as_slice(),
            b".git" | b".git-credentials" | b".netrc"
        )
    })
}

/// Whether the first 8 KiB of a blob hold a NUL byte (the one fixed rule for "not text").
#[must_use]
pub fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|b| *b == 0)
}

impl RefFact {
    /// A ref fact.
    #[must_use]
    pub fn new(name: RefName, kind: RefKind, id: CommitId) -> Self {
        Self { name, kind, id }
    }
}

impl Refs {
    /// The refs answer.
    #[must_use]
    pub fn new(head: Option<CommitId>, entries: Vec<RefFact>) -> Self {
        Self { head, entries }
    }
}

impl FileEntry {
    /// An entry of a folder.
    #[must_use]
    pub fn new(path: TreePath, kind: EntryKind, size: Option<u64>) -> Self {
        Self { path, kind, size }
    }
}

impl Files {
    /// The files answer.
    #[must_use]
    pub fn new(at: CommitId, entries: Vec<FileEntry>) -> Self {
        Self { at, entries }
    }
}

impl Content {
    /// The content answer.
    #[must_use]
    pub fn new(at: CommitId, size: u64, bytes: Vec<u8>, truncated: bool, binary: bool) -> Self {
        Self {
            at,
            size,
            bytes,
            truncated,
            binary,
        }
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
