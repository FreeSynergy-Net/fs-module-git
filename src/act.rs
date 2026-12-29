//! The set `git.act`: the three acts the land path and the release need, as CHECKED values and refusals. No URL, token, path or command
//! line is an argument or an answer: the kind finds the remote of a [`HostRepo`] in its own reviewed row and owns the credential lease.
//!
//! * [`UnreviewedBranch`]: a branch under `refs/heads/unreviewed/` (the only branch a push may rewrite, and only under a lease on the head the caller read).
//! * [`Branch`]: any branch (`refs/heads/..`), advanced by fast-forward only.
//! * [`TagRequest`]: an annotated tag at a commit, with its message and tagger.
//! * [`GitAct`]: `push_branch`, `advance_fast_forward`, `tag_annotated`. No delete, no `--tags`/`--all`/`--mirror`, no remote name, no
//!   unleased force: the words cannot say them.
//!
//! Who may land or tag is the door's rule, the same for every kind; this trait checks only what is true of git.
//!
//! Pattern: Strategy (kinds behind one trait) with Value objects. Deviation: none.

use crate::commit_id::CommitId;
use crate::range_and_names::{HostRepo, Identity};
use crate::ref_name::RefName;
use crate::refusal::{ActRefusal, ValueRefusal};
use crate::text::Subject;

const UNREVIEWED: &str = "refs/heads/unreviewed/";
const HEADS: &str = "refs/heads/";
const TAGS: &str = "refs/tags/";

/// A branch under `refs/heads/unreviewed/`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UnreviewedBranch(RefName);

impl UnreviewedBranch {
    /// # Errors
    /// [`ValueRefusal::NotAnActRef`] when `name` is not under `refs/heads/unreviewed/` (and has something after it).
    pub fn new(name: RefName) -> Result<Self, ValueRefusal> {
        under(&name, UNREVIEWED)
            .then_some(Self(name))
            .ok_or(ValueRefusal::NotAnActRef)
    }

    /// The full ref name.
    #[must_use]
    pub fn name(&self) -> &RefName {
        &self.0
    }
}

/// A branch: `refs/heads/..`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Branch(RefName);

impl Branch {
    /// # Errors
    /// [`ValueRefusal::NotAnActRef`] when `name` is not under `refs/heads/`.
    pub fn new(name: RefName) -> Result<Self, ValueRefusal> {
        under(&name, HEADS)
            .then_some(Self(name))
            .ok_or(ValueRefusal::NotAnActRef)
    }

    /// The full ref name.
    #[must_use]
    pub fn name(&self) -> &RefName {
        &self.0
    }
}

/// An annotated tag to create at a commit (unsigned: signing with an organisation key is the release path's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagRequest {
    name: RefName,
    /// The commit the tag points at.
    pub commit: CommitId,
    /// The tag message, one line.
    pub message: Subject,
    /// Who the tag says made it. The kind sets this identity on the tag or refuses the call: it never takes another one from the
    /// repository's or the machine's own settings.
    pub tagger: Identity,
}

impl TagRequest {
    /// # Errors
    /// [`ValueRefusal::NotAnActRef`] when `name` is not under `refs/tags/`.
    pub fn new(
        name: RefName,
        commit: CommitId,
        message: Subject,
        tagger: Identity,
    ) -> Result<Self, ValueRefusal> {
        if !under(&name, TAGS) {
            return Err(ValueRefusal::NotAnActRef);
        }
        Ok(Self {
            name,
            commit,
            message,
            tagger,
        })
    }

    /// The full tag ref name.
    #[must_use]
    pub fn name(&self) -> &RefName {
        &self.name
    }
}

fn under(name: &RefName, prefix: &str) -> bool {
    name.as_str()
        .strip_prefix(prefix)
        .is_some_and(|rest| !rest.is_empty())
}

/// What the remote said after an act, read back (never assumed): the ref, its old head (none when it was created) and its new head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pushed {
    /// The ref that moved or was created.
    pub reference: RefName,
    /// Its head before, when it existed.
    pub old: Option<CommitId>,
    /// Its head now.
    pub new: CommitId,
}

/// The set `git.act` on a LOCAL repository towards the remote of a host repository. Every word is one plain, non-forced push of one
/// explicit refspec; the answer is the remote's own report.
pub trait GitAct {
    /// Put `branch` on the remote at `commit`, only under `refs/heads/unreviewed/`. `expected_old` is the head the caller READ:
    /// `None` means the branch must not exist yet, `Some(head)` means the remote's head must still be `head`. The kind makes both a
    /// lease on the remote (a compare-and-swap), so one session never overwrites another's draft, and a mismatch is
    /// [`ActRefusal::Raced`] with nothing changed. This is the ONE act that may rewrite history (a draft is rebased), and the type
    /// cannot say it for any other ref.
    ///
    /// # Errors
    /// [`ActRefusal`] with a stable code. Nothing is changed on a refusal, except [`ActRefusal::Unconfirmed`]: the push was accepted but the
    /// read-back did not confirm it, so the remote may have changed.
    fn push_branch(
        &self,
        to: &HostRepo,
        branch: &UnreviewedBranch,
        expected_old: Option<&CommitId>,
        commit: &CommitId,
    ) -> Result<Pushed, ActRefusal>;

    /// Move `branch` on the remote from `expected_old` to `new`, by fast-forward only: `expected_old` must be an ancestor of `new`
    /// ([`ActRefusal::NotFastForward`]) and the remote's head must still be `expected_old` when the push lands: the kind makes that a
    /// compare-and-swap on the remote (a lease on the expected head, which with the ancestor check can only fast-forward), so
    /// [`ActRefusal::Raced`] means nothing was changed. The caller stops and reports; it never retries.
    ///
    /// # Errors
    /// [`ActRefusal`] with a stable code. Nothing is changed on a refusal, except [`ActRefusal::Unconfirmed`]: the push was accepted but the
    /// read-back did not confirm it, so the remote may have changed.
    fn advance_fast_forward(
        &self,
        to: &HostRepo,
        branch: &Branch,
        expected_old: &CommitId,
        new: &CommitId,
    ) -> Result<Pushed, ActRefusal>;

    /// Create the annotated tag and push it. A tag that already exists on the remote is refused ([`ActRefusal::TagExists`]) and stays
    /// unchanged.
    ///
    /// # Errors
    /// [`ActRefusal`] with a stable code. Nothing is changed on a refusal, except [`ActRefusal::Unconfirmed`]: the push was accepted but the
    /// read-back did not confirm it, so the remote may have changed.
    fn tag_annotated(&self, to: &HostRepo, tag: &TagRequest) -> Result<Pushed, ActRefusal>;
}
