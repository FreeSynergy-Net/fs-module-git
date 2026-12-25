//! The reading core against real repositories: the conformance rows every `GitRead` must pass, and what a hostile repository must not
//! be able to do.
//!
//! Intended mutants: a log that returns the first `limit` commits instead of `TooMany` (the kit row); a repository with object
//! alternates that opens (`a_repository_with_alternates_is_refused`); a configured command that runs (`a_configured_command_never_runs`);
//! a rename guessed from similar content (`only_an_exact_move_is_a_rename`); a sha256 id read in a sha1 repository (the kit row).

mod support;

use fs_git_service::LocalRepository;
use fs_module_git::kit::{Fixture, run_git_read_conformance};
use fs_module_git::{Change, CommitId, CommitRange, GitRead, GitRefusal, Limit, RefName};
use support::{commit, git, init, line, repo_path};

fn open(dir: &std::path::Path) -> LocalRepository {
    LocalRepository::open(&repo_path(dir)).expect("opens")
}

#[test]
fn it_passes_the_conformance_rows_of_git_read() {
    let l = line();
    let fx = Fixture {
        root: l.root.clone(),
        middle: l.middle.clone(),
        tip: l.tip.clone(),
        unknown: CommitId::new(&"1".repeat(40)).unwrap(),
        other_hash: CommitId::new(&"2".repeat(64)).unwrap(),
    };
    let repo = open(l.dir.path());
    assert_eq!(run_git_read_conformance(&repo, &fx), Ok(()));
}

#[test]
fn resolve_gives_the_commit_of_a_local_ref_and_nothing_for_others() {
    let l = line();
    let repo = open(l.dir.path());
    assert_eq!(
        repo.resolve(&RefName::branch("main").unwrap()),
        Ok(l.tip.clone())
    );
    git(
        l.dir.path(),
        &["tag", "-a", "-m", "v", "v1", &l.middle.to_string()],
    );
    assert_eq!(
        repo.resolve(&RefName::tag("v1").unwrap()),
        Ok(l.middle.clone())
    );
    assert_eq!(
        repo.resolve(&RefName::branch("nope").unwrap()),
        Err(GitRefusal::UnknownRef)
    );
}

#[test]
fn the_log_carries_the_facts_of_each_commit() {
    let l = line();
    let repo = open(l.dir.path());
    let log = repo
        .log(
            &CommitRange::new(None, l.tip.clone()),
            Limit::new(10).unwrap(),
        )
        .unwrap();
    assert_eq!(log.len(), 3);
    assert_eq!(log[0].id, l.tip);
    assert_eq!(log[0].parents, vec![l.middle.clone()]);
    assert_eq!(log[0].subject.as_str(), "tip");
    assert_eq!(log[2].parents, Vec::<CommitId>::new());
    assert_eq!(log[2].authored_at.millis(), 1_767_225_600_000);
}

#[test]
fn a_merge_is_listed_after_nothing_it_contains_and_in_one_fixed_order() {
    let l = line();
    let p = l.dir.path();
    git(p, &["checkout", "-q", "-b", "side", &l.root.to_string()]);
    std::fs::write(p.join("side.txt"), "s\n").unwrap();
    let side = commit(p, "2026-01-04T00:00:00Z", "side");
    git(p, &["checkout", "-q", "main"]);
    git(p, &["merge", "-q", "--no-ff", "-m", "merge", "side"]);
    let merge = CommitId::new(&git(p, &["rev-parse", "HEAD"])).unwrap();
    let repo = open(p);
    let log = repo
        .log(
            &CommitRange::new(None, merge.clone()),
            Limit::new(10).unwrap(),
        )
        .unwrap();
    let ids: Vec<&CommitId> = log.iter().map(|f| &f.id).collect();
    assert_eq!(ids.len(), 5);
    assert_eq!(ids[0], &merge);
    // a parent never comes before a child
    for (i, fact) in log.iter().enumerate() {
        for parent in &fact.parents {
            let at = ids.iter().position(|id| *id == parent).unwrap();
            assert!(at > i, "{parent:?} before its child");
        }
    }
    // the second run gives the same order
    let again = repo
        .log(&CommitRange::new(None, merge), Limit::new(10).unwrap())
        .unwrap();
    assert_eq!(log, again);
    assert!(ids.contains(&&side));
}

