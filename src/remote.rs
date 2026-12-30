//! The set `git.remote`: what a HOST says a full ref name points at, read only. One word, [`RemoteRead::remote_ref`], for a branch and for a
//! tag, on every kind (an OS git remote, a GitHub repository): the land and tag steps of a release ask it ("tag free" is `None`; "the
//! tag is annotated and names the reviewed commit" is [`RemoteRef::AnnotatedTag`]).
//!
//! A `remote_ref` answer is a SNAPSHOT, never a lock: whoever writes because of it goes through [`crate::GitAct::advance_fast_forward`] (a
//! lease on the head it read) or [`crate::GitAct::tag_annotated`] (a tag that appeared meanwhile is [`crate::ActRefusal::TagExists`]).
//!
//! Pattern: Strategy (kinds behind one trait); Value object.

use async_trait::async_trait;

use crate::ci::Answer;
use crate::commit_id::CommitId;
use crate::range_and_names::HostRepo;
use crate::ref_name::RefName;

/// What a full ref name points at on the host.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteRef {
    /// A branch, or a lightweight tag: the ref points at this commit directly.
    Commit(CommitId),
    /// An annotated tag, peeled ONE level: the id of the tag object and the commit it points at.
    AnnotatedTag {
        /// The id of the tag object (the same hex form as a commit id).
        tag: CommitId,
        /// The commit the tag object names.
        commit: CommitId,
    },
    /// The ref exists but is none of the above (a tag of a tag, a tag of a tree or a blob, a ref to a tree): it is NOT free, and no
    /// release rule may take it as a commit.
    Other,
}

/// Whether `name` is a full branch or tag name, the only refs of this set.
#[must_use]
pub fn is_branch_or_tag(name: &RefName) -> bool {
    let text = name.as_str();
    [("refs/heads/"), ("refs/tags/")].iter().any(|prefix| {
        text.strip_prefix(prefix)
            .is_some_and(|rest| !rest.is_empty())
    })
}

/// The read half of `git.remote`. All words are `&self`: no write, no token (a lease is the kind's, per call).
#[async_trait]
pub trait RemoteRead: Send + Sync {
    /// What the host says `full_ref` (`refs/heads/<name>` or `refs/tags/<name>`, never a short name) points at: `None` when the ref does not
    /// exist (a tag name is then free), [`RemoteRef`] otherwise. Only an EXACT single ref counts: a host answer that lists refs of a
    /// prefix is never taken as a match, and a name outside heads and tags is `Refused`.
    ///
    /// A snapshot, not a lock (see the module doc).
    async fn remote_ref(&self, to: &HostRepo, full_ref: &RefName) -> Answer<Option<RemoteRef>>;
}
