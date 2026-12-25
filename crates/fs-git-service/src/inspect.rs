//! The inspecting reads of the core: `status` of a working tree and `diff` of one path, as inherent methods behind the trait.
//!
//! Pattern: Adapter (gix and a line diff behind [`VersionControlRead`](fs_module_git::VersionControlRead)). Deviation: none.

use fs_module_git::{
    CommitRange, DiffBounds, DiffKind, FileDiff, GitRefusal, Limit, Status, StatusClass,
    StatusEntry, TreePath, is_hidden_path, looks_binary,
};

use crate::LocalRepository;
use crate::browse::lookup;

impl LocalRepository {
    pub(crate) fn status_of(&self, limit: Limit) -> Result<Status, GitRefusal> {
        let repo = self.local();
        if repo.is_bare() {
            return Err(GitRefusal::NoWorktree);
        }
        let head = repo
            .head_id()
            .ok()
            .map(|id| Self::commit_id(id.detach()))
            .transpose()?;
        let items = repo
            .status(gix::progress::Discard)
            .map_err(|_| GitRefusal::Failed)?
            .into_iter(Vec::<gix::bstr::BString>::new())
            .map_err(|_| GitRefusal::Failed)?;
        let mut entries: Vec<StatusEntry> = Vec::new();
        for item in items {
            let item = item.map_err(|_| GitRefusal::Failed)?;
            let class = match &item {
                gix::status::Item::TreeIndex(_) => StatusClass::Staged,
                gix::status::Item::IndexWorktree(change) => {
                    use gix::status::index_worktree::iter::Summary;
                    match change.summary() {
                        Some(Summary::Removed) => StatusClass::Deleted,
                        Some(Summary::Added) => StatusClass::Untracked,
                        Some(Summary::IntentToAdd) => StatusClass::Staged,
                        Some(Summary::Conflict) => StatusClass::Conflict,
                        Some(_) => StatusClass::Modified,
                        None => continue,
                    }
                }
            };
            let location = item.location();
            let bytes: &[u8] = location.as_ref();
            let Ok(path) = TreePath::new(bytes.strip_suffix(b"/").unwrap_or(bytes)) else {
                return Err(GitRefusal::Oversize);
            };
            if is_hidden_path(&path) {
                continue;
            }
            if entries.len() >= limit.get() as usize {
                return Err(GitRefusal::TooMany { limit: limit.get() });
            }
            entries.push(StatusEntry::new(path, class));
        }
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Status::new(head, entries))
    }

    pub(crate) fn diff_of(
        &self,
        range: &CommitRange,
        path: &TreePath,
        bounds: DiffBounds,
    ) -> Result<FileDiff, GitRefusal> {
        if is_hidden_path(path) {
            return Err(GitRefusal::UnknownPath);
        }
        let repo = self.local();
        let head_tree = self.tree_of(&repo, range.head())?;
        let base_tree = range.base().map(|b| self.tree_of(&repo, b)).transpose()?;
        let old = match base_tree {
            Some(tree) => Self::side(&repo, tree, path)?,
            None => None,
        };
        let new = Self::side(&repo, head_tree, path)?;
        if old.is_none() && new.is_none() {
            return Err(GitRefusal::UnknownPath);
        }
        let (old_size, new_size) = (old.as_ref().map(|s| s.1), new.as_ref().map(|s| s.1));
        let change = match (&old, &new) {
            (None, _) => DiffKind::Added,
            (_, None) => DiffKind::Deleted,
            (Some(a), Some(b)) if a.0 == b.0 => DiffKind::Unchanged,
            _ => DiffKind::Modified,
        };
        let bytes = |side: &Option<(gix::ObjectId, u64)>| -> Result<Vec<u8>, GitRefusal> {
            match side {
                Some((id, _)) => Ok(repo
                    .find_blob(*id)
                    .map_err(|_| GitRefusal::Failed)?
                    .data
                    .clone()),
                None => Ok(Vec::new()),
            }
        };
        let (a, b) = (bytes(&old)?, bytes(&new)?);
        let (a_text, b_text) = (std::str::from_utf8(&a), std::str::from_utf8(&b));
        let binary = looks_binary(&a) || looks_binary(&b) || a_text.is_err() || b_text.is_err();
        let unified = match (binary, change, a_text, b_text) {
            (false, DiffKind::Added | DiffKind::Deleted | DiffKind::Modified, Ok(a), Ok(b)) => {
                let shown = path.as_bytes();
                let name = String::from_utf8_lossy(shown);
                similar::TextDiff::from_lines(a, b)
                    .unified_diff()
                    .context_radius(3)
                    .header(&format!("a/{name}"), &format!("b/{name}"))
                    .to_string()
            }
            _ => String::new(),
        };
        let too_long = u32::try_from(unified.len()).map_or(true, |n| n > bounds.bytes)
            || u32::try_from(unified.matches('\n').count()).map_or(true, |n| n > bounds.lines);
        if too_long {
            return Err(GitRefusal::Oversize);
        }
        Ok(FileDiff::new(
            range.base().cloned(),
            range.head().clone(),
            path.clone(),
            change,
            old_size,
            new_size,
            binary,
            unified,
        ))
    }
}

/// The most bytes of one side of a diff this core compares: a larger side is `Oversize` before any line is compared (the work is bounded).
pub const MAX_DIFF_INPUT_BYTES: u64 = 2 * 1_048_576;

impl LocalRepository {
    /// The blob (id and size) the path leads to on one side, `None` when there is no such path, `NotAFile` for a folder, a link or a
    /// submodule, `Oversize` over [`MAX_DIFF_INPUT_BYTES`].
    fn side(
        repo: &gix::Repository,
        tree: gix::ObjectId,
        path: &TreePath,
    ) -> Result<Option<(gix::ObjectId, u64)>, GitRefusal> {
        let Some((kind, id)) = lookup(repo, tree, path.as_bytes())? else {
            return Ok(None);
        };
        if !matches!(
            kind,
            gix::objs::tree::EntryKind::Blob | gix::objs::tree::EntryKind::BlobExecutable
        ) {
            return Err(GitRefusal::NotAFile);
        }
        let size = repo.find_header(id).map_err(|_| GitRefusal::Failed)?.size();
        if size > MAX_DIFF_INPUT_BYTES {
            return Err(GitRefusal::Oversize);
        }
        Ok(Some((id, size)))
    }
}
