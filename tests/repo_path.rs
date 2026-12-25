//! `RepoPath` refuses a network or device path on every system: the Windows UNC, verbatim and device forms and the double-slash form that
//! Windows reads as UNC (a remote file access, and on Windows an NTLM credential sent to the named server). A drive letter path passes on
//! Windows; the Windows rows run on the windows caller of this repo.
//!
//! Intended mutants: the text rule for `//` dropped (`a_network_path_is_refused`); the `\\` rule dropped (Windows rows).

use std::path::Path;

use fs_module_git::{RepoPath, ValueRefusal};

#[test]
fn a_network_path_is_refused() {
    for bad in [
        "//server/share/repo",
        r"\\server\share\repo",
        r"\\?\UNC\server\share\repo",
        r"\\?\C:\repo",
        r"\\.\pipe\repo",
    ] {
        assert_eq!(
            RepoPath::new(Path::new(bad)),
            Err(ValueRefusal::BadPath),
            "{bad}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_local_absolute_path_passes() {
    assert!(RepoPath::new(Path::new("/srv/repo")).is_ok());
}

#[cfg(windows)]
#[test]
fn a_drive_letter_path_passes_and_a_unc_path_does_not() {
    assert!(RepoPath::new(Path::new(r"C:\repo")).is_ok());
    assert_eq!(
        RepoPath::new(Path::new(r"\\server\share\repo")),
        Err(ValueRefusal::BadPath)
    );
}
