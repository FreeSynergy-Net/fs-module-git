//! The answer of the credential helper: pure functions over the command git gives, the request lines it writes and the lease the caller put
//! into the environment. Only `get`, only `https` and exactly the host `github.com`; anything else gets no answer at all, never an error text.
//! The token is never in an argument, a file or a message of this crate: it goes to standard output of the one `get` that is allowed.
//!
//! Pattern: Specification over a request (a pure predicate) and a Builder of the one answer.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod answer;

pub use answer::{HOST, LEASE_VARIABLE, MAX_REQUEST_BYTES, ORGANISATIONS_VARIABLE, USER, answer};
