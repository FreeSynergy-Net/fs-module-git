//! The `git.remote` kit: scripted refs of a host (exact names only) and the conformance rows every kind of `RemoteRead` must pass.
//!
//! Pattern: Fake and a conformance kit.

use std::collections::BTreeMap;

use async_trait::async_trait;

use crate::{Answer, CommitId, HostRepo, RefName};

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
