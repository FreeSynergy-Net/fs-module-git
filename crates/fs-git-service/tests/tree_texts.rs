//! A whole tree of text files from one commit, and the change between two trees: the index writer reads the deployed index and commits the
//! difference. Real repositories.
//!
//! Intended mutants: a tree read that stops at the first folder; a file over its ceiling that is cut instead of refused; a deployed file
//! outside the generated set that is removed.

mod support;

use std::collections::BTreeMap;

use fs_git_service::LocalRepository;
use fs_module_git::{TreeLimits, TreeReadRefusal, change_between, read_tree_texts};
use support::{commit, git, init, repo_path};

fn limits() -> TreeLimits {
    TreeLimits {
        max_files: 100,
        max_file_bytes: 1024,
        max_total_bytes: 10_000,
    }
}

fn tree_of(files: &[(&str, &str)]) -> (tempfile::TempDir, fs_module_git::CommitId) {
    let dir = tempfile::tempdir().expect("a folder");
    init(dir.path());
    for (path, text) in files {
        let full = dir.path().join(path);
        std::fs::create_dir_all(full.parent().expect("parent")).expect("mkdir");
        std::fs::write(full, text).expect("write");
    }
    let id = commit(dir.path(), "2026-01-01T00:00:00Z", "tree");
    (dir, id)
}

#[test]
fn every_file_of_every_folder_comes_with_its_text() {
    let (dir, at) = tree_of(&[
        ("config.json", "{}\n"),
        ("1/a", "one\n"),
        ("ab/cd/abcd", "deep\n"),
    ]);
    let repo = LocalRepository::open(&repo_path(dir.path())).expect("opens");
    let got = read_tree_texts(&repo, &at, None, &limits()).expect("read");
    let want: BTreeMap<String, String> = [
        ("config.json", "{}\n"),
        ("1/a", "one\n"),
        ("ab/cd/abcd", "deep\n"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    assert_eq!(got, want);
}

#[test]
fn a_tree_over_its_limits_or_with_a_link_or_a_binary_file_is_refused_never_cut() {
    let (dir, at) = tree_of(&[("a", "x"), ("b", "y"), ("c", "z")]);
    let repo = LocalRepository::open(&repo_path(dir.path())).expect("opens");
    let few = TreeLimits {
        max_files: 2,
        ..limits()
    };
    assert_eq!(
        read_tree_texts(&repo, &at, None, &few),
        Err(TreeReadRefusal::TooLarge)
    );
    let small = TreeLimits {
        max_file_bytes: 1,
        ..limits()
    };
    let (dir2, at2) = tree_of(&[("big", "0123456789")]);
    let repo2 = LocalRepository::open(&repo_path(dir2.path())).expect("opens");
    assert_eq!(
        read_tree_texts(&repo2, &at2, None, &small),
        Err(TreeReadRefusal::TooLarge)
    );
    let (dir3, _) = tree_of(&[("a", "x")]);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("a", dir3.path().join("link")).expect("link");
        let at3 = commit(dir3.path(), "2026-01-02T00:00:00Z", "link");
        let repo3 = LocalRepository::open(&repo_path(dir3.path())).expect("opens");
        assert_eq!(
            read_tree_texts(&repo3, &at3, None, &limits()),
            Err(TreeReadRefusal::NotPlainText)
        );
    }
    std::fs::write(dir3.path().join("bin"), [0xff_u8, 0xfe, 0x00]).expect("binary");
    git(
        dir3.path(),
        &["rm", "-q", "--cached", "-f", "--ignore-unmatch", "link"],
    );
    let at4 = commit(dir3.path(), "2026-01-03T00:00:00Z", "binary");
    let repo4 = LocalRepository::open(&repo_path(dir3.path())).expect("opens");
    assert!(read_tree_texts(&repo4, &at4, None, &limits()).is_err());
}

fn map(files: &[(&str, &str)]) -> BTreeMap<String, String> {
    files
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn the_change_writes_what_is_new_or_differs_and_removes_only_generated_files() {
    let deployed = map(&[
        ("README.md", "readme"),
        ("1/a", "old"),
        ("1/gone", "x"),
        ("2/same", "s"),
    ]);
    let wanted = map(&[("1/a", "new"), ("2/same", "s"), ("3/new", "n")]);
    let generated = |path: &str| path != "README.md";
    let change = change_between(&wanted, &deployed, &generated)
        .expect("valid")
        .expect("a change");
    let written: Vec<&[u8]> = change.files().iter().map(|(p, _)| p.as_bytes()).collect();
    assert_eq!(written, [b"1/a".as_slice(), b"3/new".as_slice()]);
    let removed: Vec<&[u8]> = change
        .removes()
        .iter()
        .map(fs_module_git::TreePath::as_bytes)
        .collect();
    assert_eq!(removed, [b"1/gone".as_slice()], "the readme stays");
    // nothing differs: no change
    assert_eq!(change_between(&deployed, &deployed, &generated), Ok(None));
}
