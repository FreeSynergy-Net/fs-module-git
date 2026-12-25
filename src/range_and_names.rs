//! The other checked values: `CommitRange`, `Limit`, `RepoPath`, `HostRepo`, `TreePath`, `Identity`.
//!
//! Pattern: Value objects (valid on construction, no `Default`, never cut).

use std::fmt;
use std::path::{Component, Path, PathBuf, Prefix};

use crate::commit_id::CommitId;
use crate::refusal::ValueRefusal;
use crate::text::line;

/// `base..head`: the commits reachable from `head` and not from `base`; no `base` means all reachable from `head`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommitRange {
    base: Option<CommitId>,
    head: CommitId,
}

impl CommitRange {
    /// A range; `base` and `head` must use the same hash kind (G6), which `GitRead` answers as `MixedHash` otherwise.
    #[must_use]
    pub fn new(base: Option<CommitId>, head: CommitId) -> Self {
        Self { base, head }
    }

    /// The exclusive start.
    #[must_use]
    pub fn base(&self) -> Option<&CommitId> {
        self.base.as_ref()
    }

    /// The inclusive end.
    #[must_use]
    pub fn head(&self) -> &CommitId {
        &self.head
    }
}

/// How many entries a list may have: at least 1, at most [`Limit::CEILING`] (a hostile repository cannot make a list unbounded). The
/// default of a kind is DATA of that kind; this crate has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Limit(u32);

impl Limit {
    /// The fixed ceiling.
    pub const CEILING: u32 = 10_000;

    /// # Errors
    /// [`ValueRefusal::BadLimit`] for 0 or more than [`Self::CEILING`].
    pub fn new(n: u32) -> Result<Self, ValueRefusal> {
        if (1..=Self::CEILING).contains(&n) {
            Ok(Self(n))
        } else {
            Err(ValueRefusal::BadLimit)
        }
    }

    /// The number.
    #[must_use]
    pub fn get(self) -> u32 {
        self.0
    }
}

/// The local path of a repository: absolute, no `..`, no NUL, never a URL.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RepoPath(PathBuf);

impl RepoPath {
    /// # Errors
    /// [`ValueRefusal::BadPath`] for a relative path, a `..` segment, a NUL or something that reads as a URL.
    pub fn new(path: &Path) -> Result<Self, ValueRefusal> {
        let text = path.to_string_lossy();
        let bad = !path.is_absolute()
            || text.contains('\0')
            || text.contains("://")
            || network_or_device(path, &text)
            || path.components().any(|c| matches!(c, Component::ParentDir));
        if bad {
            Err(ValueRefusal::BadPath)
        } else {
            Ok(Self(path.to_path_buf()))
        }
    }

    /// The path.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

/// A path on a network share or a device: the Windows UNC (`\\server\share`), the verbatim and device forms (`\\?\`, `\\.\`) and the
/// double-slash form that Windows reads as UNC. Refused on EVERY system (a local repository path never starts so, and on Windows a network
/// path would reach a remote server and send the person's NTLM credential to it). Only a drive letter prefix passes the component check.
fn network_or_device(path: &Path, text: &str) -> bool {
    text.starts_with("\\\\")
        || text.starts_with("//")
        || path
            .components()
            .any(|c| matches!(c, Component::Prefix(p) if !matches!(p.kind(), Prefix::Disk(_))))
}

fn host_word(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= 100
        && word != "."
        && word != ".."
        && !word.starts_with('-')
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// `owner` and `name` of a repository on a host; letters, digits, `-`, `_`, `.` only, so no userinfo, no `/`, no `@` can be in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HostRepo {
    owner: String,
    name: String,
}

impl HostRepo {
    /// # Errors
    /// [`ValueRefusal::BadHostName`] when either word is empty, over 100 bytes, `.`/`..`, starts with `-` or has another character.
    pub fn new(owner: &str, name: &str) -> Result<Self, ValueRefusal> {
        if host_word(owner) && host_word(name) {
            Ok(Self {
                owner: owner.to_owned(),
                name: name.to_owned(),
            })
        } else {
            Err(ValueRefusal::BadHostName)
        }
    }

    /// The owner word.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The repository word.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for HostRepo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// A path inside a tree, the EXACT text git has (never normalised, never lossy; Advisor4 G4): valid UTF-8 (a path that is not is refused,
/// never shown lossy), no control or format character (a newline or a bidi control cannot hide in it, Advisor4 M1), not empty, not
/// absolute, no `.` or `..` or empty segment.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TreePath(Vec<u8>);

impl TreePath {
    /// # Errors
    /// [`ValueRefusal::BadPath`] as described above; [`ValueRefusal::TooLong`] over 4096 bytes.
    pub fn new(bytes: &[u8]) -> Result<Self, ValueRefusal> {
        if bytes.len() > 4096 {
            return Err(ValueRefusal::TooLong);
        }
        let bad = bytes.is_empty()
            || std::str::from_utf8(bytes).map_or(true, |t| t.chars().any(crate::text::is_hidden))
            || bytes.contains(&0)
            || bytes.starts_with(b"/")
            || bytes
                .split(|b| *b == b'/')
                .any(|s| s.is_empty() || s == b"." || s == b"..");
        if bad {
            Err(ValueRefusal::BadPath)
        } else {
            Ok(Self(bytes.to_vec()))
        }
    }

    /// The exact bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// An author or a committer: name and e-mail as text; over the bound or with a control or format character it is refused, never cut
/// or masked, and two identities are equal only when every byte is (Advisor4 G2).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    name: String,
    email: String,
}

impl Identity {
    /// # Errors
    /// [`ValueRefusal::Empty`], [`ValueRefusal::TooLong`] or [`ValueRefusal::HiddenCharacter`] for either part.
    pub fn new(name: &str, email: &str) -> Result<Self, ValueRefusal> {
        Ok(Self {
            name: line(name)?,
            email: line(email)?,
        })
    }

    /// The name, exactly.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The e-mail, exactly.
    #[must_use]
    pub fn email(&self) -> &str {
        &self.email
    }
}
