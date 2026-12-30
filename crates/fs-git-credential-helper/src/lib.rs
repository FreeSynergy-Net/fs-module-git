//! The answer of the credential helper: pure functions over the command git gives, the request lines it writes and the ticket the caller put
//! into the environment. Only `get`, only `https` and exactly the host `github.com`; anything else gets no answer at all, never an error text.
//! The helper holds a TICKET, never a secret of its own: the credential comes from the vault with that ticket, and goes to standard output of the
//! one `get` that is allowed (never an argument, a file or a message).
//!
//! Pattern: Specification over a request (a pure predicate) and a Builder of the one answer.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod answer;
mod request;

pub use answer::{HOST, MAX_REQUEST_BYTES, ORGANISATIONS_VARIABLE, TICKET_VARIABLE, USER, answer};
pub use request::{Credential, Request};
