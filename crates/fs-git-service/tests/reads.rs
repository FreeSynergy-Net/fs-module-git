//! `refs`, `files` and `content` of the core: sorted, bounded, never cut, one snapshot per command, and the hidden set is not there.
//!
//! Intended mutants: a list that keeps the first `limit` entries (`too_many_is_never_a_cut_list`); a read that follows a link or opens a
//! submodule (`links_and_submodules_are_listed_and_never_followed`); a blob that hides its cut (`a_big_file_says_it_is_cut`); a read that
//! uses the current head instead of the given commit (`the_answer_comes_from_the_commit_that_was_given`); a hidden name that is listed
//! (`the_git_directory_is_never_listed_or_read`).

mod support;

use fs_git_service::LocalRepository;
use fs_module_git::{
    CommitId, EntryKind, GitRefusal, Limit, RefKind, TreePath, VersionControlRead,
};
use support::{commit, git, init, line, repo_path};

fn open(dir: &std::path::Path) -> LocalRepository {
    LocalRepository::open(&repo_path(dir)).expect("opens")
}

fn names(files: &fs_module_git::Files) -> Vec<String> {
    files
        .entries
        .iter()
        .map(|e| String::from_utf8_lossy(e.path.as_bytes()).into_owned())
        .collect()
}

#[test]
fn refs_lists_branches_and_tags_sorted_with_the_checked_out_head() {
    let l = line();
    let p = l.dir.path();
    git(p, &["branch", "alpha", &l.root.to_string()]);
    git(p, &["tag", "-a", "-m", "v", "v1", &l.middle.to_string()]);
    git(p, &["tag", "light"]);
    let refs = open(p).refs(Limit::new(10).unwrap()).unwrap();
    let shown: Vec<(&str, RefKind, &CommitId)> = refs
        .entries
        .iter()
        .map(|r| (r.name.as_str(), r.kind, &r.id))
        .collect();
    assert_eq!(
        shown,
        [
            ("refs/heads/alpha", RefKind::Branch, &l.root),
            ("refs/heads/main", RefKind::Branch, &l.tip),
            ("refs/tags/light", RefKind::Tag, &l.tip),
            ("refs/tags/v1", RefKind::Tag, &l.middle),
        ]
    );
    assert_eq!(refs.head, Some(l.tip.clone()));
}

#[test]
fn too_many_is_never_a_cut_list() {
    let l = line();
    let p = l.dir.path();
    git(p, &["branch", "b1"]);
    git(p, &["branch", "b2"]);
    let repo = open(p);
    assert!(repo.refs(Limit::new(3).unwrap()).is_ok());
    assert_eq!(
        repo.refs(Limit::new(2).unwrap()),
        Err(GitRefusal::TooMany { limit: 2 })
    );
    assert_eq!(
        repo.files(&l.tip, None, Limit::new(2).unwrap()),
        Err(GitRefusal::TooMany { limit: 2 })
    );
}

#[test]
fn files_lists_one_level_sorted_with_sizes() {
    let l = line();
    let p = l.dir.path();
    std::fs::create_dir_all(p.join("src/deep")).unwrap();
    std::fs::write(p.join("src/lib.rs"), "fn main() {}\n").unwrap();
    std::fs::write(p.join("src/deep/x.txt"), "x").unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "src");
    let repo = open(p);
    let root = repo.files(&head, None, Limit::new(20).unwrap()).unwrap();
    assert_eq!(root.at, head);
    assert_eq!(names(&root), ["a.txt", "b.txt", "c.txt", "src"]);
    assert_eq!(root.entries[0].size, Some(4));
    assert_eq!(root.entries[3].kind, EntryKind::Directory);
    assert_eq!(root.entries[3].size, None);
    let src = repo
        .files(
            &head,
            Some(&TreePath::new(b"src").unwrap()),
            Limit::new(20).unwrap(),
        )
        .unwrap();
    assert_eq!(names(&src), ["src/deep", "src/lib.rs"]);
    assert_eq!(
        repo.files(
            &head,
            Some(&TreePath::new(b"nope").unwrap()),
            Limit::new(20).unwrap()
        ),
        Err(GitRefusal::UnknownPath)
    );
    assert_eq!(
        repo.files(
            &head,
            Some(&TreePath::new(b"a.txt").unwrap()),
            Limit::new(20).unwrap()
        ),
        Err(GitRefusal::UnknownPath)
    );
}

#[test]
fn content_gives_the_bytes_with_the_real_size() {
    let l = line();
    let repo = open(l.dir.path());
    let c = repo
        .content(&l.tip, &TreePath::new(b"a.txt").unwrap(), 1_000)
        .unwrap();
    assert_eq!((c.size, c.truncated, c.binary), (4, false, false));
    assert_eq!(c.bytes, b"one\n");
    assert_eq!(c.at, l.tip);
}

#[test]
fn a_big_file_says_it_is_cut() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("big.bin"), vec![b'x'; 100]).unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "big");
    let c = open(p)
        .content(&head, &TreePath::new(b"big.bin").unwrap(), 10)
        .unwrap();
    assert_eq!((c.size, c.bytes.len(), c.truncated), (100, 10, true));
}

