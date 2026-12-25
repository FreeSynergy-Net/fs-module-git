//! `CommitId`: a hex object id with its hash kind inside; sha1 and sha256 never mix (Advisor4 G6). Always the full id: a short id is
//! refused, and the id is never typed by a flow, it is read from the repository.
//!
//! Pattern: Value object (valid on construction, no `Default`).

use std::fmt;

use crate::refusal::ValueRefusal;

/// The hash a repository uses for its objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HashKind {
    /// 40 hex digits.
    Sha1,
    /// 64 hex digits.
    Sha256,
}

/// A commit id: 40 (sha1) or 64 (sha256) lower case hex digits.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitId(String);

impl CommitId {
    /// # Errors
    /// [`ValueRefusal::BadCommitId`] for any other length, for upper case or for a character that is not a hex digit.
    pub fn new(hex: &str) -> Result<Self, ValueRefusal> {
        let ok_len = matches!(hex.len(), 40 | 64);
        if ok_len && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            Ok(Self(hex.to_owned()))
        } else {
            Err(ValueRefusal::BadCommitId)
        }
    }

    /// The hash kind, from the length.
    #[must_use]
    pub fn kind(&self) -> HashKind {
        if self.0.len() == 64 {
            HashKind::Sha256
        } else {
            HashKind::Sha1
        }
    }

    /// The full hex text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
