//! What `tr watch` watches and when it acts: the files a build read,
//! each with the identity and contents stamp it had when the build
//! started, and the quiet window that folds a burst of writes into one
//! rebuild.
//!
//! The kernel's file events only say that something under a watched
//! file or directory moved; a rebuild happens when a watched file's
//! stamp differs from the one recorded. That keeps a write to a
//! neighbouring file (an editor's swap file, the run's own binary in
//! the temp directory) from restarting the program, and catches an
//! editor's save through a rename, which replaces the inode.

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// A file's device, inode, length and modification time; `None` while
/// the path names nothing.
pub(crate) type Stamp = Option<(u64, u64, u64, i64, i64)>;

pub(crate) fn stamp(path: &Path) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.dev(), m.ino(), m.size(), m.mtime(), m.mtime_nsec()))
}

/// Linux stamps file times from a clock that ticks once a jiffy (up to
/// 10 ms), so a write just after `since` can read as just before it.
/// Kept under `QUIET`: the burst that started a build ended at least
/// that long before it, so its writes do not count again.
const COARSE: Duration = Duration::from_millis(10);

fn modified_after(s: Stamp, since: SystemTime) -> bool {
    let Some((.., sec, nsec)) = s else {
        return false;
    };
    let (Ok(sec), Ok(nsec)) = (u64::try_from(sec), u32::try_from(nsec)) else {
        return false;
    };
    SystemTime::UNIX_EPOCH + Duration::new(sec, nsec) + COARSE > since
}

/// The watched files and the stamp each had when it was taken, plus
/// the files already known to have changed since.
#[derive(Debug, Default)]
pub(crate) struct Snapshot {
    stamps: BTreeMap<PathBuf, Stamp>,
    dirty: BTreeSet<PathBuf>,
}

impl Snapshot {
    pub(crate) fn take(paths: &[PathBuf]) -> Self {
        Snapshot {
            stamps: paths.iter().map(|p| (p.clone(), stamp(p))).collect(),
            dirty: BTreeSet::new(),
        }
    }

    /// The set a finished build reported, the build having started at
    /// `since`: a file kept from before keeps the stamp it had, so a
    /// change made while that build ran is still a change. A file new to
    /// the set had no watch while the build ran, so its stamp from then
    /// is not known: it is stamped now, and if it was modified after
    /// `since` the build may have read it before that write, so it
    /// counts as changed.
    pub(crate) fn retarget(&self, paths: &[PathBuf], since: SystemTime) -> Self {
        let mut next = Snapshot::default();
        for p in paths {
            let s = match self.stamps.get(p) {
                Some(&s) => s,
                None => {
                    let s = stamp(p);
                    if modified_after(s, since) {
                        next.dirty.insert(p.clone());
                    }
                    s
                }
            };
            if self.dirty.contains(p) {
                next.dirty.insert(p.clone());
            }
            next.stamps.insert(p.clone(), s);
        }
        next
    }

    /// The files whose stamp is not the recorded one, or that changed
    /// before their stamp was recorded.
    pub(crate) fn changed(&self) -> Vec<&Path> {
        (self.stamps.iter())
            .filter(|(p, s)| self.dirty.contains(*p) || stamp(p) != **s)
            .map(|(p, _)| p.as_path())
            .collect()
    }
}

/// The entry first, then every file the build reported, each once.
pub(crate) fn watch_list(entry: &Path, reported: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = BTreeSet::new();
    std::iter::once(entry)
        .chain(reported.iter().map(PathBuf::as_path))
        .filter(|p| seen.insert(p.to_path_buf()))
        .map(Path::to_path_buf)
        .collect()
}

/// The directories holding `files`: a save that renames a new file over
/// an old one is an event on the directory.
pub(crate) fn parent_dirs(files: &[PathBuf]) -> BTreeSet<PathBuf> {
    files
        .iter()
        .filter_map(|f| f.parent())
        .map(Path::to_path_buf)
        .collect()
}

