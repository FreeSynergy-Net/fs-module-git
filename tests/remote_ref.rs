//! `git.remote`: the fake host passes the kit, and the kit catches the broken answers a kind could give.
//!
//! Intended mutants: a tag name read as free while it exists; a prefix taken as a match; a tag of a tag taken as a commit.

#![cfg(feature = "kit")]

use fs_module_git::kit::{FakeRemote, RemoteFixture, run_remote_read_conformance};
use fs_module_git::{CommitId, HostRepo, RefName, RemoteRef, is_branch_or_tag};

fn id(c: char) -> CommitId {
    CommitId::new(&c.to_string().repeat(40)).expect("id")
}

fn name(text: &str) -> RefName {
    RefName::full(text).expect("ref")
}

fn fixture() -> RemoteFixture {
    RemoteFixture {
        repo: HostRepo::new("FreeSynergy-Net", "rows").expect("repo"),
        branch: (name("refs/heads/main"), id('a')),
        lightweight: (name("refs/tags/light"), id('b')),
        annotated: (name("refs/tags/v1"), id('c'), id('d')),
        nested: name("refs/tags/nested"),
        missing: name("refs/tags/none"),
        prefix_of_existing: name("refs/tags/v"),
    }
}

fn host() -> FakeRemote {
    let fx = fixture();
    FakeRemote::default()
        .with(fx.branch.0, RemoteRef::Commit(fx.branch.1))
        .with(fx.lightweight.0, RemoteRef::Commit(fx.lightweight.1))
        .with(
            fx.annotated.0,
            RemoteRef::AnnotatedTag {
                tag: fx.annotated.1,
                commit: fx.annotated.2,
            },
        )
        .with(fx.nested, RemoteRef::Other)
}

#[tokio::test]
async fn the_fake_passes_the_kit() {
    assert_eq!(
        run_remote_read_conformance(&host(), &fixture()).await,
        Ok(())
    );
}

#[tokio::test]
async fn the_kit_catches_a_host_that_reads_a_tag_as_free() {
    let fx = fixture();
    let host =
        FakeRemote::default().with(fx.branch.0.clone(), RemoteRef::Commit(fx.branch.1.clone()));
    let broken = run_remote_read_conformance(&host, &fx)
        .await
        .expect_err("a host without the tags is caught");
    assert!(broken.contains(&"an annotated tag is told with its tag object and its peeled commit"));
}

#[test]
fn only_heads_and_tags_are_asked() {
    assert!(is_branch_or_tag(&name("refs/heads/main")));
    assert!(is_branch_or_tag(&name("refs/tags/v1")));
    assert!(!is_branch_or_tag(&name("refs/remotes/origin/main")));
}
