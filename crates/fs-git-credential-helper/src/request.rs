//! The checked request of git's credential protocol and the credential the vault gave: the shape `answer` works on.
//!
//! Pattern: Specification over a request (a pure predicate) and Value objects.

use crate::answer::{HOST, MAX_LINES};

/// The checked request: `https`, exactly `github.com`, a path of a listed organisation. What the vault is asked is exactly these three.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// `https`.
    pub protocol: String,
    /// `github.com`.
    pub host: String,
    /// `<organisation>/<name>.git`.
    pub path: String,
}

/// What the vault gave for a ticket: the two lines git reads. `Debug` never shows the password.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential {
    pub(crate) username: String,
    pub(crate) password: String,
}

impl Credential {
    /// A credential of plain parts.
    #[must_use]
    pub fn new(username: &str, password: &str) -> Self {
        Self {
            username: username.to_owned(),
            password: password.to_owned(),
        }
    }
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credential")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The request when it names `https`, exactly `github.com` and a path of a listed organisation. The request ends at the first empty line; more
/// than 32 lines, a line without `=`, or a repeated `protocol` or `host` refuses it.
pub(crate) fn for_github(request: &str, organisations: &str) -> Option<Request> {
    let (mut protocol, mut host, mut path) = (None, None, None);
    for (n, line) in request.lines().enumerate() {
        if line.is_empty() {
            break;
        }
        let (key, value) = line.split_once('=')?;
        if n >= MAX_LINES {
            return None;
        }
        let slot = match key {
            "protocol" => &mut protocol,
            "host" => &mut host,
            "path" => &mut path,
            _ => continue,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    let path = path.filter(|p| in_organisation(p, organisations))?;
    (protocol == Some("https") && host == Some(HOST)).then(|| Request {
        protocol: "https".to_owned(),
        host: HOST.to_owned(),
        path: path.to_owned(),
    })
}

/// The path of the repository (`<organisation>/<name>.git`) starts with one of the listed organisations, exactly, and holds nothing a
/// client could turn into another path: no `%` (an encoded dot or slash), no `\\`, no empty segment and no `.` or `..` segment.
fn in_organisation(path: &str, organisations: &str) -> bool {
    if path.contains(['%', '\\'])
        || path
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return false;
    }
    path.split_once('/').is_some_and(|(first, _)| {
        organisations
            .split(',')
            .any(|o| !o.is_empty() && o == first)
    })
}
