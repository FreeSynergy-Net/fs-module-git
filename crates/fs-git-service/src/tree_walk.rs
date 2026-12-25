//! The files of a tree, flattened and bounded: every file path with its mode and object id, sorted by path bytes. A hostile tree (a
//! million entries, a very deep nesting) is refused at the bound, never walked to its end and never cut.
//!
//! Pattern: Iterator over the tree objects with a budget. Deviation: none.

use std::collections::BTreeMap;

use fs_module_git::GitRefusal;
use gix::bstr::BString;
use gix::objs::tree::EntryKind;

/// The most entries (files and folders) one flattening visits.
pub const MAX_ENTRIES: usize = 500_000;
/// The deepest nesting of folders it follows.
pub const MAX_DEPTH: usize = 128;

/// The kind of a leaf entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// A file.
    File,
    /// An executable file.
    Executable,
    /// A link (never followed).
    Link,
    /// A submodule (never opened).
    Submodule,
}

/// A leaf of a tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What it is.
    pub leaf: Leaf,
    /// Its object id.
    pub id: gix::ObjectId,
}

/// Flatten `root` (a tree id) into its leaves, by path.
///
/// # Errors
/// [`GitRefusal::Oversize`] when the tree has more entries than [`MAX_ENTRIES`] or is nested deeper than [`MAX_DEPTH`];
/// [`GitRefusal::Failed`] when an object cannot be read.
pub fn flatten(
    repo: &gix::Repository,
    root: gix::ObjectId,
) -> Result<BTreeMap<BString, Entry>, GitRefusal> {
    let mut out = BTreeMap::new();
    let mut seen = 0_usize;
    let mut stack = vec![(BString::default(), root, 0_usize)];
    while let Some((prefix, id, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err(GitRefusal::Oversize);
        }
        let tree = repo.find_tree(id).map_err(|_| GitRefusal::Failed)?;
        let decoded = tree.decode().map_err(|_| GitRefusal::Failed)?;
        for entry in &decoded.entries {
            seen += 1;
            if seen > MAX_ENTRIES {
                return Err(GitRefusal::Oversize);
            }
            let mut path = prefix.clone();
            if !path.is_empty() {
                path.push(b'/');
            }
            path.extend_from_slice(entry.filename);
            let id = entry.oid.to_owned();
            match entry.mode.kind() {
                EntryKind::Tree => stack.push((path, id, depth + 1)),
                EntryKind::Blob => {
                    out.insert(
                        path,
                        Entry {
                            leaf: Leaf::File,
                            id,
                        },
                    );
                }
                EntryKind::BlobExecutable => {
                    out.insert(
                        path,
                        Entry {
                            leaf: Leaf::Executable,
                            id,
                        },
                    );
                }
                EntryKind::Link => {
                    out.insert(
                        path,
                        Entry {
                            leaf: Leaf::Link,
                            id,
                        },
                    );
                }
                EntryKind::Commit => {
                    out.insert(
                        path,
                        Entry {
                            leaf: Leaf::Submodule,
                            id,
                        },
                    );
                }
            }
        }
    }
    Ok(out)
}
