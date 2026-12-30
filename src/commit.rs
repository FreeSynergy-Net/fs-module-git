//! The set `git.commit`: ONE new commit in a LOCAL repository from files given as bytes, on top of a parent commit. It is how a writer (the
//! registry index, a generated file set) turns its output into a commit that the acts of `git.act` can then push; nothing here pushes.
//!
//! The files come only from the call: never from a working tree, never through the attributes, filters or hooks of the repository. Every
//! file is a regular file (mode 100644; no executable, no link, no submodule). The author and the committer are the identity the KIND is
//! registered with for the folder, never an argument of the call. A removal is named (`removes`), never inferred from a missing file.
//!
//! Pattern: Value object (the checked change) and Strategy (kinds behind `GitCommit`).

use std::collections::BTreeSet;

use crate::commit_id::CommitId;
use crate::range_and_names::TreePath;
use crate::refusal::{ActRefusal, ValueRefusal};
use crate::text::Subject;

/// The most files one change may write.
pub const MAX_CHANGED_FILES: usize = 10_000;
/// The most bytes of file content one change may carry (all files together).
pub const MAX_CHANGED_BYTES: usize = 64 * 1024 * 1024;

/// The files to write and the paths to remove, checked: the commit is the parent's tree with these changes and nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeChange {
    files: Vec<(TreePath, Vec<u8>)>,
    removes: Vec<TreePath>,
}

impl TreeChange {
    /// # Errors
    /// [`ValueRefusal::Empty`] when there is nothing to do; [`ValueRefusal::TooLong`] over [`MAX_CHANGED_FILES`] files or
    /// [`MAX_CHANGED_BYTES`] bytes; [`ValueRefusal::BadPath`] for a path with a backslash, with a segment `.git` in any letter case (or its
    /// short form `git~1`), a path given twice, a file whose folder is also a file (or the reverse), or a path both written and removed.
    pub fn new(
        files: Vec<(TreePath, Vec<u8>)>,
        removes: Vec<TreePath>,
    ) -> Result<Self, ValueRefusal> {
        if files.is_empty() && removes.is_empty() {
            return Err(ValueRefusal::Empty);
        }
        let total: usize = files.iter().map(|(_, bytes)| bytes.len()).sum();
        if files.len() + removes.len() > MAX_CHANGED_FILES || total > MAX_CHANGED_BYTES {
            return Err(ValueRefusal::TooLong);
        }
        let mut seen: BTreeSet<&[u8]> = BTreeSet::new();
        let paths = files.iter().map(|(p, _)| p).chain(removes.iter());
        for path in paths.clone() {
            if !plain(path) || !seen.insert(path.as_bytes()) {
                return Err(ValueRefusal::BadPath);
            }
        }
        // a file under a path that is itself a file (a/b and a/b/c) cannot be one tree: sorted with `/` first, a folder's name is followed
        // directly by its children, so comparing NEIGHBOURS finds every clash
        let mut keys: Vec<Vec<u8>> = paths
            .map(|p| {
                p.as_bytes()
                    .iter()
                    .map(|b| if *b == b'/' { 0 } else { *b })
                    .collect()
            })
            .collect();
        keys.sort();
        if keys.windows(2).any(|pair| {
            pair[1].len() > pair[0].len()
                && pair[1].starts_with(&pair[0])
                && pair[1][pair[0].len()] == 0
        }) {
            return Err(ValueRefusal::BadPath);
        }
        Ok(Self { files, removes })
    }

    /// The files to write, each with its bytes.
    #[must_use]
    pub fn files(&self) -> &[(TreePath, Vec<u8>)] {
        &self.files
    }

    /// The paths to remove from the parent's tree (each must be a file of the parent: otherwise the commit is refused with `UnknownPath`).
    #[must_use]
    pub fn removes(&self) -> &[TreePath] {
        &self.removes
    }
}

/// A path git itself would treat specially or that a Windows checkout could turn into another path: no segment that is `.git` in any letter
/// case, with trailing dots or blanks (`.git.`, `.git `), its short form `git~1`, and none of the files that change how git reads a tree
/// (`.gitmodules`, `.gitattributes`).
fn plain(path: &TreePath) -> bool {
    let bytes = path.as_bytes();
    if bytes.contains(&b'\\') || bytes.iter().any(u8::is_ascii_control) {
        return false;
    }
    bytes.split(|b| *b == b'/').all(|segment| {
        let lower = segment.to_ascii_lowercase();
        let trimmed = lower
            .iter()
            .rposition(|b| *b != b'.' && *b != b' ')
            .map_or(&lower[..0], |last| &lower[..=last]);
        trimmed != b".git"
            && trimmed != b"git~1"
            && trimmed != b".gitmodules"
            && trimmed != b".gitattributes"
    })
}

/// Make ONE commit in the repository the kind is registered for.
pub trait GitCommit {
    /// The commit whose tree is the tree of `parent` (empty when `None`) with `change` applied, whose parent is `parent`, with `message`.
    /// The author and the committer are the identity of the kind. Nothing is pushed and no ref moves: the caller gets the id and decides.
    ///
    /// # Errors
    /// [`ActRefusal::UnknownCommit`] when the repository does not have `parent`; [`ActRefusal::UnknownPath`] when a path to remove is not a
    /// file of `parent` (a removal never passes as a silent no-op); [`ActRefusal::UnsafeConfig`] for a repository configuration
    /// an act refuses; [`ActRefusal::TimedOut`], [`ActRefusal::NoGitBinary`], [`ActRefusal::Failed`].
    fn commit_files(
        &self,
        parent: Option<&CommitId>,
        change: &TreeChange,
        message: &Subject,
    ) -> Result<CommitId, ActRefusal>;
}
