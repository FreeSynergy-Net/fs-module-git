//! The status never enters a nested repository or a link, and a plain registered path opens on every platform.
//!
//! Guards against (no mutant run yet): a status that lists the files of a nested repository (`status_does_not_enter_a_nested_repository`); one that follows
//! a link out of the folder (`status_does_not_follow_a_link`, Unix); a containment check that refuses a plain registered path
//! (`a_plain_registered_path_opens_and_reads`, the row that runs on Windows too).

mod support;

use fs_git_service::LocalRepository;
use fs_module_git::{Limit, VersionControlRead};
use support::{init, line, repo_path};

fn names(status: &fs_module_git::Status) -> Vec<String> {
    status
        .entries
        .iter()
        .map(|e| String::from_utf8_lossy(e.path.as_bytes()).into_owned())
        .collect()
}

#[test]
fn status_does_not_enter_a_nested_repository() {
    let l = line();
    let p = l.dir.path();
    let inner = p.join("inner");
    std::fs::create_dir(&inner).unwrap();
    init(&inner);
    std::fs::write(inner.join("secret.txt"), "inside\n").unwrap();
    std::fs::write(inner.join(".netrc"), "machine x\n").unwrap();
    let repo = LocalRepository::open(&repo_path(p)).unwrap();
    let status = repo.status(Limit::new(20).unwrap()).unwrap();
    let all = names(&status);
    assert!(
        all.iter().all(|n| !n.starts_with("inner/")),
        "nothing below the nested repository: {all:?}"
    );
}

#[cfg(unix)]
#[test]
fn status_does_not_follow_a_link() {
    let l = line();
    let p = l.dir.path();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("far.txt"), "far\n").unwrap();
    std::os::unix::fs::symlink(outside.path(), p.join("way")).unwrap();
    let repo = LocalRepository::open(&repo_path(p)).unwrap();
    let all = names(&repo.status(Limit::new(20).unwrap()).unwrap());
    assert!(
        all.iter()
            .all(|n| !n.starts_with("way/") && !n.contains("far.txt")),
        "a link is not walked: {all:?}"
    );
}

#[test]
fn a_plain_registered_path_opens_and_reads() {
    let l = line();
    let repo = LocalRepository::open(&repo_path(l.dir.path())).unwrap();
    let status = repo.status(Limit::new(5).unwrap()).unwrap();
    assert_eq!(status.head, Some(l.tip.clone()));
}
