//! The program itself: git's `get` for github.com gets the token, nothing else does, and the token is on no other stream.
//!
//! Intended mutants: the host check removed (`another_host_gets_nothing`); the token written to standard error.

use std::io::Write;
use std::process::{Command, Stdio};

const SECRET: &str = "faketoken0123456789";

fn run(args: &[&str], stdin: &str, lease: Option<&str>) -> (i32, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fs-git-credential-helper"));
    command
        .args(args)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(lease) = lease {
        command.env("FS_GIT_LEASE", lease);
    }
    command.env("FS_GIT_ORGANISATIONS", "FreeSynergy-Net");
    let mut child = command.spawn().expect("the program starts");
    // `store` and `erase` (and an unknown command) end without reading: the program may be gone before the write, that is no failure.
    let written = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes());
    if let Err(error) = written {
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::BrokenPipe,
            "write: {error}"
        );
    }
    let out = child.wait_with_output().expect("wait");
    (
        out.status.code().expect("a code"),
        String::from_utf8(out.stdout).expect("utf8"),
        String::from_utf8(out.stderr).expect("utf8"),
    )
}

#[test]
fn github_com_gets_the_token_on_standard_output_only() {
    let (code, out, err) = run(
        &["get"],
        "protocol=https\nhost=github.com\npath=FreeSynergy-Net/rows.git\n\n",
        Some(SECRET),
    );
    assert_eq!(code, 0);
    assert_eq!(out, format!("username=x-access-token\npassword={SECRET}\n"));
    assert!(!err.contains(SECRET), "the token is on standard error");
}

#[test]
fn another_host_gets_nothing() {
    for request in [
        "protocol=https\nhost=evil.example\npath=FreeSynergy-Net/rows.git\n\n",
        "protocol=https\nhost=github.com\npath=someone/else.git\n\n",
        "protocol=https\nhost=github.com\n\n",
        "protocol=http\nhost=github.com\npath=FreeSynergy-Net/rows.git\n\n",
        "host=github.com\n\n",
    ] {
        let (code, out, err) = run(&["get"], request, Some(SECRET));
        assert_eq!(
            (code, out.is_empty(), err.contains(SECRET)),
            (1, true, false),
            "{request:?}"
        );
    }
}

#[test]
fn store_and_erase_do_nothing_and_no_lease_is_no_answer() {
    for command in ["store", "erase"] {
        let (code, out, err) = run(
            &[command],
            "protocol=https\nhost=github.com\npath=FreeSynergy-Net/rows.git\nusername=x\npassword=y\n\n",
            Some(SECRET),
        );
        assert_eq!(
            (code, out.is_empty(), err.is_empty()),
            (0, true, true),
            "{command}"
        );
    }
    let (code, out, _) = run(
        &["get"],
        "protocol=https\nhost=github.com\npath=FreeSynergy-Net/rows.git\n\n",
        None,
    );
    assert_eq!((code, out.is_empty()), (1, true));
    let (code, ..) = run(&[], "", Some(SECRET));
    assert_eq!(code, 1);
}
