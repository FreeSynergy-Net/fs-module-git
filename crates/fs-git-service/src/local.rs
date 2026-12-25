//! A local repository read through gix.
//!
//! Pattern: Adapter. The repository is opened with the isolated configuration (no system, user or environment configuration, no
//! includes), a repository that has object alternates is refused (they would read objects from outside the registered folder), and every
//! failure of gix becomes a stable [`GitRefusal`] code with no detail in the answer.

use std::collections::{BTreeMap, BTreeSet};

use fs_kernel_types::Utc;
use fs_module_git::{
    Ancestry, Change, ChangedPath, CommitFact, CommitId, CommitRange, GitRead, GitRefusal,
    Identity, Limit, RefName, RepoPath, Subject, TreePath,
};

use crate::tree_walk::{Entry, flatten};

/// A local repository, opened for reading.
pub struct LocalRepository {
    repo: gix::ThreadSafeRepository,
}

impl std::fmt::Debug for LocalRepository {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalRepository").finish_non_exhaustive()
    }
}

impl LocalRepository {
    /// Open the repository at `path`, for reading only.
    ///
    /// # Errors
    /// [`GitRefusal::NotARepository`] for a folder that is no repository, one that gix cannot open, or one that has object alternates.
    pub fn open(path: &RepoPath) -> Result<Self, GitRefusal> {
        let repo =
            gix::ThreadSafeRepository::open_opts(path.as_path(), gix::open::Options::isolated())
                .map_err(|_| GitRefusal::NotARepository)?;
        if repo
            .git_dir()
            .join("objects")
            .join("info")
            .join("alternates")
            .exists()
        {
            return Err(GitRefusal::NotARepository);
        }
        Ok(Self { repo })
    }

    pub(crate) fn local(&self) -> gix::Repository {
        self.repo.to_thread_local()
    }

    /// The id as gix has it, after the hash kind of the id was checked against the repository's.
    pub(crate) fn object_id(&self, id: &CommitId) -> Result<gix::ObjectId, GitRefusal> {
        let oid =
            gix::ObjectId::from_hex(id.as_str().as_bytes()).map_err(|_| GitRefusal::Failed)?;
        if oid.kind() != self.repo.to_thread_local().object_hash() {
            return Err(GitRefusal::MixedHash);
        }
        Ok(oid)
    }

    pub(crate) fn commit_id(oid: impl AsRef<gix::oid>) -> Result<CommitId, GitRefusal> {
        CommitId::new(&oid.as_ref().to_hex().to_string()).map_err(|_| GitRefusal::Failed)
    }

    /// The commit, or `UnknownCommit` when the repository has no such object (or it is no commit).
    pub(crate) fn commit(
        repo: &gix::Repository,
        oid: gix::ObjectId,
    ) -> Result<gix::Commit<'_>, GitRefusal> {
        repo.find_commit(oid).map_err(|_| GitRefusal::UnknownCommit)
    }

    fn fact(commit: &gix::Commit<'_>) -> Result<CommitFact, GitRefusal> {
        let decoded = commit.decode().map_err(|_| GitRefusal::Failed)?;
        let who = |sig: gix::actor::SignatureRef<'_>| -> Result<(Identity, Utc), GitRefusal> {
            let time = sig.time().map_err(|_| GitRefusal::Failed)?;
            let name = std::str::from_utf8(sig.name).map_err(|_| GitRefusal::Oversize)?;
            let email = std::str::from_utf8(sig.email).map_err(|_| GitRefusal::Oversize)?;
            let identity = Identity::new(name, email).map_err(|_| GitRefusal::Oversize)?;
            Ok((
                identity,
                Utc::from_millis(time.seconds.saturating_mul(1000)),
            ))
        };
        let (author, authored_at) = who(decoded.author().map_err(|_| GitRefusal::Failed)?)?;
        let (committer, committed_at) =
            who(decoded.committer().map_err(|_| GitRefusal::Failed)?)?;
        let message = std::str::from_utf8(decoded.message).map_err(|_| GitRefusal::Oversize)?;
        let subject =
            Subject::new(message.lines().next().unwrap_or("")).map_err(|_| GitRefusal::Oversize)?;
        let parents = decoded
            .parents()
            .map(Self::commit_id)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(CommitFact {
            id: Self::commit_id(commit.id)?,
            parents,
            author,
            committer,
            authored_at,
            committed_at,
            subject,
        })
    }
}

impl GitRead for LocalRepository {
    fn ancestor(&self, a: &CommitId, b: &CommitId) -> Result<Ancestry, GitRefusal> {
        if a.kind() != b.kind() {
            return Err(GitRefusal::MixedHash);
        }
        let (oa, ob) = (self.object_id(a)?, self.object_id(b)?);
        let repo = self.local();
        Self::commit(&repo, oa)?;
        Self::commit(&repo, ob)?;
        let base = repo.merge_base(oa, ob).ok().flatten().map(gix::Id::detach);
        Ok(Ancestry {
            is_ancestor: base == Some(oa),
            merge_base: base.map(Self::commit_id).transpose()?,
        })
    }