#[test]
fn the_tree_diff_names_added_modified_deleted_and_exact_moves() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("a.txt"), "one changed\n").unwrap();
    std::fs::remove_file(p.join("b.txt")).unwrap();
    std::fs::rename(p.join("c.txt"), p.join("moved.txt")).unwrap();
    std::fs::write(p.join("new.txt"), "new\n").unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "changes");
    let repo = open(p);
    let changes = repo
        .changed_paths(
            &CommitRange::new(Some(l.tip.clone()), head),
            Limit::new(10).unwrap(),
        )
        .unwrap();
    let shown: Vec<(String, String)> = changes
        .iter()
        .map(|c| {
            (
                String::from_utf8_lossy(c.path.as_bytes()).into_owned(),
                match &c.change {
                    Change::Added => "added".to_owned(),
                    Change::Modified => "modified".to_owned(),
                    Change::Deleted => "deleted".to_owned(),
                    Change::Renamed { from } => {
                        format!("from {}", String::from_utf8_lossy(from.as_bytes()))
                    }
                },
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("a.txt".into(), "modified".into()),
            ("b.txt".into(), "deleted".into()),
            ("moved.txt".into(), "from c.txt".into()),
            ("new.txt".into(), "added".into()),
        ]
    );
}

#[test]
fn only_an_exact_move_is_a_rename() {
    let l = line();
    let p = l.dir.path();
    std::fs::remove_file(p.join("c.txt")).unwrap();
    std::fs::write(p.join("d.txt"), "three but not quite\n").unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "similar");
    let changes = open(p)
        .changed_paths(
            &CommitRange::new(Some(l.tip.clone()), head),
            Limit::new(10).unwrap(),
        )
        .unwrap();
    assert!(
        changes
            .iter()
            .all(|c| !matches!(c.change, Change::Renamed { .. }))
    );
    assert_eq!(changes.len(), 2);
}

#[test]
fn a_folder_that_is_no_repository_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        LocalRepository::open(&repo_path(dir.path())).err(),
        Some(GitRefusal::NotARepository)
    );
}

#[test]
fn a_repository_with_alternates_is_refused() {
    let l = line();
    let info = l.dir.path().join(".git/objects/info");
    std::fs::create_dir_all(&info).unwrap();
    std::fs::write(info.join("alternates"), "/etc\n").unwrap();
    assert_eq!(
        LocalRepository::open(&repo_path(l.dir.path())).err(),
        Some(GitRefusal::NotARepository)
    );
}

#[test]
fn a_configured_command_never_runs() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    init(p);
    std::fs::write(p.join("a.txt"), "x\n").unwrap();
    let marker = p.join("RAN");
    let config = format!(
        "[core]\n\tfsmonitor = touch {m}\n\tsshCommand = touch {m}\n\teditor = touch {m}\n[diff]\n\texternal = touch {m}\n[filter \"x\"]\n\tclean = touch {m}\n\tsmudge = touch {m}\n[include]\n\tpath = /etc/passwd\n",
        m = marker.display()
    );
    let existing = std::fs::read_to_string(p.join(".git/config")).unwrap();
    std::fs::write(p.join(".git/config"), format!("{existing}{config}")).unwrap();
    std::fs::write(p.join(".gitattributes"), "*.txt filter=x diff=x\n").unwrap();
    // commit without the hostile configuration in play
    let saved = std::fs::read_to_string(p.join(".git/config")).unwrap();
    std::fs::write(p.join(".git/config"), existing).unwrap();
    let head = commit(p, "2026-01-01T00:00:00Z", "one");
    std::fs::write(p.join(".git/config"), saved).unwrap();
    let repo = LocalRepository::open(&repo_path(p));
    if let Ok(repo) = repo {
        let _ = repo.log(
            &CommitRange::new(None, head.clone()),
            Limit::new(10).unwrap(),
        );
        let _ = repo.changed_paths(&CommitRange::new(None, head), Limit::new(10).unwrap());
        let _ = repo.resolve(&RefName::branch("main").unwrap());
    }
    assert!(
        !marker.exists(),
        "a command of the repository's configuration ran"
    );
}
