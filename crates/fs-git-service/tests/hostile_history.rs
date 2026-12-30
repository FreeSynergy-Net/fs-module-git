//! A planted replace ref, a commit-graph the repository's own config asks for, and a shallow file must change no answer of `ancestor`
//! (replace refs and the commit-graph are off whatever the config says; a shallow repository is refused).
//!
//! Intended mutants: replace refs switched on in `LocalRepository::open`; the commit-graph read; the shallow check removed.

mod support;

use fs_git_service::LocalRepository;
use fs_module_git::{GitRead, GitRefusal};
use support::{git, line, repo_path};

#[test]
fn a_planted_replace_ref_changes_no_answer() {
    let l = line();
    let p = l.dir.path();
    // The tip loses its parent in the replacement: with replace refs on, `middle` would no longer be an ancestor of `tip`.
    git(p, &["replace", "--graft", l.tip.as_str()]);
    let repo = LocalRepository::open(&repo_path(p)).expect("open");
    let answer = repo.ancestor(&l.middle, &l.tip).expect("ancestor");
    assert!(answer.is_ancestor, "a replace ref cut the history");
    assert_eq!(answer.merge_base, Some(l.middle));
}

#[test]
fn a_valid_commit_graph_the_config_asks_for_is_not_used() {
    let l = line();
    let p = l.dir.path();
    git(p, &["commit-graph", "write", "--reachable"]);
    assert!(p.join(".git/objects/info/commit-graph").exists());
    git(p, &["config", "core.commitGraph", "true"]);
    let repo = LocalRepository::open(&repo_path(p))
        .expect("the graph is held off, so the repository opens");
    let answer = repo.ancestor(&l.root, &l.tip).expect("ancestor");
    assert_eq!(answer.merge_base, Some(l.root));
}

#[test]
fn a_shallow_repository_is_refused() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join(".git/shallow"), format!("{}\n", l.tip)).unwrap();
    assert!(matches!(
        LocalRepository::open(&repo_path(p)),
        Err(GitRefusal::NotARepository)
    ));
}
