//! The pure answer: the checks of the request and the one answer text. Only `get`, only `https`, only `github.com`.
//!
//! Pattern: Specification over a request (a pure predicate) and a Builder of the one answer.

/// The environment variable the caller sets in the child it starts (the act kind of `fs-git-host-local`).
pub const LEASE_VARIABLE: &str = "FS_GIT_LEASE";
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

/// A token of letters, digits, `_` and `-`, at most 256 bytes.
fn plain_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= MAX_TOKEN_BYTES
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// `true` when the request names `https`, exactly `github.com` and a path of a listed organisation. The request ends at the first empty line; more than 32 lines, a line
/// without `=`, or a repeated `protocol` or `host` refuses it.
fn for_github(request: &str, organisations: &str) -> bool {
    let (mut protocol, mut host, mut path) = (None, None, None);
    for (n, line) in request.lines().enumerate() {
        if line.is_empty() {
            break;
        }
        let Some((key, value)) = line.split_once('=') else {
            return false;
        };
        if n >= MAX_LINES {
            return false;
        }
        let slot = match key {
            "protocol" => &mut protocol,
            "host" => &mut host,
            "path" => &mut path,
            _ => continue,
        };
        if slot.replace(value).is_some() {
            return false;
        }
    }
    protocol == Some("https")
        && host == Some(HOST)
        && path.is_some_and(|p| in_organisation(p, organisations))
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

/// What to write to standard output for `command` and `request` with this `lease`, or `None` for no answer. Only `get` answers, and only
/// for a repository path of one of the `organisations` (the caller asks git to send the path: `credential.useHttpPath`).
#[must_use]
pub fn answer(
    command: &str,
    request: &str,
    lease: Option<&str>,
    organisations: &str,
) -> Option<String> {
    if command != "get" || !for_github(request, organisations) {
        return None;
    }
    let token = lease.filter(|t| plain_token(t))?;
    Some(format!("username={USER}\npassword={token}\n"))
}

#[cfg(test)]
mod tests {
    use super::answer;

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
            Some("username=x-access-token\npassword=t\n")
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
