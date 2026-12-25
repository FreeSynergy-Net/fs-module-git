//! The refusals: stable codes, never sentences, never a raw response body or a path outside the repository (Advisor4 S11).
//!
//! Pattern: none, enums with total `match`es. A code is never renamed or reused once released.

/// A function set of this standard; a kind that cannot offer one declares it away (the RELEASED mechanism of declared sets).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SetName {
    /// `git.read`: ancestor, log, changed paths, resolve.
    GitRead,
    /// `host.ci` read half: runs of a commit, the host's commit of a ref.
    HostCi,
}

impl SetName {
    /// The stable word of the set.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::GitRead => "git.read",
            Self::HostCi => "host.ci",
        }
    }
}

/// A value was refused at its constructor.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueRefusal {
    /// Nothing was given.
    Empty,
    /// Over the bound; never cut.
    TooLong,
    /// A control or format (bidi, zero width, ...) character.
    HiddenCharacter,
    /// Not a hex object id of 40 or 64 lower case digits.
    BadCommitId,
    /// Not a ref by the git ref rules, or not in the full form.
    BadRef,
    /// Not a path of the kind the value holds.
    BadPath,
    /// Not an owner or a repository name of a host.
    BadHostName,
    /// A limit of zero or over the fixed ceiling.
    BadLimit,
}

impl ValueRefusal {
    /// The stable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Empty => "git-value-empty",
            Self::TooLong => "git-value-too-long",
            Self::HiddenCharacter => "git-value-hidden-character",
            Self::BadCommitId => "git-value-bad-commit-id",
            Self::BadRef => "git-value-bad-ref",
            Self::BadPath => "git-value-bad-path",
            Self::BadHostName => "git-value-bad-host-name",
            Self::BadLimit => "git-value-bad-limit",
        }
    }
}

/// Why a read of a repository gave no answer.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitRefusal {
    /// The path is not a readable repository.
    NotARepository,
    /// A commit the repository does not have.
    UnknownCommit,
    /// A ref the repository does not have.
    UnknownRef,
    /// More entries than the limit: never a cut list (Advisor4 G1, Advisor1 R5).
    TooMany {
        /// The limit that was asked for.
        limit: u32,
    },
    /// A text of the repository is over a bound or has a hidden character (a hostile history is refused, not shown cut).
    Oversize,
    /// A sha1 id and a sha256 id in one question (Advisor4 G6).
    MixedHash,
    /// The kind needs a git binary and there is none (the CLI-only operations are declared away at run time).
    NoGitBinary,
    /// The kind does not offer this set.
    DeclaredAway(SetName),
    /// The path is not in the tree at that commit (or is in the hidden set, which says the same).
    UnknownPath,
    /// The repository has no working tree (it is bare): there is no status to tell.
    NoWorktree,
    /// The path is a folder, a link or a submodule where a file was asked.
    NotAFile,
    /// The read took longer than the seconds ceiling (the door gave up waiting; the answer says nothing else).
    TimedOut,
    /// The read failed in a way the caller cannot act on; the kind logs the detail, the answer carries none.
    Failed,
}

impl GitRefusal {
    /// The stable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::NotARepository => "git-not-a-repository",
            Self::UnknownCommit => "git-unknown-commit",
            Self::UnknownRef => "git-unknown-ref",
            Self::TooMany { .. } => "git-too-many",
            Self::Oversize => "git-oversize",
            Self::MixedHash => "git-mixed-hash",
            Self::NoGitBinary => "git-no-binary",
            Self::DeclaredAway(_) => "git-declared-away",
            Self::UnknownPath => "git-unknown-path",
            Self::NotAFile => "git-not-a-file",
            Self::NoWorktree => "git-no-worktree",
            Self::TimedOut => "git-timed-out",
            Self::Failed => "git-failed",
        }
    }
}

/// Why a host answered no facts (and it is not a matter of waiting: that is [`crate::Pending`]).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostRefusal {
    /// The host has no such repository or ref.
    NotFound,
    /// The host does not let this read (a missing right).
    Forbidden,
    /// The kind does not offer this set.
    DeclaredAway(SetName),
}

impl HostRefusal {
    /// The stable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "host-not-found",
            Self::Forbidden => "host-forbidden",
            Self::DeclaredAway(_) => "host-declared-away",
        }
    }
}