#[test]
fn a_file_with_a_nul_is_binary() {
    let l = line();
    let p = l.dir.path();
    std::fs::write(p.join("b.bin"), [0_u8, 1, 2]).unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "bin");
    let c = open(p)
        .content(&head, &TreePath::new(b"b.bin").unwrap(), 100)
        .unwrap();
    assert!(c.binary);
}

#[test]
fn a_folder_is_not_a_file_and_an_unknown_path_is_unknown() {
    let l = line();
    let p = l.dir.path();
    std::fs::create_dir(p.join("d")).unwrap();
    std::fs::write(p.join("d/f"), "f").unwrap();
    let head = commit(p, "2026-01-05T00:00:00Z", "d");
    let repo = open(p);
    assert_eq!(
        repo.content(&head, &TreePath::new(b"d").unwrap(), 10),
        Err(GitRefusal::NotAFile)
    );
    assert_eq!(
        repo.content(&head, &TreePath::new(b"d/none").unwrap(), 10),
        Err(GitRefusal::UnknownPath)
    );
    assert_eq!(
        repo.content(&head, &TreePath::new(b"a.txt/under").unwrap(), 10),
        Err(GitRefusal::UnknownPath)
    );
}

#[test]
fn links_and_submodules_are_listed_and_never_followed() {
    let l = line();
    let p = l.dir.path();
    // a link entry made inside git itself (a blob of mode 120000), so no operating-system link is needed on any platform
    let text = p.join("link-text");
    std::fs::write(&text, "/etc/passwd").unwrap();
    let blob = git(p, &["hash-object", "-w", "link-text"]);
    std::fs::remove_file(&text).unwrap();
    git(
        p,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("120000,{blob},link"),
        ],
    );
    git(p, &["commit", "-q", "-m", "link"]);
    // a submodule entry (a commit in a tree) made without fetching anything
    git(
        p,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{},sub", l.root),
        ],
    );
    // `commit` adds the working tree first and would drop the entry that has no file: commit the index as it is
    git(p, &["commit", "-q", "-m", "sub"]);
    let head = CommitId::new(&git(p, &["rev-parse", "HEAD"])).unwrap();
    let repo = open(p);
    let files = repo.files(&head, None, Limit::new(20).unwrap()).unwrap();
    let kind_of = |n: &str| {
        files
            .entries
            .iter()
            .find(|e| e.path.as_bytes() == n.as_bytes())
            .unwrap()
            .kind
    };
    assert_eq!(kind_of("link"), EntryKind::Link);
    assert_eq!(kind_of("sub"), EntryKind::Submodule);
    assert_eq!(
        repo.content(&head, &TreePath::new(b"link").unwrap(), 10),
        Err(GitRefusal::NotAFile)
    );
    assert_eq!(
        repo.content(&head, &TreePath::new(b"sub").unwrap(), 10),
        Err(GitRefusal::NotAFile)
    );
}

#[test]
fn the_answer_comes_from_the_commit_that_was_given() {
    let l = line();
    let p = l.dir.path();
    let repo = open(p);
    let before = repo.files(&l.tip, None, Limit::new(20).unwrap()).unwrap();
    // a commit lands after the command resolved its commit
    std::fs::write(p.join("late.txt"), "late").unwrap();
    std::fs::write(p.join("a.txt"), "changed\n").unwrap();
    let _late = commit(p, "2026-01-09T00:00:00Z", "late");
    let again = repo.files(&l.tip, None, Limit::new(20).unwrap()).unwrap();
    assert_eq!(before, again);
    assert_eq!(names(&again), ["a.txt", "b.txt", "c.txt"]);
    let c = repo
        .content(&l.tip, &TreePath::new(b"a.txt").unwrap(), 100)
        .unwrap();
    assert_eq!(c.bytes, b"one\n");
}

#[test]
fn the_git_directory_is_never_listed_or_read() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    init(p);
    std::fs::write(p.join("ok.txt"), "ok").unwrap();
    git(p, &["add", "-A"]);
    let blob = git(p, &["hash-object", "-w", "ok.txt"]);
    // a tree that holds names the git program would never write
    let listing = format!(
        "100644 blob {blob}\t.GIT\n100644 blob {blob}\t.git-credentials\n100644 blob {blob}\tok.txt\n"
    );
    let tree = {
        use std::io::Write as _;
        let mut child = std::process::Command::new("git")
            .args(["mktree"])
            .current_dir(p)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(listing.as_bytes())
            .unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout)
            .unwrap()
            .trim()
            .to_owned()
    };
    let head = git(p, &["commit-tree", &tree, "-m", "hostile"]);
    let head = CommitId::new(&head).unwrap();
    let repo = open(p);
    let files = repo.files(&head, None, Limit::new(20).unwrap()).unwrap();
    assert_eq!(names(&files), ["ok.txt"]);
    for hidden in [&b".GIT"[..], b".git-credentials"] {
        assert_eq!(
            repo.content(&head, &TreePath::new(hidden).unwrap(), 10),
            Err(GitRefusal::UnknownPath)
        );
    }
}
