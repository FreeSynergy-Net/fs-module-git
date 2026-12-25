//! The fake repository passes the conformance rows, and the rows catch a repository that cuts a list or mixes hashes.
//!
//! Intended mutants: `FakeRepository::log` cuts a long range to the limit (`the_kit_catches_a_cut_list`); the ancestor check drops the
//! hash-kind check (`the_fake_passes_the_kit`).

use fs_kernel_types::Utc;
use fs_module_git::kit::{FakeHost, FakeRepository, Fixture, run_git_read_conformance};
use fs_module_git::{
    Ancestry, Answer, Change, ChangedPath, CiScope, CommitFact, CommitId, CommitRange, Cost,
    GitRead, GitRefusal, HostCiRead, HostRefusal, HostRepo, Identity, Limit, Pending, PendingWhy,
    RefName, Subject, TreePath,
};

fn id(n: u8) -> CommitId {
    CommitId::new(&format!("{n:02x}").repeat(20)).unwrap()
}

fn fact(n: u8, parent: Option<u8>) -> CommitFact {
    let who = Identity::new("FreeSynergy", "support@freesynergy.net").unwrap();
    CommitFact {
        id: id(n),
        parents: parent.map(id).into_iter().collect(),
        author: who.clone(),
        committer: who,
        authored_at: Utc::from_millis(i64::from(n) * 1000),
        committed_at: Utc::from_millis(i64::from(n) * 1000),
        subject: Subject::new(&format!("commit {n}")).unwrap(),
    }
}

fn repo() -> FakeRepository {
    let path = |p: &str, change| ChangedPath {
        path: TreePath::new(p.as_bytes()).unwrap(),
        change,
    };
    FakeRepository::new()
        .with_commit(fact(1, None), vec![path("a.txt", Change::Added)])
        .with_commit(fact(2, Some(1)), vec![path("b.txt", Change::Added)])
        .with_commit(
            fact(3, Some(2)),
            vec![
                path("a.txt", Change::Modified),
                path("c.txt", Change::Added),
            ],
        )
        .with_ref(RefName::branch("main").unwrap(), id(3))
}

fn fixture() -> Fixture {
    Fixture {
        root: id(1),
        middle: id(2),
        tip: id(3),
        unknown: id(9),
        other_hash: CommitId::new(&"ab".repeat(32)).unwrap(),
    }
}

#[test]
fn the_fake_passes_the_kit() {
    assert_eq!(run_git_read_conformance(&repo(), &fixture()), Ok(()));
}

#[test]
fn changed_paths_are_the_diff_sorted_by_path() {
    let all = Limit::new(10).unwrap();
    let got = repo()
        .changed_paths(&CommitRange::new(Some(id(1)), id(3)), all)
        .unwrap();
    let names: Vec<&[u8]> = got.iter().map(|c| c.path.as_bytes()).collect();
    assert_eq!(names, [&b"a.txt"[..], b"b.txt", b"c.txt"]);
    assert_eq!(
        repo().changed_paths(&CommitRange::new(None, id(3)), Limit::new(2).unwrap()),
        Err(GitRefusal::TooMany { limit: 2 })
    );
}

#[test]
fn resolve_reads_local_refs_only() {
    assert_eq!(repo().resolve(&RefName::branch("main").unwrap()), Ok(id(3)));
    assert_eq!(
        repo().resolve(&RefName::full("refs/remotes/origin/main").unwrap()),
        Err(GitRefusal::UnknownRef)
    );
}

/// A repository that cuts a long list to the limit instead of refusing (the bug the kit exists to catch).
struct Cutting(FakeRepository);

impl GitRead for Cutting {
    fn ancestor(&self, a: &CommitId, b: &CommitId) -> Result<Ancestry, GitRefusal> {
        self.0.ancestor(a, b)
    }
    fn log(&self, range: &CommitRange, limit: Limit) -> Result<Vec<CommitFact>, GitRefusal> {
        let mut all = self.0.log(range, Limit::new(Limit::CEILING).unwrap())?;
        all.truncate(limit.get() as usize);
        Ok(all)
    }
    fn changed_paths(
        &self,
        range: &CommitRange,
        limit: Limit,
    ) -> Result<Vec<ChangedPath>, GitRefusal> {
        self.0.changed_paths(range, limit)
    }
    fn resolve(&self, r: &RefName) -> Result<CommitId, GitRefusal> {
        self.0.resolve(r)
    }
}

#[test]
fn the_kit_catches_a_cut_list() {
    let broken = run_git_read_conformance(&Cutting(repo()), &fixture()).unwrap_err();
    assert!(
        broken.iter().any(|row| row.contains("TooMany")),
        "{broken:?}"
    );
}

#[tokio::test]
async fn a_host_answers_facts_pending_or_a_refusal() {
    let host = |runs| FakeHost {
        runs,
        head_of_ref: Answer::Refused(HostRefusal::NotFound),
    };
    let repo_name = HostRepo::new("FreeSynergy-Net", "fs-os-deb").unwrap();
    let scope = CiScope::AnyEvent;
    let pending = Answer::Pending(Pending {
        why: PendingWhy::RateLimited,
        until: Some(Utc::from_millis(5)),
    });
    assert_eq!(
        host(pending.clone()).runs(&repo_name, &id(3), &scope).await,
        pending
    );
    let facts = Answer::Facts {
        value: vec![],
        read_at: Utc::from_millis(1),
        cost: Cost(2),
    };
    assert_eq!(
        host(facts.clone()).runs(&repo_name, &id(3), &scope).await,
        facts
    );
    assert_eq!(
        host(facts)
            .ref_of(&repo_name, &RefName::branch("main").unwrap())
            .await,
        Answer::Refused(HostRefusal::NotFound)
    );
}
