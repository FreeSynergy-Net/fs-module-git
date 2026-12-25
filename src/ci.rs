//! The read half of `host.ci`: what a host's CI says about a commit, as FACTS, and the host's own commit of a ref. The answer is OPEN:
//! facts, a read that cannot be done NOW (`Pending`), or a refusal. `ci-pending` and `ci-missing` are judgements of the release rules
//! from the facts (an empty list is a fact), never answers of a read. Nothing here sleeps, loops or retries; nothing is ever cut: a list
//! the host or the budget cut is `Pending`, never a shorter `Facts` (Advisor4 G1).
//!
//! Pattern: Strategy (host kinds behind one trait); Value objects.

use async_trait::async_trait;
use fs_kernel_types::Utc;

use crate::commit_id::CommitId;
use crate::range_and_names::{HostRepo, TreePath};
use crate::ref_name::{RefName, RefPrefix};
use crate::refusal::HostRefusal;
use crate::text::Subject;

/// The counted calls a read spent on the host's budget (the counter is the kind's; this is only the number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost(pub u32);

/// Why a read cannot be done now.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PendingWhy {
    /// Our own API budget of the account is low (a floor, data of the kind).
    BudgetLow,
    /// The host said to wait (429, retry-after, rate limit headers).
    RateLimited,
    /// The host cannot be reached for now.
    UnreachableForNow,
    /// The host's answer was cut by paging or by its own cap, so the list would be incomplete.
    Incomplete,
}

impl PendingWhy {
    /// The stable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::BudgetLow => "ci-read-budget-low",
            Self::RateLimited => "ci-read-rate-limited",
            Self::UnreachableForNow => "ci-read-unreachable",
            Self::Incomplete => "ci-read-incomplete",
        }
    }
}

/// A read that cannot be done now, and when to look again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    /// Why.
    pub why: PendingWhy,
    /// The earliest instant to ask again, when the host said.
    pub until: Option<Utc>,
}

/// The open answer of a host read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer<T> {
    /// The facts, when they were read, and what the read cost.
    Facts {
        /// The value.
        value: T,
        /// When the host answered (from the kind's clock).
        read_at: Utc,
        /// The counted calls.
        cost: Cost,
    },
    /// Cannot be read now.
    Pending(Pending),
    /// Refused for good.
    Refused(HostRefusal),
}

/// What started a run. An event the kind does not know is `Other`, NEVER `Push` (Advisor4 G3).
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CiEvent {
    /// A push.
    Push,
    /// A manual or API start (`workflow_dispatch`); never counts for main.
    Dispatch,
    /// A change request.
    ChangeRequest,
    /// Any other event, by the host's own word.
    Other(Subject),
}

/// What a run or a job ended with, as the host says it.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Passed.
    Success,
    /// Failed.
    Failure,
    /// Cancelled.
    Cancelled,
    /// Skipped.
    Skipped,
    /// Any other, by the host's own word.
    Other(Subject),
}

/// Where a run or a job is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CiState {
    /// Waiting to start.
    Queued,
    /// Running.
    Running,
    /// Ended with an outcome. `Completed(Success)` is NOT "green": that is the rule of the release steps over all facts.
    Completed(Outcome),
}

/// The workflow of a run by its FILE, not by its display name (a rule that counts display names is fooled by a second workflow with
/// the same name, Advisor2 R6). A reusable workflow also names the repository and the commit of that file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowRef {
    /// The workflow file path in the repository.
    pub file: TreePath,
    /// The repository and commit of the file when it is a reusable workflow of another repository.
    pub source: Option<(HostRepo, CommitId)>,
}

/// One job of a run (the release rules need the job outcomes, Advisor1 R4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CiJob {
    /// The job name.
    pub name: Subject,
    /// Its state.
    pub state: CiState,
}

/// One run of a host's CI at a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CiRun {
    /// The host's run number.
    pub id: u64,
    /// The workflow, by file.
    pub workflow: WorkflowRef,
    /// The workflow's display name: text only, never counted.
    pub display_name: Subject,
    /// What started it.
    pub event: CiEvent,
    /// The branch it ran on.
    pub branch: RefName,
    /// The commit it ran for.
    pub head: CommitId,
    /// The repository the head commit comes from (a run from a fork has another one, Advisor4 G3).
    pub head_repository: HostRepo,
    /// Which attempt of the run this is.
    pub attempt: u32,
    /// Its state.
    pub state: CiState,
    /// Its jobs.
    pub jobs: Vec<CiJob>,
}

/// Which runs to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CiScope {
    /// Only runs on this branch.
    OnBranch(RefName),
    /// Runs on any branch under this prefix.
    AnyBranchOf(RefPrefix),
    /// Every run of the commit, whatever started it.
    AnyEvent,
}

/// The read half of `host.ci`. All words are `&self`: this trait has no way to write, to start a run or to hold a token (a lease is the
/// kind's, taken per call from the vault door; Advisor4 S4).
#[async_trait]
pub trait HostCiRead: Send + Sync {
    /// The runs of `commit` in `scope`.
    async fn runs(&self, repo: &HostRepo, commit: &CommitId, scope: &CiScope)
    -> Answer<Vec<CiRun>>;

    /// The HOST's own commit of a ref (`ls-remote` or the API, counted): what the release rules compare against, never a local
    /// remote-tracking ref (Advisor1 R1).
    async fn ref_of(&self, repo: &HostRepo, r: &RefName) -> Answer<CommitId>;
}
