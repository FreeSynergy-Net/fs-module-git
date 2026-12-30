//! A whole tree of TEXT files, read from one commit through [`VersionControlRead`] (bounded, never cut), and the change that turns one such
//! tree into another. The registry index writer uses both: the deployed index is read at the fetched head, the generated files are the
//! wanted tree, and [`change_between`] is what `publish_files` commits.
//!
//! Pattern: Facade over the reads of one snapshot; Value objects.

use std::collections::BTreeMap;

use crate::commit::TreeChange;
use crate::commit_id::CommitId;
use crate::range_and_names::{Limit, TreePath};
use crate::reads::{EntryKind, VersionControlRead};
use crate::refusal::{GitRefusal, ValueRefusal};

/// The bounds of one tree read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeLimits {
    /// The most files.
    pub max_files: usize,
    /// The most bytes of one file.
    pub max_file_bytes: u32,
    /// The most bytes of all files together.
    pub max_total_bytes: u64,
}

/// Why a tree was not read whole.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeReadRefusal {
    /// The repository said no.
    Git(GitRefusal),
    /// More files, or more bytes, than the limits: never a shorter tree.
    TooLarge,
    /// An entry that is no plain text file (a link, a submodule, an executable, a file that is not UTF-8).
    NotPlainText,
}

/// Every file of the tree at `at` (a path below `under`, or the whole tree when `None`) with its text.
///
/// # Errors
/// [`TreeReadRefusal`]: a tree over the limits or with an entry that is not a plain text file is refused, never read in part.
pub fn read_tree_texts<R: VersionControlRead>(
    reader: &R,
    at: &CommitId,
    under: Option<&TreePath>,
    limits: &TreeLimits,
) -> Result<BTreeMap<String, String>, TreeReadRefusal> {
    let per_dir = Limit::new(Limit::CEILING).map_err(|_| TreeReadRefusal::TooLarge)?;
    let mut out = BTreeMap::new();
    let mut total: u64 = 0;
    let mut folders: Vec<Option<TreePath>> = vec![under.cloned()];
    while let Some(folder) = folders.pop() {
        let listed = reader
            .files(at, folder.as_ref(), per_dir)
            .map_err(TreeReadRefusal::Git)?;
        for entry in listed.entries {
            match entry.kind {
                EntryKind::Directory => folders.push(Some(entry.path)),
                EntryKind::File => {
                    let read = reader
                        .content(at, &entry.path, limits.max_file_bytes)
                        .map_err(TreeReadRefusal::Git)?;
                    if read.truncated {
                        return Err(TreeReadRefusal::TooLarge);
                    }
                    total += u64::try_from(read.bytes.len()).unwrap_or(u64::MAX);
                    let text =
                        String::from_utf8(read.bytes).map_err(|_| TreeReadRefusal::NotPlainText)?;
                    let path = String::from_utf8(entry.path.as_bytes().to_vec())
                        .map_err(|_| TreeReadRefusal::NotPlainText)?;
                    out.insert(path, text);
                    if out.len() > limits.max_files || total > limits.max_total_bytes {
                        return Err(TreeReadRefusal::TooLarge);
                    }
                }
                _ => return Err(TreeReadRefusal::NotPlainText),
            }
        }
    }
    Ok(out)
}

/// The change from the `deployed` files to the `wanted` ones: a wanted file that is new or differs is written; a deployed file that is
/// not wanted and for which `generated` says it belongs to the generated set is removed (files of the repository that are no part of the
/// generated set, such as the readme, are never touched). `None` when nothing differs.
///
/// # Errors
/// [`ValueRefusal`] as [`TreeChange::new`] says, also for a path that is not a plain tree path.
pub fn change_between(
    wanted: &BTreeMap<String, String>,
    deployed: &BTreeMap<String, String>,
    generated: &dyn Fn(&str) -> bool,
) -> Result<Option<TreeChange>, ValueRefusal> {
    let mut files = Vec::new();
    for (path, text) in wanted {
        if deployed.get(path) != Some(text) {
            files.push((TreePath::new(path.as_bytes())?, text.clone().into_bytes()));
        }
    }
    let mut removes = Vec::new();
    for path in deployed.keys() {
        if !wanted.contains_key(path) && generated(path) {
            removes.push(TreePath::new(path.as_bytes())?);
        }
    }
    if files.is_empty() && removes.is_empty() {
        return Ok(None);
    }
    TreeChange::new(files, removes).map(Some)
}
