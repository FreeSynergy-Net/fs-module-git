//! The changes of a range: the tree diff of two flat trees with exact moves, and the hidden set dropped before anything is paired.
//!
//! Pattern: Pure function. No repository access; it works on the flattened leaves only.

use std::collections::{BTreeMap, BTreeSet};

use fs_module_git::{Change, ChangedPath, GitRefusal, TreePath, is_hidden_path};

use crate::tree_walk::Entry;

/// The leaves a reader may see: the hidden set is dropped from both sides before anything is paired, listed or counted.
pub(crate) fn visible(
    files: BTreeMap<gix::bstr::BString, Entry>,
) -> BTreeMap<gix::bstr::BString, Entry> {
    files
        .into_iter()
        .filter(|(path, _)| TreePath::new(path).map_or(true, |p| !is_hidden_path(&p)))
        .collect()
}

/// The tree diff of two flat trees: added, deleted, modified (another object or another kind), and the renames that are exact (the same
/// object id, one path gone and one path new, paired in path order). No similarity guess: one fixed rule.
pub(crate) fn tree_diff(
    old: &BTreeMap<gix::bstr::BString, Entry>,
    new: &BTreeMap<gix::bstr::BString, Entry>,
) -> Result<Vec<ChangedPath>, GitRefusal> {
    let mut added: Vec<&gix::bstr::BString> = Vec::new();
    let mut deleted: Vec<&gix::bstr::BString> = Vec::new();
    let mut out: Vec<(gix::bstr::BString, Change)> = Vec::new();
    for (path, entry) in new {
        match old.get(path) {
            None => added.push(path),
            Some(before) if before != entry => out.push((path.clone(), Change::Modified)),
            Some(_) => {}
        }
    }
    for path in old.keys() {
        if !new.contains_key(path) {
            deleted.push(path);
        }
    }
    // the deleted paths by object id, each list in path order: the pairing looks only at the paths of the same object
    let mut by_id: std::collections::HashMap<gix::ObjectId, Vec<&gix::bstr::BString>> =
        std::collections::HashMap::new();
    for path in &deleted {
        by_id.entry(old[*path].id).or_default().push(*path);
    }
    let mut taken: BTreeSet<&gix::bstr::BString> = BTreeSet::new();
    for path in &added {
        let wanted = &new[*path];
        let from = by_id.get(&wanted.id).and_then(|same| {
            same.iter()
                .find(|d| !taken.contains(**d) && &old[**d] == wanted)
        });
        match from {
            Some(from) => {
                taken.insert(*from);
                out.push((
                    (*path).clone(),
                    Change::Renamed {
                        from: TreePath::new(from).map_err(|_| GitRefusal::Oversize)?,
                    },
                ));
            }
            None => out.push(((*path).clone(), Change::Added)),
        }
    }
    for path in deleted {
        if !taken.contains(path) {
            out.push((path.clone(), Change::Deleted));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.into_iter()
        .map(|(path, change)| {
            Ok(ChangedPath {
                path: TreePath::new(&path).map_err(|_| GitRefusal::Oversize)?,
                change,
            })
        })
        .collect()
}
