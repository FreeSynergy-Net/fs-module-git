//! `RefName`: a ref in its FULL form only (`refs/heads/..`, `refs/tags/..`, `refs/remotes/..`), made through `branch`, `tag` or `full`.
//! A bare short name can be a branch or a tag, the same ambiguity that broke the rpc Windows `-p` (Advisor1 R2). Checked by the git ref
//! rules; a leading `-` is impossible (the form starts with `refs/`) and the short parts refuse it too.
//!
//! Pattern: Value object (valid on construction, no `Default`).

use std::fmt;

use crate::refusal::ValueRefusal;

const MAX_REF_BYTES: usize = 255;

/// The checks of git's `check-ref-format` for the part after the prefix; `allow_trailing_slash` is for a prefix of refs.
// git compares `.lock` case sensitively: that is the rule, not a file extension of ours
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn tail_ok(tail: &str, allow_trailing_slash: bool) -> bool {
    let tail = if allow_trailing_slash {
        tail.strip_suffix('/').unwrap_or(tail)
    } else {
        tail
    };
    if tail.is_empty()
        || tail.contains("..")
        || tail.contains("@{")
        || tail.contains("//")
        || tail == "@"
    {
        return false;
    }
    if tail.chars().any(|c| {
        c.is_control()
            || c == '\u{7f}'
            || matches!(c, ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\')
    }) {
        return false;
    }
    tail.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.starts_with('-')
            && !part.ends_with(".lock")
            && !part.ends_with('.')
    })
}

/// A full ref name.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefName(String);

impl RefName {
    /// `refs/heads/<name>`.
    ///
    /// # Errors
    /// [`ValueRefusal::BadRef`] when `name` breaks the git ref rules (also when it already starts with `refs/`).
    pub fn branch(name: &str) -> Result<Self, ValueRefusal> {
        Self::with_prefix("refs/heads/", name)
    }

    /// `refs/tags/<name>`.
    ///
    /// # Errors
    /// As [`Self::branch`].
    pub fn tag(name: &str) -> Result<Self, ValueRefusal> {
        Self::with_prefix("refs/tags/", name)
    }

    /// A ref in the full form: it must start with `refs/heads/`, `refs/tags/` or `refs/remotes/`.
    ///
    /// # Errors
    /// [`ValueRefusal::BadRef`] for a short name, another prefix, or a break of the git ref rules.
    pub fn full(text: &str) -> Result<Self, ValueRefusal> {
        for prefix in ["refs/heads/", "refs/tags/", "refs/remotes/"] {
            if let Some(tail) = text.strip_prefix(prefix) {
                return Self::with_prefix(prefix, tail);
            }
        }
        Err(ValueRefusal::BadRef)
    }

    fn with_prefix(prefix: &str, tail: &str) -> Result<Self, ValueRefusal> {
        if prefix.len() + tail.len() > MAX_REF_BYTES || !tail_ok(tail, false) {
            return Err(ValueRefusal::BadRef);
        }
        Ok(Self(format!("{prefix}{tail}")))
    }

    /// The full text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this ref is under `prefix`.
    #[must_use]
    pub fn is_under(&self, prefix: &RefPrefix) -> bool {
        self.0.starts_with(prefix.as_str())
    }
}

impl fmt::Display for RefName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A prefix of branch refs such as `refs/heads/unreviewed/` (always ends with `/`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RefPrefix(String);

impl RefPrefix {
    /// `refs/heads/<prefix>/`.
    ///
    /// # Errors
    /// [`ValueRefusal::BadRef`] when `prefix` breaks the git ref rules.
    pub fn branches(prefix: &str) -> Result<Self, ValueRefusal> {
        let name = prefix.trim_end_matches('/');
        if name.len() + 12 > MAX_REF_BYTES || !tail_ok(name, false) {
            return Err(ValueRefusal::BadRef);
        }
        Ok(Self(format!("refs/heads/{name}/")))
    }

    /// The text, ending with `/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
