//! The publish step of a generated file set (the registry index): fetch the branch head, build ONE commit on it from the files, move the
//! branch by fast-forward under a lease on the head that was fetched. No retry: a race ends the call and the caller runs again.
//!
//! This moves ANY branch the caller names, with no review of its own: only the writer of a generated file set (the registry index writer,
//! on the index branch of the index repository) calls it; the door that offers it to a program names that branch and nothing else.
//!
//! Pattern: Facade over three sets (`git.fetch`, `git.commit`, `git.act`).

use crate::act::{Branch, GitAct, Pushed};
use crate::commit::{GitCommit, TreeChange};
use crate::fetch::GitFetch;
use crate::range_and_names::HostRepo;
use crate::refusal::ActRefusal;
use crate::text::Subject;

/// Why a publish changed nothing (or may have).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishRefusal {
    /// The branch does not exist on the host: a publish writes to an existing branch only.
    NoHead,
    /// A step refused; the code is the step's. [`ActRefusal::Raced`] means another writer came first and nothing changed;
    /// [`ActRefusal::Unconfirmed`] means the push may have been accepted.
    Step(ActRefusal),
}

/// Publish `change` as one commit on top of the host's head of `branch`.
///
/// # Errors
/// [`PublishRefusal`]; nothing is pushed unless the answer is `Ok` or `Step(Unconfirmed)`.
pub fn publish_files<K>(
    kind: &K,
    to: &HostRepo,
    branch: &Branch,
    change: &TreeChange,
    message: &Subject,
) -> Result<Pushed, PublishRefusal>
where
    K: GitFetch + GitCommit + GitAct,
{
    let head = kind
        .fetch_head(to, branch)
        .map_err(PublishRefusal::Step)?
        .ok_or(PublishRefusal::NoHead)?;
    let commit = kind
        .commit_files(Some(&head), change, message)
        .map_err(PublishRefusal::Step)?;
    kind.advance_fast_forward(to, branch, &head, &commit)
        .map_err(PublishRefusal::Step)
}
