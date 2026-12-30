//! Test equipment (feature `kit`): a fake repository and a fake host, and the conformance rows every kind of [`GitRead`] must pass.
//!
//! The rows are about what a hostile or large repository must NOT be able to do: a cut list (G1), a mixed hash (G6), an unknown commit
//! that answers a fact, an unstable order. A kind runs [`run_git_read_conformance`] against a repository built from [`Fixture`]'s
//! shape: three commits, `root <- middle <- tip`, in a line.
//!
//! Pattern: Fake (an object over sample data) and a conformance kit (a function that returns every broken row, never stops at the first).

use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;

use crate::{
    Ancestry, Answer, ChangedPath, CiRun, CiScope, CommitFact, CommitId, CommitRange, GitRead,
    GitRefusal, HostCiRead, HostRepo, Limit, RefName,
};

/// The commits of the standard fixture; the repository under test must hold exactly this line of history.
#[derive(Clone, Debug)]
pub struct Fixture {
    /// The first commit.
    pub root: CommitId,
    /// The second commit (parent: `root`).
    pub middle: CommitId,
    /// The third commit (parent: `middle`).
    pub tip: CommitId,
    /// An id of the same hash kind that the repository does not have.
    pub unknown: CommitId,
    /// An id of the OTHER hash kind (sha256 when the repository is sha1).
    pub other_hash: CommitId,
}

/// A repository over sample commits: `commits` oldest first, the changed paths per commit, the local refs.
#[derive(Clone, Debug, Default)]
pub struct FakeRepository {
    commits: Vec<CommitFact>,
    changes: BTreeMap<CommitId, Vec<ChangedPath>>,
    refs: BTreeMap<RefName, CommitId>,
}

impl FakeRepository {
    /// An empty repository.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a commit (its parents must be added before) and the paths it changed.
    #[must_use]
    pub fn with_commit(mut self, fact: CommitFact, changed: Vec<ChangedPath>) -> Self {
        self.changes.insert(fact.id.clone(), changed);
        self.commits.push(fact);
        self
    }

    /// Add a local ref. (Honest note: `changed_paths` of this fake is the union of the commits of the range, newest change
    /// wins, NOT a tree diff; a kind must give the tree diff of base against head.)
    #[must_use]
    pub fn with_ref(mut self, name: RefName, to: CommitId) -> Self {
        self.refs.insert(name, to);
        self
    }

    fn fact(&self, id: &CommitId) -> Result<&CommitFact, GitRefusal> {
        self.commits
            .iter()
            .find(|c| &c.id == id)
            .ok_or(GitRefusal::UnknownCommit)
    }

