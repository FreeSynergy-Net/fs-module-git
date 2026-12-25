//! What a registered folder must not be able to do or show: the hidden set never listed or counted in a range, and a folder whose git
//! folders lie outside it never read.
//!
//! Intended mutants: a range that lists or counts `.netrc` or `.git-credentials` (also as the source of a rename); a linked worktree or a
//! `.git` file that points outside the registered folder and still opens.

mod support;

use fs_git_service::LocalRepository;
use fs_module_git::{Change, CommitRange, GitRead, GitRefusal, Limit};
use support::{commit, git, init, line, repo_path};

#[test]
fn a_range_never_lists_or_counts_the_hidden_set_not_even_as_a_rename_source() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join(".netrc"), "machine x\n").unwrap();
    std::fs::write(p.join(".git-credentials"), "https://u:p@h\n").unwrap();
    let before = commit(p, "2026-01-04T00:00:00Z", "secrets");
    std::fs::remove_file(p.join(".git-credentials")).unwrap();
    std::fs::create_dir(p.join("sub")).unwrap();
    std::fs::write(p.join("sub/.netrc"), "machine x\n").unwrap();
    std::fs::write(p.join("shown.txt"), "shown\n").unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "more");
    let repo = LocalRepository::open(&repo_path(p)).unwrap();
    let all = repo
        .changed_paths(
            &CommitRange::new(Some(l.tip.clone()), head.clone()),
            Limit::new(1).unwrap(),
        )
        .unwrap();
    let names: Vec<&[u8]> = all.iter().map(|c| c.path.as_bytes()).collect();
    assert_eq!(names, vec![b"shown.txt".as_slice()]);
    assert_eq!(all[0].change, Change::Added);
    let step = repo
        .changed_paths(
            &CommitRange::new(Some(before), head),
            Limit::new(1).unwrap(),
        )
        .unwrap();
    assert_eq!(step.len(), 1, "the hidden move is not a rename source");
}

#[test]
fn a_linked_worktree_is_refused_because_its_git_folders_are_outside() {
    let l = line();
    let outside = tempfile::tempdir().unwrap();
    let linked = outside.path().join("linked");
    git(
        l.dir.path(),
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "other",
        ],
    );
    assert_eq!(
        LocalRepository::open(&repo_path(&linked)).err(),
        Some(GitRefusal::NotARepository)
    );
}

#[test]
fn a_git_file_that_points_outside_is_refused() {
    let real = line();
    let folder = tempfile::tempdir().unwrap();
    let git_dir = real.dir.path().join(".git");
    std::fs::write(
        folder.path().join(".git"),
        format!("gitdir: {}\n", git_dir.display()),
    )
    .unwrap();
    assert_eq!(
        LocalRepository::open(&repo_path(folder.path())).err(),
        Some(GitRefusal::NotARepository)
    );
}

#[test]
fn a_plain_repository_still_opens() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path());
    assert!(LocalRepository::open(&repo_path(dir.path())).is_ok());
}
