//! The browsing reads of the core: `refs`, `files` and `content` of a local repository, every one from the commit it was given (one
//! snapshot per command), the hidden set never listed or read, every list bounded and never cut.
//!
//! Pattern: Adapter (gix behind [`VersionControlRead`]). Deviation: none.

use std::collections::BTreeMap;

use fs_module_git::{
    CommitId, CommitRange, Content, DiffBounds, DiffKind, EntryKind, FileDiff, FileEntry, Files,
    GitRefusal, Limit, RefFact, RefKind, RefName, Refs, TreePath, VersionControlRead,
    is_hidden_path, looks_binary, window,
};

use crate::LocalRepository;

/// The most bytes of one object this core reads into memory: a larger blob is `Oversize`, never read.
pub const MAX_OBJECT_BYTES: u64 = 64 * 1024 * 1024;

/// The object a path leads to in a tree, and what the entry is; `None` when there is no such path.
fn lookup(
    repo: &gix::Repository,
    root: gix::ObjectId,
    path: &[u8],
) -> Result<Option<(gix::objs::tree::EntryKind, gix::ObjectId)>, GitRefusal> {
    let mut current = root;
    let mut kind = gix::objs::tree::EntryKind::Tree;
    for segment in path.split(|b| *b == b'/') {
        if kind != gix::objs::tree::EntryKind::Tree {
            return Ok(None);
        }
        let tree = repo.find_tree(current).map_err(|_| GitRefusal::Failed)?;
        let decoded = tree.decode().map_err(|_| GitRefusal::Failed)?;
        let Some(found) = decoded.entries.iter().find(|e| e.filename == segment) else {
            return Ok(None);
        };
        kind = found.mode.kind();
        current = found.oid.to_owned();
    }
    Ok(Some((kind, current)))
}

impl LocalRepository {
    fn tree_of(&self, repo: &gix::Repository, at: &CommitId) -> Result<gix::ObjectId, GitRefusal> {
        let commit = Self::commit(repo, self.object_id(at)?)?;
        Ok(commit.tree_id().map_err(|_| GitRefusal::Failed)?.detach())
    }
}

impl VersionControlRead for LocalRepository {
    fn refs(&self, limit: Limit) -> Result<Refs, GitRefusal> {
        let repo = self.local();
        let platform = repo.references().map_err(|_| GitRefusal::Failed)?;
        let mut found: BTreeMap<Vec<u8>, RefFact> = BTreeMap::new();
        for reference in platform.all().map_err(|_| GitRefusal::Failed)? {
            let mut reference = reference.map_err(|_| GitRefusal::Failed)?;
            let name = reference.name().as_bstr().to_vec();
            let kind = if name.starts_with(b"refs/heads/") {
                RefKind::Branch
            } else if name.starts_with(b"refs/tags/") {
                RefKind::Tag
            } else {
                continue;
            };
            let Ok(text) = std::str::from_utf8(&name) else {
                return Err(GitRefusal::Oversize);
            };
            let ref_name = RefName::full(text).map_err(|_| GitRefusal::Oversize)?;
            // a tag of something that is no commit (a tree, a blob) is not offered
            let Ok(id) = reference.peel_to_id() else {
                continue;
            };
            if repo.find_commit(id.detach()).is_err() {
                continue;
            }
            if found.len() >= limit.get() as usize {
                return Err(GitRefusal::TooMany { limit: limit.get() });
            }
            found.insert(
                name,
                RefFact::new(ref_name, kind, Self::commit_id(id.detach())?),
            );
        }
        let head = repo
            .head_id()
            .ok()
            .map(|id| Self::commit_id(id.detach()))
            .transpose()?;
        Ok(Refs::new(head, found.into_values().collect()))
    }

    fn files(
        &self,
        at: &CommitId,
        dir: Option<&TreePath>,
        limit: Limit,
    ) -> Result<Files, GitRefusal> {
        let repo = self.local();
        let root = self.tree_of(&repo, at)?;
        let (folder, prefix): (gix::ObjectId, Vec<u8>) = match dir {
            None => (root, Vec::new()),
            Some(dir) => {
                if is_hidden_path(dir) {
                    return Err(GitRefusal::UnknownPath);
                }
                match lookup(&repo, root, dir.as_bytes())? {
                    Some((gix::objs::tree::EntryKind::Tree, id)) => {
                        let mut prefix = dir.as_bytes().to_vec();
                        prefix.push(b'/');
                        (id, prefix)
                    }
                    _ => return Err(GitRefusal::UnknownPath),
                }
            }
        };
        let tree = repo.find_tree(folder).map_err(|_| GitRefusal::Failed)?;
        let decoded = tree.decode().map_err(|_| GitRefusal::Failed)?;
        let mut entries: Vec<FileEntry> = Vec::new();
        for entry in &decoded.entries {
            let mut bytes = prefix.clone();
            bytes.extend_from_slice(entry.filename);
            let Ok(path) = TreePath::new(&bytes) else {
                return Err(GitRefusal::Oversize);
            };
            if is_hidden_path(&path) {
                continue;
            }
            let (kind, size) = match entry.mode.kind() {
                gix::objs::tree::EntryKind::Tree => (EntryKind::Directory, None),
                gix::objs::tree::EntryKind::Blob => {
                    (EntryKind::File, Self::blob_size(&repo, entry.oid))
                }
                gix::objs::tree::EntryKind::BlobExecutable => {
                    (EntryKind::Executable, Self::blob_size(&repo, entry.oid))
                }
                gix::objs::tree::EntryKind::Link => (EntryKind::Link, None),
                gix::objs::tree::EntryKind::Commit => (EntryKind::Submodule, None),
            };
            if entries.len() >= limit.get() as usize {
                return Err(GitRefusal::TooMany { limit: limit.get() });
            }
            entries.push(FileEntry::new(path, kind, size));
        }
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Files::new(at.clone(), entries))
    }

    fn content(&self, at: &CommitId, path: &TreePath, ceiling: u32) -> Result<Content, GitRefusal> {
        if is_hidden_path(path) {
            return Err(GitRefusal::UnknownPath);
        }
        let repo = self.local();
        let root = self.tree_of(&repo, at)?;
        let Some((kind, id)) = lookup(&repo, root, path.as_bytes())? else {
            return Err(GitRefusal::UnknownPath);
        };
        if !matches!(
            kind,
            gix::objs::tree::EntryKind::Blob | gix::objs::tree::EntryKind::BlobExecutable
        ) {
            return Err(GitRefusal::NotAFile);
        }
        let size = repo.find_header(id).map_err(|_| GitRefusal::Failed)?.size();
        if size > MAX_OBJECT_BYTES {
            return Err(GitRefusal::Oversize);
        }
        let blob = repo.find_blob(id).map_err(|_| GitRefusal::Failed)?;
        let data = &blob.data;
        let (take, truncated) = window(size, ceiling);
        Ok(Content::new(
            at.clone(),
            size,
            data[..(take as usize).min(data.len())].to_vec(),
            truncated,
            looks_binary(data),
        ))
    }

    fn diff(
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

impl LocalRepository {
    /// The size of a blob when its header can be read, else none (the entry is still listed).
    fn blob_size(repo: &gix::Repository, id: &gix::oid) -> Option<u64> {
        repo.find_header(id).ok().map(|h| h.size())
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
