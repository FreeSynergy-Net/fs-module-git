//! The diff of one path: unified text for a text file, only sizes for a binary one, never a cut diff.
//!
//! Intended mutants: a diff that is cut at its bound instead of refused (`a_diff_over_its_bounds_is_refused_never_cut`); a binary file
//! that shows text (`a_binary_file_has_sizes_only`); a hidden path that is diffed (`a_hidden_or_unknown_path_is_unknown`).

mod support;

use fs_git_service::LocalRepository;
use fs_module_git::{CommitRange, DiffBounds, DiffKind, GitRefusal, TreePath, VersionControlRead};
use support::{commit, line, repo_path};

const WIDE: DiffBounds = DiffBounds {
    bytes: 100_000,
    lines: 1_000,
};

fn open(dir: &std::path::Path) -> LocalRepository {
    LocalRepository::open(&repo_path(dir)).expect("opens")
}

fn path(text: &str) -> TreePath {
    TreePath::new(text.as_bytes()).unwrap()
}

#[test]
fn a_changed_text_file_gives_a_unified_diff() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("a.txt"), "one\ntwo\n").unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "edit");
    let d = open(p)
        .diff(
            &CommitRange::new(Some(l.tip.clone()), head.clone()),
            &path("a.txt"),
            WIDE,
        )
        .unwrap();
    assert_eq!(d.change, DiffKind::Modified);
    assert_eq!(
        (d.old_size, d.new_size, d.binary),
        (Some(4), Some(8), false)
    );
    assert_eq!(d.head, head);
    assert!(
        d.unified.starts_with("--- a/a.txt\n+++ b/a.txt\n"),
        "{}",
        d.unified
    );
    assert!(d.unified.contains("+two\n"), "{}", d.unified);
}

#[test]
fn added_deleted_and_unchanged_are_told() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("new.txt"), "n\n").unwrap();
    std::fs::remove_file(p.join("b.txt")).unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "mix");
    let repo = open(p);
    let range = CommitRange::new(Some(l.tip.clone()), head);
    let added = repo.diff(&range, &path("new.txt"), WIDE).unwrap();
    assert_eq!((added.change, added.old_size), (DiffKind::Added, None));
    assert!(added.unified.contains("+n\n"));
    let deleted = repo.diff(&range, &path("b.txt"), WIDE).unwrap();
    assert_eq!(
        (deleted.change, deleted.new_size),
        (DiffKind::Deleted, None)
    );
    assert!(deleted.unified.contains("-two\n"));
    let same = repo.diff(&range, &path("a.txt"), WIDE).unwrap();
    assert_eq!(same.change, DiffKind::Unchanged);
    assert_eq!(same.unified, "");
}

#[test]
fn no_base_diffs_against_nothing() {
    let l = line();
    let d = open(l.dir.path())
        .diff(&CommitRange::new(None, l.tip.clone()), &path("a.txt"), WIDE)
        .unwrap();
    assert_eq!(d.change, DiffKind::Added);
    assert!(d.base.is_none());
}

#[test]
fn a_binary_file_has_sizes_only() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("x.bin"), [0_u8, 1, 2]).unwrap();
    let first = commit(p, "2026-01-05T00:00:00Z", "bin");
    std::fs::write(p.join("x.bin"), [0_u8, 1, 2, 3, 4]).unwrap();
    let second = commit(p, "2026-01-06T00:00:00Z", "bin2");
    let d = open(p)
        .diff(&CommitRange::new(Some(first), second), &path("x.bin"), WIDE)
        .unwrap();
    assert_eq!((d.binary, d.old_size, d.new_size), (true, Some(3), Some(5)));
    assert_eq!(d.unified, "");
}

#[test]
fn a_diff_over_its_bounds_is_refused_never_cut() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("long.txt"), "x\n".repeat(200)).unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "long");
    let repo = open(p);
    let range = CommitRange::new(Some(l.tip.clone()), head);
    assert_eq!(
        repo.diff(
            &range,
            &path("long.txt"),
            DiffBounds {
                bytes: 100_000,
                lines: 50
            }
        ),
        Err(GitRefusal::Oversize)
    );
    assert_eq!(
        repo.diff(
            &range,
            &path("long.txt"),
            DiffBounds {
                bytes: 100,
                lines: 1_000
            }
        ),
        Err(GitRefusal::Oversize)
    );
    assert!(repo.diff(&range, &path("long.txt"), WIDE).is_ok());
}

#[test]
fn a_hidden_or_unknown_path_is_unknown() {
    let l = line();
    let repo = open(l.dir.path());
    let range = CommitRange::new(None, l.tip.clone());
    for p in [".git/config", "nope.txt"] {
        assert_eq!(
            repo.diff(&range, &path(p), WIDE),
            Err(GitRefusal::UnknownPath),
            "{p}"
        );
    }
}

#[test]
fn a_folder_is_not_a_file() {
    let l = line();
    let p = l.dir.path();
    std::fs::create_dir(p.join("d")).unwrap();
    std::fs::write(p.join("d/f"), "f").unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "d");
    assert_eq!(
        open(p).diff(&CommitRange::new(None, head), &path("d"), WIDE),
        Err(GitRefusal::NotAFile)
    );
}
