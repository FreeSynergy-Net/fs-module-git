//! `publish_files` over scripted steps: the order (fetch, commit on the fetched head, fast-forward under a lease on that head), and that
//! a race or a missing branch stops it without a retry.
//!
//! Intended mutants: the commit built on another parent than the fetched head; a retry after `Raced`; a push when the branch is missing.

use std::cell::RefCell;

use fs_module_git::{
    ActRefusal, Branch, CommitId, GitAct, GitCommit, GitFetch, HostRepo, PublishRefusal, Pushed,
    RefName, Subject, TagRequest, TreeChange, TreePath, UnreviewedBranch, publish_files,
};

fn id(c: char) -> CommitId {
    CommitId::new(&c.to_string().repeat(40)).expect("id")
}

struct Script {
    head: Option<CommitId>,
    push: Result<(), ActRefusal>,
    log: RefCell<Vec<String>>,
}

impl GitFetch for Script {
    fn fetch_head(&self, _: &HostRepo, _: &Branch) -> Result<Option<CommitId>, ActRefusal> {
        self.log.borrow_mut().push("fetch".into());
        Ok(self.head.clone())
    }
}

impl GitCommit for Script {
    fn commit_files(
        &self,
        parent: Option<&CommitId>,
        _: &TreeChange,
        _: &Subject,
    ) -> Result<CommitId, ActRefusal> {
        self.log.borrow_mut().push(format!(
            "commit on {}",
            parent.map_or("none", |p| &p.as_str()[..1])
        ));
        Ok(id('9'))
    }
}

impl GitAct for Script {
    fn push_branch(
        &self,
        _: &HostRepo,
        _: &UnreviewedBranch,
        _: Option<&CommitId>,
        _: &CommitId,
    ) -> Result<Pushed, ActRefusal> {
        panic!("a publish never pushes a draft branch")
    }

    fn advance_fast_forward(
        &self,
        _: &HostRepo,
        branch: &Branch,
        expected_old: &CommitId,
        new: &CommitId,
    ) -> Result<Pushed, ActRefusal> {
        self.log
            .borrow_mut()
            .push(format!("ff lease {}", &expected_old.as_str()[..1]));
        self.push.map(|()| Pushed {
            reference: branch.name().clone(),
            old: Some(expected_old.clone()),
            new: new.clone(),
        })
    }

    fn tag_annotated(&self, _: &HostRepo, _: &TagRequest) -> Result<Pushed, ActRefusal> {
        panic!("a publish never tags")
    }
}

fn inputs() -> (HostRepo, Branch, TreeChange, Subject) {
    (
        HostRepo::new("FreeSynergy-Net", "index").expect("repo"),
        Branch::new(RefName::full("refs/heads/main").expect("ref")).expect("branch"),
        TreeChange::new(
            vec![(TreePath::new(b"a/b").expect("path"), b"1".to_vec())],
            vec![],
        )
        .expect("change"),
        Subject::new("index").expect("subject"),
    )
}

#[test]
fn the_commit_is_built_on_the_fetched_head_and_pushed_under_a_lease_on_it() {
    let kind = Script {
        head: Some(id('a')),
        push: Ok(()),
        log: RefCell::default(),
    };
    let (to, branch, change, message) = inputs();
    let pushed = publish_files(&kind, &to, &branch, &change, &message).expect("published");
    assert_eq!((pushed.old, pushed.new), (Some(id('a')), id('9')));
    assert_eq!(*kind.log.borrow(), ["fetch", "commit on a", "ff lease a"]);
}

#[test]
fn a_race_ends_the_call_without_a_retry() {
    let kind = Script {
        head: Some(id('a')),
        push: Err(ActRefusal::Raced),
        log: RefCell::default(),
    };
    let (to, branch, change, message) = inputs();
    assert_eq!(
        publish_files(&kind, &to, &branch, &change, &message),
        Err(PublishRefusal::Step(ActRefusal::Raced))
    );
    assert_eq!(kind.log.borrow().len(), 3, "no second round");
}

#[test]
fn a_missing_branch_commits_and_pushes_nothing() {
    let kind = Script {
        head: None,
        push: Ok(()),
        log: RefCell::default(),
    };
    let (to, branch, change, message) = inputs();
    assert_eq!(
        publish_files(&kind, &to, &branch, &change, &message),
        Err(PublishRefusal::NoHead)
    );
    assert_eq!(*kind.log.borrow(), ["fetch"]);
}
