//! The values and codes of the set `git.act`: only the right prefix makes a value, the codes are stable and distinct.
//!
//! Intended mutants: `UnreviewedBranch` accepting `refs/heads/main`; `TagRequest` accepting a branch; a code reused for two refusals.

use fs_module_git::{
    ActRefusal, Branch, CommitId, Identity, RefName, SetName, Subject, TagRequest,
    UnreviewedBranch, ValueRefusal,
};

fn full(text: &str) -> RefName {
    RefName::full(text).expect("a ref")
}

#[test]
fn only_a_branch_under_unreviewed_is_a_draft_branch() {
    assert!(UnreviewedBranch::new(full("refs/heads/unreviewed/gix-first-bc288429")).is_ok());
    for bad in [
        "refs/heads/main",
        "refs/heads/unreviewed-x",
        "refs/tags/v1",
        "refs/remotes/origin/main",
    ] {
        assert_eq!(
            UnreviewedBranch::new(full(bad)),
            Err(ValueRefusal::NotAnActRef),
            "{bad}"
        );
    }
}

#[test]
fn a_branch_is_under_heads_and_a_tag_under_tags() {
    assert!(Branch::new(full("refs/heads/main")).is_ok());
    assert_eq!(
        Branch::new(full("refs/tags/v1")),
        Err(ValueRefusal::NotAnActRef)
    );
    let id = CommitId::new(&"a".repeat(40)).expect("id");
    let who = Identity::new("FreeSynergy", "support@freesynergy.net").expect("who");
    let message = Subject::new("release").expect("subject");
    assert!(
        TagRequest::new(
            full("refs/tags/v0.1.0"),
            id.clone(),
            message.clone(),
            who.clone()
        )
        .is_ok()
    );
    assert_eq!(
        TagRequest::new(full("refs/heads/main"), id, message, who),
        Err(ValueRefusal::NotAnActRef)
    );
}

#[test]
fn the_act_codes_are_distinct_and_the_set_word_is_fixed() {
    let all = [
        ActRefusal::UnknownCommit,
        ActRefusal::NotFastForward,
        ActRefusal::Raced,
        ActRefusal::TagExists,
        ActRefusal::ForeignRemote,
        ActRefusal::UnsafeConfig,
        ActRefusal::HostRefused,
        ActRefusal::NoGitBinary,
        ActRefusal::DeclaredAway(SetName::GitAct),
        ActRefusal::UnknownPath,
        ActRefusal::TimedOut,
        ActRefusal::Unconfirmed,
        ActRefusal::Failed,
    ];
    let mut codes: Vec<&str> = all.iter().map(|r| r.code()).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), all.len());
    assert!(codes.iter().all(|c| c.starts_with("act-")));
    assert_eq!(SetName::GitAct.word(), "git.act");
}