/// The directories to watch for `files`: each one's parent, or while
/// that is gone its nearest ancestor that is a directory, where the
/// parent's return is an event. `gone` pairs each missing parent with
/// the ancestor standing in for it.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Dirs {
    pub(crate) watch: BTreeSet<PathBuf>,
    pub(crate) gone: Vec<(PathBuf, PathBuf)>,
}

pub(crate) fn watch_dirs(files: &[PathBuf]) -> Dirs {
    let mut dirs = Dirs::default();
    for parent in parent_dirs(files) {
        let mut at = parent.as_path();
        while !at.is_dir() {
            match at.parent() {
                Some(up) => at = up,
                None => break,
            }
        }
        if at != parent {
            dirs.gone.push((parent.clone(), at.to_path_buf()));
        }
        dirs.watch.insert(at.to_path_buf());
    }
    dirs
}

/// An editor's save is a burst: a write to a temporary file, a rename,
/// often a second save from a formatter. 20 ms of quiet is longer than
/// the gaps inside one save and shorter than a rebuild is noticeable;
/// a stream of writes that never goes quiet (a checkout of many files)
/// still rebuilds after 200 ms, and again for what it wrote after.
pub(crate) const QUIET: Duration = Duration::from_millis(20);
pub(crate) const CAP: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub(crate) struct Debounce {
    quiet: Duration,
    cap: Duration,
    /// the first and the latest event of the burst being held
    burst: Option<(Instant, Instant)>,
}

impl Debounce {
    pub(crate) fn new(quiet: Duration, cap: Duration) -> Self {
        Debounce {
            quiet,
            cap,
            burst: None,
        }
    }

    pub(crate) fn note(&mut self, now: Instant) {
        self.burst = Some(match self.burst {
            Some((first, _)) => (first, now),
            None => (now, now),
        });
    }

