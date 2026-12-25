//! The words and limits of the version-control read service: a limit above its compiled ceiling is refused (the service then does not
//! start), a list over its limit is `TooMany` and never cut, a blob over its ceiling says it is cut.
//!
//! Intended mutants: a `with_*` that clamps instead of refusing (`a_value_above_a_ceiling_is_refused_never_clamped`); `bounded` that
//! returns the first `limit` entries (`a_list_over_its_limit_is_too_many_never_cut`); `window` that hides the cut
//! (`a_blob_over_its_ceiling_says_it_is_cut`); `status` offered to an AI seat (`status_is_never_asked_by_an_ai_seat`).

use fs_module_git::{
    Bound, CAPABILITY_READ, CeilingRefusal, Ceilings, GitRefusal, SET, SET_VERSION, Word, bounded,
    window,
};

#[test]
fn the_six_words_have_the_keys_of_the_set() {
    let keys: Vec<&str> = Word::ALL.iter().map(|w| w.key()).collect();
    assert_eq!(
        keys,
        [
            "version-control.refs",
            "version-control.log",
            "version-control.files",
            "version-control.content",
            "version-control.diff",
            "version-control.status"
        ]
    );
    assert_eq!((SET, SET_VERSION), ("version-control", "0.1"));
    assert_eq!(CAPABILITY_READ, "version-control.read");
    for key in keys {
        assert!(key.starts_with("version-control."), "{key}");
    }
}

#[test]
fn status_is_never_asked_by_an_ai_seat() {
    for word in Word::ALL {
        assert_eq!(word.ai_may_ask(), word != Word::Status, "{word:?}");
    }
}

#[test]
fn the_compiled_limits_are_the_ceilings() {
    let c = Ceilings::compiled();
    assert_eq!(
        (c.refs(), c.log(), c.files(), c.status()),
        (10_000, 10_000, 10_000, 10_000)
    );
    assert_eq!((c.content_bytes(), c.diff_bytes()), (1_048_576, 1_048_576));
    assert_eq!((c.diff_lines(), c.seconds()), (20_000, 30));
}

#[test]
fn a_value_may_lower_a_ceiling() {
    let c = Ceilings::compiled()
        .with_refs(5)
        .and_then(|c| c.with_content_bytes(1))
        .and_then(|c| c.with_seconds(30))
        .unwrap();
    assert_eq!((c.refs(), c.content_bytes(), c.seconds()), (5, 1, 30));
}

#[test]
fn a_value_above_a_ceiling_is_refused_never_clamped() {
    let c = Ceilings::compiled();
    let over = |r: Result<Ceilings, CeilingRefusal>, bound, ceiling| {
        assert_eq!(r, Err(CeilingRefusal { bound, ceiling }));
    };
    over(c.with_refs(10_001), Bound::Refs, 10_000);
    over(c.with_log(10_001), Bound::Log, 10_000);
    over(c.with_files(10_001), Bound::Files, 10_000);
    over(c.with_status(10_001), Bound::Status, 10_000);
    over(
        c.with_content_bytes(1_048_577),
        Bound::ContentBytes,
        1_048_576,
    );
    over(c.with_diff_bytes(1_048_577), Bound::DiffBytes, 1_048_576);
    over(c.with_diff_lines(20_001), Bound::DiffLines, 20_000);
    over(c.with_seconds(31), Bound::Seconds, 30);
    // and the source value is unchanged: nothing was clamped on the way
    assert_eq!(c, Ceilings::compiled());
}

#[test]
fn a_limit_of_zero_is_refused() {
    assert!(Ceilings::compiled().with_files(0).is_err());
    assert!(Ceilings::compiled().with_seconds(0).is_err());
}

#[test]
fn the_log_ceiling_is_the_one_of_the_checked_limit() {
    assert_eq!(Ceilings::LOG, fs_module_git::Limit::CEILING);
}

#[test]
fn a_list_over_its_limit_is_too_many_never_cut() {
    assert_eq!(bounded(0..3, 3), Ok(vec![0, 1, 2]));
    assert_eq!(bounded(0..0, 3), Ok(vec![]));
    assert_eq!(bounded(0..4, 3), Err(GitRefusal::TooMany { limit: 3 }));
    assert_eq!(
        bounded(0..1_000_000, 1),
        Err(GitRefusal::TooMany { limit: 1 })
    );
}

#[test]
fn a_blob_over_its_ceiling_says_it_is_cut() {
    assert_eq!(window(0, 10), (0, false));
    assert_eq!(window(10, 10), (10, false));
    assert_eq!(window(11, 10), (10, true));
    assert_eq!(window(u64::MAX, 10), (10, true));
}
