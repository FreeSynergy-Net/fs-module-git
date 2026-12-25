//! The status of a working tree: the paths that differ, by class; never content, never an ignored file, never a cut list.
//!
//! Intended mutants: an ignored file that is listed (`an_ignored_file_is_not_listed`); a bare repository that answers a status
//! (`a_bare_repository_has_no_status`); a list cut at the limit (`too_many_is_never_a_cut_list`).

mod support;

use fs_git_service::LocalRepository;
use fs_module_git::{GitRefusal, Limit, StatusClass, VersionControlRead};
use support::{git, line, repo_path};

fn open(dir: &std::path::Path) -> LocalRepository {
    LocalRepository::open(&repo_path(dir)).expect("opens")
}

fn shown(status: &fs_module_git::Status) -> Vec<(String, StatusClass)> {
    status
        .entries
        .iter()
        .map(|e| {
            (
                String::from_utf8_lossy(e.path.as_bytes()).into_owned(),
                e.class,
            )
        })
        .collect()
}

#[test]
fn a_clean_tree_has_no_entries() {
    let l = line();
    let status = open(l.dir.path()).status(Limit::new(10).unwrap()).unwrap();
    assert_eq!(status.head, Some(l.tip.clone()));
    assert_eq!(shown(&status), []);
}

#[test]
fn modified_deleted_untracked_and_staged_are_told() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("a.txt"), "changed\n").unwrap();
    std::fs::remove_file(p.join("b.txt")).unwrap();
    std::fs::write(p.join("new.txt"), "n\n").unwrap();
    std::fs::write(p.join("staged.txt"), "s\n").unwrap();
    git(p, &["add", "staged.txt"]);
    let status = open(p).status(Limit::new(20).unwrap()).unwrap();
    assert_eq!(
        shown(&status),
        [
            ("a.txt".to_owned(), StatusClass::Modified),
            ("b.txt".to_owned(), StatusClass::Deleted),
            ("new.txt".to_owned(), StatusClass::Untracked),
            ("staged.txt".to_owned(), StatusClass::Staged),
        ]
    );
}

#[test]
fn an_ignored_file_is_not_listed() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join(".gitignore"), "*.log\n").unwrap();
    std::fs::write(p.join("debug.log"), "secret\n").unwrap();
    let status = open(p).status(Limit::new(20).unwrap()).unwrap();
    let names: Vec<String> = shown(&status).into_iter().map(|(n, _)| n).collect();
    assert!(names.contains(&".gitignore".to_owned()), "{names:?}");
    assert!(!names.contains(&"debug.log".to_owned()), "{names:?}");
}

#[test]
fn too_many_is_never_a_cut_list() {
    let l = line();
    let p = l.dir.path();
    for n in 0..5 {
        std::fs::write(p.join(format!("u{n}.txt")), "u\n").unwrap();
    }
    assert_eq!(
        open(p).status(Limit::new(3).unwrap()),
        Err(GitRefusal::TooMany { limit: 3 })
    );
}

#[test]
fn a_bare_repository_has_no_status() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "--bare", "-b", "main"]);
    assert_eq!(
        open(dir.path()).status(Limit::new(10).unwrap()),
        Err(GitRefusal::NoWorktree)
    );
}