    /// When the burst held is due: `quiet` after its latest event, and
    /// never later than `cap` after its first.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        let (first, last) = self.burst?;
        Some((last + self.quiet).min(first + self.cap))
    }

    /// Whether the burst is due at `now`; a due burst is let go.
    pub(crate) fn take_due(&mut self, now: Instant) -> bool {
        match self.deadline() {
            Some(d) if d <= now => {
                self.burst = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tr-watch-set-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn one_event_is_due_after_the_quiet_window() {
        let t = Instant::now();
        let mut d = Debounce::new(20 * MS, 200 * MS);
        assert_eq!(d.deadline(), None);
        d.note(t);
        assert!(!d.take_due(t + 19 * MS));
        assert!(d.take_due(t + 20 * MS));
        assert_eq!(d.deadline(), None, "a burst is let go once");
    }

    #[test]
    fn a_burst_of_writes_is_one_rebuild() {
        let t = Instant::now();
        let mut d = Debounce::new(20 * MS, 200 * MS);
        for i in 0..5 {
            d.note(t + i * 10 * MS);
            assert!(!d.take_due(t + i * 10 * MS + 5 * MS));
        }
        assert_eq!(d.deadline(), Some(t + 60 * MS));
        assert!(d.take_due(t + 60 * MS));
    }

    #[test]
    fn writes_that_never_go_quiet_are_due_at_the_cap() {
        let t = Instant::now();
        let mut d = Debounce::new(20 * MS, 200 * MS);
        for i in 0..30 {
            d.note(t + i * 10 * MS);
        }
        assert_eq!(d.deadline(), Some(t + 200 * MS));
        assert!(d.take_due(t + 290 * MS));
    }

    #[test]
    fn the_entry_leads_and_each_file_is_listed_once() {
        let e = PathBuf::from("/p/x.ts");
        let y = PathBuf::from("/p/y.ts");
        let z = PathBuf::from("/q/z.ts");
        let list = watch_list(&e, &[y.clone(), e.clone(), z.clone(), y.clone()]);
        assert_eq!(list, [e, y, z.clone()]);
        let dirs: Vec<_> = parent_dirs(&list).into_iter().collect();
        assert_eq!(dirs, [PathBuf::from("/p"), PathBuf::from("/q")]);
    }

    #[test]
    fn a_missing_directory_is_watched_through_its_nearest_ancestor() {
        let d = dir("dirs");
        let x = d.join("x.ts");
        let deep = d.join("a/b/y.ts");
        let dirs = watch_dirs(&[x, deep]);
        assert_eq!(
            dirs.watch.into_iter().collect::<Vec<_>>(),
            std::slice::from_ref(&d)
        );
        assert_eq!(dirs.gone, [(d.join("a/b"), d.clone())]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_in_place_write_and_a_rename_over_are_changes() {
        let d = dir("change");
        let (x, y) = (d.join("x.ts"), d.join("y.ts"));
        std::fs::write(&x, "1").unwrap();
        std::fs::write(&y, "1").unwrap();
        let snap = Snapshot::take(&[x.clone(), y.clone()]);
        assert!(snap.changed().is_empty());
        // a write to a file next to them is not
        std::fs::write(d.join(".x.ts.swp"), "junk").unwrap();
        assert!(snap.changed().is_empty());
        std::fs::write(&x, "22").unwrap();
        let tmp = d.join("y.ts.tmp");
        std::fs::write(&tmp, "1").unwrap();
        std::fs::rename(&tmp, &y).unwrap();
        assert_eq!(snap.changed(), [x.as_path(), y.as_path()]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_new_import_joins_and_a_dropped_one_leaves() {
        let d = dir("retarget");
        let (x, y, z) = (d.join("x.ts"), d.join("y.ts"), d.join("z.ts"));
        for f in [&x, &y, &z] {
            std::fs::write(f, "1").unwrap();
        }
        let first = Snapshot::take(&watch_list(&x, std::slice::from_ref(&y)));
        // as in a watch, the build starts a quiet window after the writes
        std::thread::sleep(QUIET);
        let started = SystemTime::now();
        // x changes while the build that dropped y and added z runs
        std::fs::write(&x, "22").unwrap();
        let next = first.retarget(&watch_list(&x, std::slice::from_ref(&z)), started);
        assert_eq!(next.stamps.keys().collect::<Vec<_>>(), [&x, &z]);
        assert_eq!(next.changed(), [x.as_path()], "x keeps its old stamp");
        // y is no longer watched; z is
        std::fs::write(&y, "22").unwrap();
        std::fs::write(&z, "22").unwrap();
        assert_eq!(next.changed(), [x.as_path(), z.as_path()]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    // z was written while the build that first imports it ran, maybe
    // after the build read it, and before the build reported it
    #[test]
    fn a_new_import_written_during_its_build_is_a_change() {
        let d = dir("during");
        let (x, z) = (d.join("x.ts"), d.join("z.ts"));
        std::fs::write(&x, "1").unwrap();
        std::fs::write(&z, "1").unwrap();
        let first = Snapshot::take(std::slice::from_ref(&x));
        let started = SystemTime::now();
        std::thread::sleep(2 * MS);
        std::fs::write(&z, "22").unwrap();
        let next = first.retarget(&watch_list(&x, std::slice::from_ref(&z)), started);
        assert_eq!(next.changed(), [z.as_path()]);
        // written before the build started, it was read as it is now
        std::thread::sleep(QUIET);
        let next = first.retarget(&watch_list(&x, std::slice::from_ref(&z)), SystemTime::now());
        assert!(next.changed().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_deleted_file_is_a_change_and_so_is_its_return() {
        let d = dir("delete");
        let x = d.join("x.ts");
        std::fs::write(&x, "1").unwrap();
        let snap = Snapshot::take(std::slice::from_ref(&x));
        std::fs::remove_file(&x).unwrap();
        assert_eq!(snap.changed(), [x.as_path()]);
        let gone = Snapshot::take(std::slice::from_ref(&x));
        assert!(gone.changed().is_empty());
        std::fs::write(&x, "1").unwrap();
        assert_eq!(gone.changed(), [x.as_path()]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
