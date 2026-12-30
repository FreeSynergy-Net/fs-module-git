//! The pure answer: the checks of the request and the one answer text. Only `get`, only `https`, only `github.com`.
//!
//! Pattern: Specification over a request (a pure predicate) and a Builder of the one answer.

/// The environment variable the caller sets in the child it starts (the act kind of `fs-git-host-local`): a TICKET, an opaque BEARER
/// capability (whoever holds it can redeem it, so it is as sensitive as the credential for its lifetime): the door binds it to one repository,
/// one redeem and a short expiry, and turns it into the credential. The caller never holds the secret.
pub const TICKET_VARIABLE: &str = "FS_GIT_TICKET";
/// The environment variable that lists the organisations whose repositories get the token (a comma list; not a secret).
pub const ORGANISATIONS_VARIABLE: &str = "FS_GIT_ORGANISATIONS";
/// The only host that gets the token.
pub const HOST: &str = "github.com";
/// The user name GitHub accepts with a token.
pub const USER: &str = "x-access-token";
/// The most bytes of a request read (git writes a few short lines).
pub const MAX_REQUEST_BYTES: u64 = 4096;
/// The most lines of a request.
const MAX_LINES: usize = 32;
/// The longest token.
const MAX_TOKEN_BYTES: usize = 256;

/// A ticket or credential part of letters, digits, `_` and `-`, at most 256 bytes.
fn plain_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= MAX_TOKEN_BYTES
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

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
    username: String,
    password: String,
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
fn for_github(request: &str, organisations: &str) -> Option<Request> {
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

/// What to write to standard output for `command` and `request` with this `ticket`, or `None` for no answer. Only `get` answers, and only
/// for a repository path of one of the `organisations` (the caller asks git to send the path: `credential.useHttpPath`). The credential
/// comes from `redeem`, the one call to the vault with the ticket and the checked request; this function never sees a secret before that.
#[must_use]
pub fn answer<F>(
    command: &str,
    request: &str,
    organisations: &str,
    ticket: Option<&str>,
    redeem: F,
) -> Option<String>
where
    F: FnOnce(&str, &Request) -> Option<Credential>,
{
    if command != "get" {
        return None;
    }
    let checked = for_github(request, organisations)?;
    let ticket = ticket.filter(|t| plain_token(t))?;
    let credential = redeem(ticket, &checked)?;
    if !plain_token(&credential.username) || !plain_token(&credential.password) {
        return None;
    }
    Some(format!(
        "username={}\npassword={}\n",
        credential.username, credential.password
    ))
}

#[cfg(test)]
mod tests {
    use super::{Credential, Request, answer as answer_with};

    /// The vault of the rows: it answers every ticket and request with one fixed credential.
    #[allow(clippy::unnecessary_wraps)]
    fn vault(_: &str, _: &Request) -> Option<Credential> {
        Some(Credential::new("x-access-token", "tok_en-1"))
    }

    fn answer(
        command: &str,
        request: &str,
        ticket: Option<&str>,
        organisations: &str,
    ) -> Option<String> {
        answer_with(command, request, organisations, ticket, vault)
    }

    const GET: &str = "protocol=https\nhost=github.com\npath=FreeSynergy-Net/rows.git\n\n";
    const ORGS: &str = "FreeSynergy-Net,Other-Org";

    #[test]
    fn only_get_for_https_github_com_and_a_listed_organisation_with_a_plain_token_answers() {
        assert_eq!(
            answer("get", GET, Some("tok_en-1"), ORGS).as_deref(),
            Some("username=x-access-token\npassword=tok_en-1\n")
        );
        assert_eq!(
            answer(
                "get",
                "protocol=https\nhost=github.com\npath=Other-Org/a.git\nusername=x\n\nignored",
                Some("t"),
                ORGS
            )
            .as_deref(),
            Some("username=x-access-token\npassword=tok_en-1\n")
        );
        // git may write the lines with a carriage return: harmless, the value is read without it
        assert!(
            answer(
                "get",
                "protocol=https\r\nhost=github.com\r\npath=FreeSynergy-Net/rows.git\r\n\r\n",
                Some("t"),
                ORGS
            )
            .is_some()
        );
    }

    #[test]
    fn a_request_for_another_command_host_or_protocol_has_no_answer() {
        let other = "protocol=https\nhost=github.com\npath=someone/else.git\n\n";
        for (command, request, lease, orgs) in [
            ("store", GET, Some("t"), ORGS),
            ("erase", GET, Some("t"), ORGS),
            (
                "get",
                "protocol=http\nhost=github.com\npath=FreeSynergy-Net/rows.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=evil.example\npath=FreeSynergy-Net/rows.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com.evil.example\npath=FreeSynergy-Net/rows.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=GitHub.com\npath=FreeSynergy-Net/rows.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\nhost=evil.example\npath=FreeSynergy-Net/rows.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\nnonsense\n\n",
                Some("t"),
                ORGS,
            ),
            ("get", "host=github.com\n\n", Some("t"), ORGS),
            ("get", "", Some("t"), ORGS),
            (
                "get",
                "protocol=https\nhost=github.com\n\n",
                Some("t"),
                ORGS,
            ),
            ("get", other, Some("t"), ORGS),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net-evil/rows.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net\n\n",
                Some("t"),
                ORGS,
            ),
        ] {
            assert_eq!(
                answer(command, request, lease, orgs),
                None,
                "{command} {request:?} {lease:?} {orgs:?}"
            );
        }
    }

    #[test]
    fn a_path_organisation_or_token_that_is_not_plain_has_no_answer() {
        for (command, request, lease, orgs) in [
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net/\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net/../other/x.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net/./x.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net/%2e%2e/other/x.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net/a%2Fb.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net//x.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=FreeSynergy-Net/a\\b.git\n\n",
                Some("t"),
                ORGS,
            ),
            (
                "get",
                "protocol=https\nhost=github.com\npath=./FreeSynergy-Net/x.git\n\n",
                Some("t"),
                ORGS,
            ),
            ("get", GET, Some("t"), ""),
            ("get", GET, Some("t"), ",,"),
            ("get", GET, None, ORGS),
            ("get", GET, Some(""), ORGS),
            ("get", GET, Some("a b"), ORGS),
            ("get", GET, Some("a\nusername=evil"), ORGS),
            ("get", GET, Some(&"a".repeat(257)), ORGS),
        ] {
            assert_eq!(
                answer(command, request, lease, orgs),
                None,
                "{command} {request:?} {lease:?} {orgs:?}"
            );
        }
    }

    #[test]
    fn a_request_over_32_lines_is_refused() {
        let long = format!(
            "protocol=https\nhost=github.com\npath=FreeSynergy-Net/rows.git\n{}\n",
            "x=y\n".repeat(40)
        );
        assert_eq!(answer("get", &long, Some("t"), ORGS), None);
    }
}
