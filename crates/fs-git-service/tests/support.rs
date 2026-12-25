//! A fixture repository made with the git program (tests only: the reading core never starts it), with fixed identities and dates, so
//! the ids are the same on every run.

#![allow(dead_code, clippy::must_use_candidate, clippy::missing_panics_doc)]

use std::path::Path;
use std::process::Command;

use fs_module_git::{CommitId, RepoPath};

/// Run git in `dir` with an isolated environment; returns what it printed.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Ada Author")
        .env("GIT_AUTHOR_EMAIL", "ada@example.org")
        .env("GIT_COMMITTER_NAME", "Bo Committer")
        .env("GIT_COMMITTER_EMAIL", "bo@example.org")
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("text")
        .trim()
        .to_owned()
}

/// A repository with the line `root <- middle <- tip` and three files; `main` is the tip.
pub struct Line {
    pub dir: tempfile::TempDir,
    pub root: CommitId,
    pub middle: CommitId,
    pub tip: CommitId,
}

pub fn commit(dir: &Path, date: &str, message: &str) -> CommitId {
    git(dir, &["add", "-A"]);
    let status = Command::new("git")
        .args(["commit", "-q", "--allow-empty", "-m", message])
        .current_dir(dir)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Ada Author")
        .env("GIT_AUTHOR_EMAIL", "ada@example.org")
        .env("GIT_COMMITTER_NAME", "Bo Committer")
        .env("GIT_COMMITTER_EMAIL", "bo@example.org")
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .status()
        .expect("git runs");
    assert!(status.success());
    CommitId::new(&git(dir, &["rev-parse", "HEAD"])).expect("a commit id")
}

pub fn init(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
}

pub fn line() -> Line {
    let dir = tempfile::tempdir().expect("a folder");
    let p = dir.path();
    init(p);
    std::fs::write(p.join("a.txt"), "one\n").unwrap();
    let root = commit(p, "2026-01-01T00:00:00Z", "root");
    std::fs::write(p.join("b.txt"), "two\n").unwrap();
    let middle = commit(p, "2026-01-02T00:00:00Z", "middle");
    std::fs::write(p.join("c.txt"), "three\n").unwrap();
    let tip = commit(p, "2026-01-03T00:00:00Z", "tip");
    Line {
        dir,
        root,
        middle,
        tip,
    }
}

pub fn repo_path(dir: &Path) -> RepoPath {
    let real = dir.canonicalize().expect("a real folder");
    // Windows canonical paths carry the `\\?\` device prefix, which a registered path never has (the module refuses device forms)
    let text = real.to_string_lossy();
    let plain = text.strip_prefix(r"\\?\").unwrap_or(&text);
    RepoPath::new(Path::new(plain)).expect("an absolute path")
}
