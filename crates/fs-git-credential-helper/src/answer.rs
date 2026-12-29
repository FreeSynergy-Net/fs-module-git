//! The pure answer: the checks of the request and the one answer text. Only `get`, only `https`, only `github.com`.
//!
//! Pattern: Specification over a request (a pure predicate) and a Builder of the one answer.

/// The environment variable the caller sets in the child it starts (the act kind of `fs-git-host-local`).
pub const LEASE_VARIABLE: &str = "FS_GIT_LEASE";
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

/// `true` when the request names `https` and exactly `github.com`. The request ends at the first empty line; more than 32 lines, a line
/// without `=`, or a repeated `protocol` or `host` refuses it.
fn for_github(request: &str) -> bool {
    let (mut protocol, mut host) = (None, None);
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
            _ => continue,
        };
        if slot.replace(value).is_some() {
            return false;
        }
    }
    protocol == Some("https") && host == Some(HOST)
}

/// What to write to standard output for `command` and `request` with this `lease`, or `None` for no answer. Only `get` answers.
#[must_use]
pub fn answer(command: &str, request: &str, lease: Option<&str>) -> Option<String> {
    if command != "get" || !for_github(request) {
        return None;
    }
    let token = lease.filter(|t| plain_token(t))?;
    Some(format!("username={USER}\npassword={token}\n"))
}

#[cfg(test)]
mod tests {
    use super::answer;

    const GET: &str = "protocol=https\nhost=github.com\n\n";

    #[test]
    fn only_get_for_https_github_com_with_a_plain_token_answers() {
        assert_eq!(
            answer("get", GET, Some("tok_en-1")).as_deref(),
            Some("username=x-access-token\npassword=tok_en-1\n")
        );
        assert_eq!(
            answer(
                "get",
                "protocol=https\nhost=github.com\npath=a/b\nusername=x\n\nignored",
                Some("t")
            )
            .as_deref(),
            Some("username=x-access-token\npassword=t\n")
        );
    }

    #[test]
    fn everything_else_has_no_answer() {
        for (command, request, lease) in [
            ("store", GET, Some("t")),
            ("erase", GET, Some("t")),
            ("get", "protocol=http\nhost=github.com\n\n", Some("t")),
            ("get", "protocol=https\nhost=evil.example\n\n", Some("t")),
            (
                "get",
                "protocol=https\nhost=github.com.evil.example\n\n",
                Some("t"),
            ),
            ("get", "protocol=https\nhost=GitHub.com\n\n", Some("t")),
            (
                "get",
                "protocol=https\nhost=github.com\nhost=evil.example\n\n",
                Some("t"),
            ),
            (
                "get",
                "protocol=https\nhost=github.com\nnonsense\n\n",
                Some("t"),
            ),
            ("get", "host=github.com\n\n", Some("t")),
            ("get", "", Some("t")),
            ("get", GET, None),
            ("get", GET, Some("")),
            ("get", GET, Some("a b")),
            ("get", GET, Some("a\nusername=evil")),
            ("get", GET, Some(&"a".repeat(257))),
        ] {
            assert_eq!(
                answer(command, request, lease),
                None,
                "{command} {request:?} {lease:?}"
            );
        }
    }

    #[test]
    fn a_request_over_32_lines_is_refused() {
        let long = format!("protocol=https\nhost=github.com\n{}\n", "x=y\n".repeat(40));
        assert_eq!(answer("get", &long, Some("t")), None);
    }
}
