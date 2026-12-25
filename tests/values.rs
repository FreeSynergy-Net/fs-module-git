//! The checked values refuse what a hostile repository or a typing mistake would bring.
//!
//! Intended mutants: a short id, an upper case id or a 41-digit id is accepted (`commit_ids_are_full_lower_case_hex`); a bare short ref
//! name is accepted by `full` (`refs_are_full_form_only`); an identity with a bidi character is accepted or masked
//! (`identities_with_hidden_characters_are_refused_not_cut`); a limit of 0 or over the ceiling is accepted (`limits_are_bounded`).

use std::path::Path;

use fs_module_git::{
    CommitId, HashKind, HostRepo, Identity, Limit, MAX_TEXT_BYTES, RefName, RefPrefix, RepoPath,
    Subject, TreePath, ValueRefusal,
};

const SHA1: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn commit_ids_are_full_lower_case_hex() {
    assert_eq!(CommitId::new(SHA1).unwrap().kind(), HashKind::Sha1);
    assert_eq!(
        CommitId::new(&SHA1.repeat(2)[..64]).unwrap().kind(),
        HashKind::Sha256
    );
    for bad in [
        "",
        "abc1234",
        &SHA1.to_uppercase(),
        &format!("{SHA1}0"),
        &SHA1.replace('0', "g"),
    ] {
        assert_eq!(CommitId::new(bad), Err(ValueRefusal::BadCommitId), "{bad}");
    }
}

#[test]
fn refs_are_full_form_only() {
    assert_eq!(RefName::branch("main").unwrap().as_str(), "refs/heads/main");
    assert_eq!(RefName::tag("v1.0").unwrap().as_str(), "refs/tags/v1.0");
    assert_eq!(
        RefName::full("refs/heads/unreviewed/x").unwrap().as_str(),
        "refs/heads/unreviewed/x"
    );
    for bad in [
        "main",
        "heads/main",
        "refs/other/x",
        "--upload-pack=x",
        "HEAD",
    ] {
        assert_eq!(RefName::full(bad), Err(ValueRefusal::BadRef), "{bad}");
    }
    for bad in [
        "", "-x", "a..b", "a b", "a~1", "a^", "a:b", "a?", "a*", "a[", "a\\b", "a@{1}", "x.lock",
        "a//b", ".hidden", "a/.b", "end.", "a\u{7f}",
    ] {
        assert_eq!(RefName::branch(bad), Err(ValueRefusal::BadRef), "{bad:?}");
    }
    assert_eq!(RefName::branch(&"a".repeat(300)), Err(ValueRefusal::BadRef));
}

#[test]
fn a_prefix_ends_with_a_slash_and_marks_its_refs() {
    let prefix = RefPrefix::branches("unreviewed").unwrap();
    assert_eq!(prefix.as_str(), "refs/heads/unreviewed/");
    assert!(RefName::branch("unreviewed/x").unwrap().is_under(&prefix));
    assert!(!RefName::branch("unreviewedx").unwrap().is_under(&prefix));
    assert!(RefPrefix::branches("a..b").is_err());
}

#[test]
fn limits_are_bounded() {
    assert!(Limit::new(0).is_err());
    assert!(Limit::new(Limit::CEILING + 1).is_err());
    assert_eq!(Limit::new(Limit::CEILING).unwrap().get(), Limit::CEILING);
}

#[test]
fn identities_with_hidden_characters_are_refused_not_cut() {
    assert!(Identity::new("FreeSynergy", "support@freesynergy.net").is_ok());
    for bad in [
        "a\u{E0041}b",
        "a\u{E0001}",
        "a\u{110BD}",
        "a\u{1D173}b",
        "a\u{202E}b",
        "a\u{200B}b",
        "a\nb",
        "a\u{FEFF}",
        "a\u{0}b",
    ] {
        assert_eq!(
            Identity::new(bad, "x@y"),
            Err(ValueRefusal::HiddenCharacter),
            "{bad:?}"
        );
        assert_eq!(
            Identity::new("n", bad),
            Err(ValueRefusal::HiddenCharacter),
            "{bad:?}"
        );
    }
    assert_eq!(
        Identity::new(&"x".repeat(MAX_TEXT_BYTES + 1), "x@y"),
        Err(ValueRefusal::TooLong)
    );
    assert_eq!(Identity::new("", "x@y"), Err(ValueRefusal::Empty));
    // equal only byte for byte: a look-alike is another identity
    assert_ne!(
        Identity::new("Kal", "a@b").unwrap(),
        Identity::new("Ka\u{6c}\u{0301}", "a@b").unwrap()
    );
    assert!(Subject::new("one clean line").is_ok());
    assert!(Subject::new("two\nlines").is_err());
    assert!(Subject::new("tag\u{E0041}char").is_err());
}

#[test]
fn tree_paths_keep_their_bytes_and_refuse_traversal() {
    assert_eq!(
        TreePath::new("a/b-\u{e4}.txt".as_bytes())
            .unwrap()
            .as_bytes(),
        "a/b-\u{e4}.txt".as_bytes()
    );
    // not UTF-8, a newline, a bidi control, a tag character, a tab: refused, never shown lossy or masked (Advisor4 M1)
    for hidden in [
        &b"a/b\xff.txt"[..],
        b"a\nb",
        "a\u{202e}b".as_bytes(),
        "a\u{e0041}b".as_bytes(),
        b"a\tb",
    ] {
        assert!(TreePath::new(hidden).is_err(), "{hidden:?}");
    }
    for bad in [
        &b""[..],
        b"/abs",
        b"a/../b",
        b"a//b",
        b"./a",
        b"a/",
        b"a\0b",
    ] {
        assert!(TreePath::new(bad).is_err(), "{bad:?}");
    }
    assert_eq!(TreePath::new(&vec![b'a'; 4097]), Err(ValueRefusal::TooLong));
}

#[test]
fn host_repos_cannot_carry_userinfo_or_slashes() {
    assert_eq!(
        HostRepo::new("FreeSynergy-Net", "fs-os-deb")
            .unwrap()
            .to_string(),
        "FreeSynergy-Net/fs-os-deb"
    );
    for bad in [
        ("", "x"),
        ("a", ""),
        ("a/b", "c"),
        ("user:pass@host", "x"),
        ("a", ".."),
        ("-a", "b"),
        ("a b", "c"),
    ] {
        assert_eq!(
            HostRepo::new(bad.0, bad.1),
            Err(ValueRefusal::BadHostName),
            "{bad:?}"
        );
    }
}

#[test]
fn repo_paths_are_absolute_and_never_urls() {
    // an absolute path of the system: with a drive letter on Windows (a leading slash alone is no absolute path there)
    let good = if cfg!(windows) { r"C:\srv\x" } else { "/srv/x" };
    assert!(RepoPath::new(Path::new(good)).is_ok());
    for bad in ["relative/x", "/a/../b", "https://u:p@host/x", "/a\0b"] {
        assert!(RepoPath::new(Path::new(bad)).is_err(), "{bad}");
    }
}