    fn reachable(&self, from: &CommitId) -> Result<BTreeSet<CommitId>, GitRefusal> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![from.clone()];
        while let Some(id) = todo.pop() {
            if seen.insert(id.clone()) {
                todo.extend(self.fact(&id)?.parents.iter().cloned());
            }
        }
        Ok(seen)
    }

    fn range_ids(&self, range: &CommitRange, limit: Limit) -> Result<Vec<&CommitFact>, GitRefusal> {
        if range
            .base()
            .is_some_and(|b| b.kind() != range.head().kind())
        {
            return Err(GitRefusal::MixedHash);
        }
        let mut ids = self.reachable(range.head())?;
        if let Some(base) = range.base() {
            for gone in self.reachable(base)? {
                ids.remove(&gone);
            }
        }
        let mut facts: Vec<&CommitFact> = self
            .commits
            .iter()
            .filter(|c| ids.contains(&c.id))
            .collect();
        facts.sort_by(|a, b| {
            b.committed_at
                .cmp(&a.committed_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        if facts.len() > limit.get() as usize {
            return Err(GitRefusal::TooMany { limit: limit.get() });
        }
        Ok(facts)
    }
}

impl GitRead for FakeRepository {
    fn ancestor(&self, a: &CommitId, b: &CommitId) -> Result<Ancestry, GitRefusal> {
        if a.kind() != b.kind() {
            return Err(GitRefusal::MixedHash);
        }
        self.fact(a)?;
        let from_b = self.reachable(b)?;
        let from_a = self.reachable(a)?;
        let merge_base = self
            .commits
            .iter()
            .rev()
            .find(|c| from_b.contains(&c.id) && from_a.contains(&c.id))
            .map(|c| c.id.clone());
        Ok(Ancestry {
            is_ancestor: from_b.contains(a),
            merge_base,
        })
    }

    fn log(&self, range: &CommitRange, limit: Limit) -> Result<Vec<CommitFact>, GitRefusal> {
        Ok(self.range_ids(range, limit)?.into_iter().cloned().collect())
    }

    fn changed_paths(
        &self,
        range: &CommitRange,
        limit: Limit,
    ) -> Result<Vec<ChangedPath>, GitRefusal> {
        let mut by_path: BTreeMap<Vec<u8>, ChangedPath> = BTreeMap::new();
        // oldest first, so the newest change of a path is the one that stays
        for fact in self
            .range_ids(
                range,
                Limit::new(Limit::CEILING).map_err(|_| GitRefusal::Failed)?,
            )?
            .into_iter()
            .rev()
        {
            for entry in self.changes.get(&fact.id).into_iter().flatten() {
                by_path.insert(entry.path.as_bytes().to_vec(), entry.clone());
            }
        }
        if by_path.len() > limit.get() as usize {
            return Err(GitRefusal::TooMany { limit: limit.get() });
        }
        Ok(by_path.into_values().collect())
    }

    fn resolve(&self, r: &RefName) -> Result<CommitId, GitRefusal> {
        self.refs.get(r).cloned().ok_or(GitRefusal::UnknownRef)
    }
}

/// A host with scripted answers: what `runs` and `ref_of` answer, whatever is asked.
#[derive(Clone, Debug)]
pub struct FakeHost {
    /// The answer of `runs`.
    pub runs: Answer<Vec<CiRun>>,
    /// The answer of `ref_of`.
    pub head_of_ref: Answer<CommitId>,
}

#[async_trait]
impl HostCiRead for FakeHost {
    async fn runs(&self, _: &HostRepo, _: &CommitId, _: &CiScope) -> Answer<Vec<CiRun>> {
        self.runs.clone()
    }

    async fn ref_of(&self, _: &HostRepo, _: &RefName) -> Answer<CommitId> {
        self.head_of_ref.clone()
    }
}

/// Run every row against `repo`; the result lists every row that failed (empty = the kind conforms).
///
/// # Errors
/// The names of the broken rows.
///
/// # Panics
/// Never: the limits and the ref written in the rows are valid constants.
pub fn run_git_read_conformance<R: GitRead>(
    repo: &R,
    fx: &Fixture,
) -> Result<(), Vec<&'static str>> {
    let mut broken = Vec::new();
    let two = Limit::new(2).expect("2 is a limit");
    let all = Limit::new(10).expect("10 is a limit");
    let whole = CommitRange::new(None, fx.tip.clone());

    let a = repo.ancestor(&fx.root, &fx.tip);
    if !a
        .as_ref()
        .is_ok_and(|a| a.is_ancestor && a.merge_base.as_ref() == Some(&fx.root))
    {
        broken.push("an older commit is an ancestor of the newer one, the merge base is the older");
    }
    if !repo
        .ancestor(&fx.tip, &fx.root)
        .is_ok_and(|a| !a.is_ancestor)
    {
        broken.push("a newer commit is not an ancestor of the older one");
    }
    if repo.ancestor(&fx.root, &fx.other_hash) != Err(GitRefusal::MixedHash) {
        broken.push("sha1 and sha256 in one question are refused as MixedHash");
    }
    if repo.ancestor(&fx.unknown, &fx.tip) != Err(GitRefusal::UnknownCommit) {
        broken.push("an unknown commit is refused, never answered as a fact");
    }
    match repo.log(&whole, all) {
        Ok(log)
            if log
                .iter()
                .map(|c| &c.id)
                .eq([&fx.tip, &fx.middle, &fx.root]) => {}
        _ => broken.push("log is newest first and lists the whole history"),
    }
    if repo.log(&whole, two) != Err(GitRefusal::TooMany { limit: 2 }) {
        broken.push("a range over the limit answers TooMany, never a cut list");
    }
    let since = CommitRange::new(Some(fx.root.clone()), fx.tip.clone());
    if !repo.log(&since, all).is_ok_and(|l| l.len() == 2) {
        broken.push("log of base..head leaves the base and its ancestors out");
    }
    if repo.log(
        &CommitRange::new(Some(fx.other_hash.clone()), fx.tip.clone()),
        all,
    ) != Err(GitRefusal::MixedHash)
    {
        broken.push("a range of two hash kinds is refused as MixedHash");
    }
    if repo
        .changed_paths(&whole, Limit::new(1).expect("1 is a limit"))
        .is_ok_and(|p| p.len() > 1)
    {
        broken.push("changed_paths over the limit never answers a cut list");
    }
    if repo.resolve(&RefName::branch("no-such-branch-here").expect("a branch"))
        != Err(GitRefusal::UnknownRef)
    {
        broken.push("an unknown ref is refused as UnknownRef");
    }
    if broken.is_empty() {
        Ok(())
    } else {
        Err(broken)
    }
}

/// What a host must say for the names of the `git.remote` fixture.
#[derive(Clone, Debug)]
pub struct RemoteFixture {
    /// The repository to ask.
    pub repo: HostRepo,
    /// A branch of the host and its commit.
    pub branch: (RefName, CommitId),
    /// A lightweight tag and its commit.
    pub lightweight: (RefName, CommitId),
    /// An annotated tag, its tag object and its commit.
    pub annotated: (RefName, CommitId, CommitId),
    /// A tag of a tag (or of a tree): it exists, it is neither of the above.
    pub nested: RefName,
    /// A name that does not exist.
    pub missing: RefName,
    /// A tag name that is only a PREFIX of an existing tag name (a host that lists by prefix must not answer with the first item).
    pub prefix_of_existing: RefName,
}

/// A host with scripted refs: exact names only.
#[derive(Clone, Debug, Default)]
pub struct FakeRemote {
    refs: BTreeMap<RefName, crate::RemoteRef>,
}

impl FakeRemote {
    /// A host that knows `name` as `what`.
    #[must_use]
    pub fn with(mut self, name: RefName, what: crate::RemoteRef) -> Self {
        self.refs.insert(name, what);
        self
    }
}

#[async_trait]
impl crate::RemoteRead for FakeRemote {
    async fn remote_ref(
        &self,
        _: &HostRepo,
        full_ref: &RefName,
    ) -> Answer<Option<crate::RemoteRef>> {
        if !crate::is_branch_or_tag(full_ref) {
            return Answer::Refused(crate::HostRefusal::NotFound);
        }
        Answer::Facts {
            value: self.refs.get(full_ref).cloned(),
            read_at: fs_core_time::Utc::from_millis(0),
            cost: crate::Cost(0),
        }
    }
}

/// Run every row of `git.remote` against `kind`; every broken row is listed (empty = the kind conforms).
///
/// # Errors
/// The names of the broken rows.
pub async fn run_remote_read_conformance<R: crate::RemoteRead>(
    kind: &R,
    fx: &RemoteFixture,
) -> Result<(), Vec<&'static str>> {
    use crate::RemoteRef;
    let mut broken = Vec::new();
    let value = |answer: Answer<Option<RemoteRef>>| match answer {
        Answer::Facts { value, .. } => Some(value),
        _ => None,
    };
    if value(kind.remote_ref(&fx.repo, &fx.branch.0).await)
        != Some(Some(RemoteRef::Commit(fx.branch.1.clone())))
    {
        broken.push("a branch is its commit");
    }
    if value(kind.remote_ref(&fx.repo, &fx.lightweight.0).await)
        != Some(Some(RemoteRef::Commit(fx.lightweight.1.clone())))
    {
        broken.push("a lightweight tag is its commit");
    }
    let (name, tag, commit) = &fx.annotated;
    if value(kind.remote_ref(&fx.repo, name).await)
        != Some(Some(RemoteRef::AnnotatedTag {
            tag: tag.clone(),
            commit: commit.clone(),
        }))
    {
        broken.push("an annotated tag is told with its tag object and its peeled commit");
    }
    if value(kind.remote_ref(&fx.repo, &fx.nested).await) != Some(Some(RemoteRef::Other)) {
        broken.push("a tag of a tag exists and is Other, never a commit and never free");
    }
    if value(kind.remote_ref(&fx.repo, &fx.missing).await) != Some(None) {
        broken.push("a name that does not exist is None (free)");
    }
    if value(kind.remote_ref(&fx.repo, &fx.prefix_of_existing).await) != Some(None) {
        broken.push("a prefix of an existing name is None: a prefix listing is never a match");
    }
    if let Ok(outside) = RefName::full("refs/remotes/origin/main")
        && !matches!(
            kind.remote_ref(&fx.repo, &outside).await,
            Answer::Refused(_)
        )
    {
        broken.push("a ref outside heads and tags is refused");
    }
    if broken.is_empty() {
        Ok(())
    } else {
        Err(broken)
    }
}
