//! The seconds ceiling at the door: a word that takes too long answers `TimedOut`, a fast word its answer, and stuck workers are capped.
//!
//! Guards against (mutant run only for the worker cap): a bounded reader that waits without end (`a_slow_word_times_out_at_the_ceiling`); one that lets workers pile up
//! (`stuck_workers_are_capped`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use fs_git_service::{Bounded, MAX_WORKERS};
use fs_module_git::{
    Ancestry, ChangedPath, CommitFact, CommitId, CommitRange, Content, DiffBounds, FileDiff, Files,
    GitRead, GitRefusal, Limit, RefName, Refs, Status, TreePath, VersionControlRead,
};

/// Every word sleeps `nap` and then says `Failed`.
struct Slow {
    nap: Duration,
}

impl Slow {
    fn wait<T>(&self) -> Result<T, GitRefusal> {
        std::thread::sleep(self.nap);
        Err(GitRefusal::UnknownRef)
    }
}

impl GitRead for Slow {
    fn ancestor(&self, _: &CommitId, _: &CommitId) -> Result<Ancestry, GitRefusal> {
        self.wait()
    }
    fn log(&self, _: &CommitRange, _: Limit) -> Result<Vec<CommitFact>, GitRefusal> {
        self.wait()
    }
    fn changed_paths(&self, _: &CommitRange, _: Limit) -> Result<Vec<ChangedPath>, GitRefusal> {
        self.wait()
    }
    fn resolve(&self, _: &RefName) -> Result<CommitId, GitRefusal> {
        self.wait()
    }
}

impl VersionControlRead for Slow {
    fn refs(&self, _: Limit) -> Result<Refs, GitRefusal> {
        self.wait()
    }
    fn files(&self, _: &CommitId, _: Option<&TreePath>, _: Limit) -> Result<Files, GitRefusal> {
        self.wait()
    }
    fn content(&self, _: &CommitId, _: &TreePath, _: u32) -> Result<Content, GitRefusal> {
        self.wait()
    }
    fn status(&self, _: Limit) -> Result<Status, GitRefusal> {
        self.wait()
    }
    fn diff(&self, _: &CommitRange, _: &TreePath, _: DiffBounds) -> Result<FileDiff, GitRefusal> {
        self.wait()
    }
}

fn limit() -> Limit {
    Limit::new(5).unwrap()
}

#[test]
fn a_fast_word_gives_its_own_answer() {
    let reader = Bounded::new(
        Slow {
            nap: Duration::from_millis(10),
        },
        5,
    );
    assert_eq!(reader.status(limit()).err(), Some(GitRefusal::UnknownRef));
}

#[test]
fn a_slow_word_times_out_at_the_ceiling() {
    let reader = Bounded::new(
        Slow {
            nap: Duration::from_secs(4),
        },
        1,
    );
    let start = Instant::now();
    assert_eq!(reader.refs(limit()).err(), Some(GitRefusal::TimedOut));
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "it must not wait for the word"
    );
}

#[test]
fn stuck_workers_are_capped() {
    let reader = Arc::new(Bounded::new(
        Slow {
            nap: Duration::from_secs(5),
        },
        2,
    ));
    let callers: Vec<_> = (0..MAX_WORKERS)
        .map(|_| {
            let reader = Arc::clone(&reader);
            std::thread::spawn(move || reader.status(limit()).err())
        })
        .collect();
    std::thread::sleep(Duration::from_millis(500));
    let start = Instant::now();
    assert_eq!(reader.status(limit()).err(), Some(GitRefusal::Failed));
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "refused at once"
    );
    for caller in callers {
        assert_eq!(caller.join().unwrap(), Some(GitRefusal::TimedOut));
    }
}