    fn log(&self, range: &CommitRange, limit: Limit) -> Result<Vec<CommitFact>, GitRefusal> {
        let head = self.object_id(range.head())?;
        let base = range.base().map(|b| self.object_id(b)).transpose()?;
        let repo = self.local();
        Self::commit(&repo, head)?;
        if let Some(base) = base {
            Self::commit(&repo, base)?;
        }
        let mut walk = repo.rev_walk([head]);
        if let Some(base) = base {
            walk = walk.with_hidden([base]);
        }
        let walk = walk.all().map_err(|_| GitRefusal::Failed)?;
        let mut facts: Vec<CommitFact> = Vec::new();
        for info in walk {
            let info = info.map_err(|_| GitRefusal::Failed)?;
            if facts.len() >= limit.get() as usize {
                return Err(GitRefusal::TooMany { limit: limit.get() });
            }
            facts.push(Self::fact(&Self::commit(&repo, info.id)?)?);
        }
        Ok(topological(facts))
    }

    fn changed_paths(
        &self,
        range: &CommitRange,
        limit: Limit,
    ) -> Result<Vec<ChangedPath>, GitRefusal> {
        let head = self.object_id(range.head())?;
        let base = range.base().map(|b| self.object_id(b)).transpose()?;
        let repo = self.local();
        let new_tree = Self::commit(&repo, head)?
            .tree_id()
            .map_err(|_| GitRefusal::Failed)?
            .detach();
        let old = match base {
            Some(base) => Some(
                Self::commit(&repo, base)?
                    .tree_id()
                    .map_err(|_| GitRefusal::Failed)?
                    .detach(),
            ),
            None => None,
        };
        let new_files = flatten(&repo, new_tree)?;
        let old_files = match old {
            Some(tree) => flatten(&repo, tree)?,
            None => BTreeMap::new(),
        };
        let found = tree_diff(&old_files, &new_files)?;
        if found.len() > limit.get() as usize {
            return Err(GitRefusal::TooMany { limit: limit.get() });
        }
        Ok(found)
    }

    fn resolve(&self, r: &RefName) -> Result<CommitId, GitRefusal> {
        let repo = self.local();
        let mut reference = repo
            .try_find_reference(r.as_str())
            .map_err(|_| GitRefusal::Failed)?
            .ok_or(GitRefusal::UnknownRef)?;
        let id = reference.peel_to_id().map_err(|_| GitRefusal::UnknownRef)?;
        Self::commit_id(id.detach())
    }
}

/// Newest first, a parent never before its child, ties by committer time (newest first) then by id: one fixed order.
fn topological(facts: Vec<CommitFact>) -> Vec<CommitFact> {
    let ids: BTreeSet<CommitId> = facts.iter().map(|f| f.id.clone()).collect();
    let mut waiting: BTreeMap<CommitId, usize> = BTreeMap::new();
    for fact in &facts {
        for parent in &fact.parents {
            if ids.contains(parent) {
                *waiting.entry(parent.clone()).or_insert(0) += 1;
            }
        }
    }
    let mut by_id: BTreeMap<CommitId, CommitFact> =
        facts.into_iter().map(|f| (f.id.clone(), f)).collect();
    let mut ready: Vec<CommitId> = by_id
        .keys()
        .filter(|id| !waiting.contains_key(*id))
        .cloned()
        .collect();
    let mut out = Vec::with_capacity(by_id.len());
    while !ready.is_empty() {
        ready.sort_by(|a, b| {
            let (fa, fb) = (&by_id[a], &by_id[b]);
            fb.committed_at
                .millis()
                .cmp(&fa.committed_at.millis())
                .then_with(|| a.cmp(b))
        });
        let next = ready.remove(0);
        let fact = by_id.remove(&next).expect("a ready id is in the map");
        for parent in &fact.parents {
            if let Some(n) = waiting.get_mut(parent) {
                *n -= 1;
                if *n == 0 {
                    waiting.remove(parent);
                    ready.push(parent.clone());
                }
            }
        }
        out.push(fact);
    }
    out
}

/// The tree diff of two flat trees: added, deleted, modified (another object or another kind), and the renames that are exact (the same
/// object id, one path gone and one path new, paired in path order). No similarity guess: one fixed rule.
fn tree_diff(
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
    let mut taken: BTreeSet<&gix::bstr::BString> = BTreeSet::new();
    for path in &added {
        let wanted = &new[*path];
        let from = deleted
            .iter()
            .find(|d| !taken.contains(**d) && &old[**d] == wanted);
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
