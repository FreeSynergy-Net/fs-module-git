//! The seconds ceiling at the door: every read word runs on a worker and the caller waits at most the ceiling.
//!
//! Pattern: Decorator. [`Bounded`] holds a reader and answers the same traits; a word that takes longer than the seconds of its
//! [`Ceilings`] answers [`GitRefusal::TimedOut`] and nothing else. A running read cannot be cancelled from outside, so the number of
//! workers that are alive at one time is capped too: past the cap the word is refused as [`GitRefusal::Failed`] at once, so a stuck read
//! can never pile up threads without end.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use fs_module_git::{
    Ancestry, ChangedPath, CommitFact, CommitId, CommitRange, Content, DiffBounds, FileDiff, Files,
    GitRead, GitRefusal, Limit, RefName, Refs, Status, TreePath, VersionControlRead,
};

/// How many workers may be alive at one time (running or stuck past their ceiling).
pub const MAX_WORKERS: usize = 8;

/// A reader whose every word is bounded by a number of seconds.
pub struct Bounded<R> {
    inner: Arc<R>,
    seconds: u32,
    alive: Arc<AtomicUsize>,
}

impl<R> Bounded<R> {
    /// `inner` bounded by `seconds` (the `seconds` of the ceilings the door took from its profile).
    #[must_use]
    pub fn new(inner: R, seconds: u32) -> Self {
        Self {
            inner: Arc::new(inner),
            seconds,
            alive: Arc::new(AtomicUsize::new(0)),
        }
    }
}

struct Alive(Arc<AtomicUsize>);

impl Drop for Alive {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl<R: VersionControlRead + Send + Sync + 'static> Bounded<R> {
    fn run<T: Send + 'static>(
        &self,
        word: impl FnOnce(&R) -> Result<T, GitRefusal> + Send + 'static,
    ) -> Result<T, GitRefusal> {
        if self.alive.fetch_add(1, Ordering::SeqCst) >= MAX_WORKERS {
            self.alive.fetch_sub(1, Ordering::SeqCst);
            return Err(GitRefusal::Failed);
        }
        let guard = Alive(Arc::clone(&self.alive));
        let (send, receive) = mpsc::channel();
        let inner = Arc::clone(&self.inner);
        let spawned = std::thread::Builder::new()
            .name("git-read".to_owned())
            .spawn(move || {
                let _guard = guard;
                let _ = send.send(word(&inner));
            });
        if spawned.is_err() {
            return Err(GitRefusal::Failed);
        }
        match receive.recv_timeout(Duration::from_secs(u64::from(self.seconds))) {
            Ok(answer) => answer,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(GitRefusal::TimedOut),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(GitRefusal::Failed),
        }
    }
}

impl<R: VersionControlRead + Send + Sync + 'static> GitRead for Bounded<R> {
    fn ancestor(&self, a: &CommitId, b: &CommitId) -> Result<Ancestry, GitRefusal> {
        let (a, b) = (a.clone(), b.clone());
        self.run(move |r| r.ancestor(&a, &b))
    }

    fn log(&self, range: &CommitRange, limit: Limit) -> Result<Vec<CommitFact>, GitRefusal> {
        let range = range.clone();
        self.run(move |r| r.log(&range, limit))
    }

    fn changed_paths(
        &self,
        range: &CommitRange,
        limit: Limit,
    ) -> Result<Vec<ChangedPath>, GitRefusal> {
        let range = range.clone();
        self.run(move |r| r.changed_paths(&range, limit))
    }

    fn resolve(&self, name: &RefName) -> Result<CommitId, GitRefusal> {
        let name = name.clone();
        self.run(move |r| r.resolve(&name))
    }
}

impl<R: VersionControlRead + Send + Sync + 'static> VersionControlRead for Bounded<R> {
    fn refs(&self, limit: Limit) -> Result<Refs, GitRefusal> {
        self.run(move |r| r.refs(limit))
    }

    fn files(
        &self,
        at: &CommitId,
        dir: Option<&TreePath>,
        limit: Limit,
    ) -> Result<Files, GitRefusal> {
        let (at, dir) = (at.clone(), dir.cloned());
        self.run(move |r| r.files(&at, dir.as_ref(), limit))
    }

    fn content(&self, at: &CommitId, path: &TreePath, ceiling: u32) -> Result<Content, GitRefusal> {
        let (at, path) = (at.clone(), path.clone());
        self.run(move |r| r.content(&at, &path, ceiling))
    }

    fn status(&self, limit: Limit) -> Result<Status, GitRefusal> {
        self.run(move |r| r.status(limit))
    }

    fn diff(
        &self,
        range: &CommitRange,
        path: &TreePath,
        bounds: DiffBounds,
    ) -> Result<FileDiff, GitRefusal> {
        let (range, path) = (range.clone(), path.clone());
        self.run(move |r| r.diff(&range, &path, bounds))
    }
}
