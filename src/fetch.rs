//! The set `git.fetch`: bring the objects of a branch's HEAD on the host into the LOCAL repository, so a commit can be built on top of it.
//! No ref and no working tree of the local repository move, nothing is pushed.
//!
//! Pattern: Strategy (kinds behind `GitFetch`).

use crate::act::Branch;
use crate::commit_id::CommitId;
use crate::range_and_names::HostRepo;
use crate::refusal::ActRefusal;

/// Fetch the head of one branch of a reviewed host repository into the registered local repository.
pub trait GitFetch {
    /// The host's head of `branch` (`None` when the branch does not exist), after its commits and trees are in the local repository. The id
    /// returned is the one the host named; a kind may read the name first and fetch after (a head that moved between the two is refused as
    /// [`ActRefusal::Raced`] when its objects did not come, and otherwise the writer's lease on this id catches it).
    ///
    /// # Errors
    /// [`ActRefusal::ForeignRemote`], [`ActRefusal::UnsafeConfig`], [`ActRefusal::TimedOut`], [`ActRefusal::NoGitBinary`],
    /// [`ActRefusal::Failed`]; nothing is changed except objects added to the local object store.
    fn fetch_head(&self, from: &HostRepo, branch: &Branch) -> Result<Option<CommitId>, ActRefusal>;
}
