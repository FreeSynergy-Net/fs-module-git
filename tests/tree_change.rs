//! `TreeChange`: what a commit builder is never given. Every refusal of the value, one row each.
//!
//! Intended mutants: a `.GIT` segment let through; a file and a folder of one name let through; a path both written and removed.

use fs_module_git::{MAX_CHANGED_FILES, TreeChange, TreePath, ValueRefusal};

fn path(text: &str) -> TreePath {
    TreePath::new(text.as_bytes()).expect("a path")
}

fn file(text: &str) -> (TreePath, Vec<u8>) {
    (path(text), b"x".to_vec())
}

#[test]
fn a_plain_change_is_accepted() {
    let change =
        TreeChange::new(vec![file("a/b.txt"), file("c")], vec![path("old/d")]).expect("ok");
    assert_eq!((change.files().len(), change.removes().len()), (2, 1));
}

#[test]
fn nothing_to_do_is_refused() {
    assert_eq!(TreeChange::new(vec![], vec![]), Err(ValueRefusal::Empty));
}

#[test]
fn git_names_backslashes_and_controls_are_refused() {
    for bad in [
        ".git/config",
        "a/.GIT/x",
        "a/.Git",
        "git~1/x",
        "a\\b",
        ".git.",
        "x/.git /y",
        ".gitmodules",
        "a/.GitAttributes",
    ] {
        assert_eq!(
            TreeChange::new(vec![file(bad)], vec![]),
            Err(ValueRefusal::BadPath),
            "{bad:?}"
        );
    }
    // a name that only CONTAINS the word is fine
    assert!(TreeChange::new(vec![file("a/.gitignore"), file("my.git/x")], vec![]).is_ok());
}

#[test]
fn a_path_twice_or_a_file_and_a_folder_of_one_name_is_refused() {
    assert_eq!(
        TreeChange::new(vec![file("a"), file("a")], vec![]),
        Err(ValueRefusal::BadPath)
    );
    assert_eq!(
        TreeChange::new(vec![file("a/b"), file("a/b/c")], vec![]),
        Err(ValueRefusal::BadPath)
    );
    assert_eq!(
        TreeChange::new(vec![file("a/b")], vec![path("a")]),
        Err(ValueRefusal::BadPath)
    );
    // a name that sorts between a folder and its children is no clash, and the clash is found across it
    assert!(TreeChange::new(vec![file("a"), file("a-b"), file("a.c")], vec![]).is_ok());
    assert_eq!(
        TreeChange::new(vec![file("a"), file("a-b"), file("a/c")], vec![]),
        Err(ValueRefusal::BadPath)
    );
}

#[test]
fn a_path_both_written_and_removed_is_refused() {
    assert_eq!(
        TreeChange::new(vec![file("a")], vec![path("a")]),
        Err(ValueRefusal::BadPath)
    );
}

#[test]
fn the_ceilings_refuse_never_cut() {
    let many: Vec<_> = (0..=MAX_CHANGED_FILES)
        .map(|n| file(&format!("f{n}")))
        .collect();
    assert_eq!(TreeChange::new(many, vec![]), Err(ValueRefusal::TooLong));
}
