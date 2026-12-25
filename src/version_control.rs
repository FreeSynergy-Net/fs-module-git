//! The words and the limits of the version-control read service (command set `version-control@0.1`, capability `version-control.read`):
//! what the module says over its door, never what it does inside. No repository is read here.
//!
//! * [`Word`]: the six read words (`refs`, `log`, `files`, `content`, `diff`, `status`) and their keys.
//! * [`Ceilings`]: every limit of an answer. The ceiling is COMPILED into the crate; a configured value may only LOWER it, and a value above
//!   it is a refusal ([`CeilingRefusal`]) that the service answers by not starting. Nothing clamps silently.
//! * [`bounded`] and [`window`]: a list over its limit is `TooMany` (never a cut list), a blob over its ceiling is a counted window
//!   that says it is cut.
//!
//! Pattern: Value objects with a Builder (`with_*` refuse above the ceiling). Deviation: none.

use crate::GitRefusal;

/// The name of the command set.
pub const SET: &str = "version-control";
/// The version of the command set.
pub const SET_VERSION: &str = "0.1";
/// The capability every read word asks the door for, on the named repository.
pub const CAPABILITY_READ: &str = "version-control.read";

/// The read words of the set.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Word {
    /// The branches and tags with their commits.
    Refs,
    /// The commits of a range.
    Log,
    /// The entries of one directory at a commit.
    Files,
    /// The bytes of one file at a commit.
    Content,
    /// The changed paths of a range, or the diff of one path.
    Diff,
    /// The state of the working tree of a repository that has one.
    Status,
}

impl Word {
    /// Every word, in the order of the set.
    pub const ALL: [Self; 6] = [
        Self::Refs,
        Self::Log,
        Self::Files,
        Self::Content,
        Self::Diff,
        Self::Status,
    ];

    /// The key of the command: `version-control.<word>`.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Refs => "version-control.refs",
            Self::Log => "version-control.log",
            Self::Files => "version-control.files",
            Self::Content => "version-control.content",
            Self::Diff => "version-control.diff",
            Self::Status => "version-control.status",
        }
    }

    /// Whether an AI seat may ask the word. `status` shows a working tree that can hold files nobody committed: never to an AI seat.
    #[must_use]
    pub fn ai_may_ask(self) -> bool {
        !matches!(self, Self::Status)
    }
}

/// Which limit a refused value was for.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bound {
    /// Entries of `refs`.
    Refs,
    /// Entries of `log`.
    Log,
    /// Entries of `files`.
    Files,
    /// Entries of `status`.
    Status,
    /// Bytes of `content`.
    ContentBytes,
    /// Bytes of one `diff`.
    DiffBytes,
    /// Lines of one `diff`.
    DiffLines,
    /// Seconds a command may take.
    Seconds,
}

/// A configured limit that is 0 or above its compiled ceiling: the service does not start with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeilingRefusal {
    /// The limit.
    pub bound: Bound,
    /// The compiled ceiling it was above.
    pub ceiling: u32,
}

/// The limits of the answers, as numbers. Made by [`Ceilings::compiled`] (the ceilings themselves) and lowered with the `with_*`
/// methods; there is no way to make a value above a ceiling.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ceilings {
    refs: u32,
    log: u32,
    files: u32,
    status: u32,
    content_bytes: u32,
    diff_bytes: u32,
    diff_lines: u32,
    seconds: u32,
}

macro_rules! lowering {
    ($($field:ident, $with:ident, $bound:ident, $top:ident;)*) => {
        $(
            #[doc = concat!("The limit `", stringify!($field), "`.")]
            #[must_use]
            pub fn $field(&self) -> u32 {
                self.$field
            }

            #[doc = concat!("Lowers `", stringify!($field), "` to `n` (1 to its compiled ceiling).")]
            ///
            /// # Errors
            /// [`CeilingRefusal`] for 0 or a value above the compiled ceiling.
            pub fn $with(mut self, n: u32) -> Result<Self, CeilingRefusal> {
                if n == 0 || n > Self::$top {
                    return Err(CeilingRefusal { bound: Bound::$bound, ceiling: Self::$top });
                }
                self.$field = n;
                Ok(self)
            }
        )*
    };
}

impl Ceilings {
    /// The ceiling of the entries of `refs`.
    pub const REFS: u32 = 10_000;
    /// The ceiling of the entries of `log` (the one of [`crate::Limit`]).
    pub const LOG: u32 = crate::Limit::CEILING;
    /// The ceiling of the entries of `files`.
    pub const FILES: u32 = 10_000;
    /// The ceiling of the entries of `status`.
    pub const STATUS: u32 = 10_000;
    /// The ceiling of the bytes of `content`: 1 MiB.
    pub const CONTENT_BYTES: u32 = 1_048_576;
    /// The ceiling of the bytes of one `diff`: 1 MiB.
    pub const DIFF_BYTES: u32 = 1_048_576;
    /// The ceiling of the lines of one `diff`.
    pub const DIFF_LINES: u32 = 20_000;
    /// The ceiling of the seconds one command may take.
    pub const SECONDS: u32 = 30;

    /// The limits at their ceilings.
    #[must_use]
    pub fn compiled() -> Self {
        Self {
            refs: Self::REFS,
            log: Self::LOG,
            files: Self::FILES,
            status: Self::STATUS,
            content_bytes: Self::CONTENT_BYTES,
            diff_bytes: Self::DIFF_BYTES,
            diff_lines: Self::DIFF_LINES,
            seconds: Self::SECONDS,
        }
    }

    lowering! {
        refs, with_refs, Refs, REFS;
        log, with_log, Log, LOG;
        files, with_files, Files, FILES;
        status, with_status, Status, STATUS;
        content_bytes, with_content_bytes, ContentBytes, CONTENT_BYTES;
        diff_bytes, with_diff_bytes, DiffBytes, DIFF_BYTES;
        diff_lines, with_diff_lines, DiffLines, DIFF_LINES;
        seconds, with_seconds, Seconds, SECONDS;
    }
}

/// The entries of a list, all of them, if there are at most `limit`.
///
/// # Errors
/// [`GitRefusal::TooMany`] when there are more: never a cut list.
pub fn bounded<T>(entries: impl IntoIterator<Item = T>, limit: u32) -> Result<Vec<T>, GitRefusal> {
    let mut kept = Vec::new();
    for entry in entries {
        if u32::try_from(kept.len()).map_or(true, |n| n >= limit) {
            return Err(GitRefusal::TooMany { limit });
        }
        kept.push(entry);
    }
    Ok(kept)
}

/// How much of a blob of `size` bytes is answered under the ceiling `ceiling`: the bytes taken and whether the rest was left out.
/// The answer always carries the real `size` and the flag, so a cut blob is never taken for a whole one.
#[must_use]
pub fn window(size: u64, ceiling: u32) -> (u32, bool) {
    match u32::try_from(size) {
        Ok(whole) if whole <= ceiling => (whole, false),
        _ => (ceiling, true),
    }
}
