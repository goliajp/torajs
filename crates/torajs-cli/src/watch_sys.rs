//! The kernel side of `tr watch`: file events (kqueue `EVFILT_VNODE` on
//! Darwin, inotify on Linux) and readiness of the few pipes the watch
//! loop also waits on, in one blocking wait; plus the process calls
//! std does not give (a signal other than `SIGKILL`, an inheritable
//! pipe end, a handler that turns a signal into a readable byte).

use std::collections::BTreeSet;
use std::io::{self, PipeReader, PipeWriter};
use std::os::fd::{AsRawFd, RawFd};
use std::os::raw::{c_int, c_void};
use std::sync::atomic::{AtomicI32, Ordering};

#[cfg(target_os = "linux")]
mod inotify;
#[cfg(target_os = "macos")]
mod kqueue;
#[cfg(target_os = "linux")]
pub(crate) use inotify::Watcher;
#[cfg(target_os = "macos")]
pub(crate) use kqueue::Watcher;

pub(crate) const SIGINT: c_int = 2;
pub(crate) const SIGTERM: c_int = 15;
#[cfg(target_os = "macos")]
pub(crate) const SIGCHLD: c_int = 20;
#[cfg(target_os = "linux")]
pub(crate) const SIGCHLD: c_int = 17;
const F_SETFD: c_int = 2;
const F_GETFL: c_int = 3;
const F_SETFL: c_int = 4;
const FD_CLOEXEC: c_int = 1;
#[cfg(target_os = "macos")]
const O_NONBLOCK: c_int = 0x4;
#[cfg(target_os = "linux")]
const O_NONBLOCK: c_int = 0o4000;
const ENOENT: i32 = 2;

unsafe extern "C" {
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn signal(sig: c_int, handler: usize) -> usize;
    fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
    #[cfg(target_os = "macos")]
    fn __error() -> *mut c_int;
    #[cfg(target_os = "linux")]
    fn __errno_location() -> *mut c_int;
}

fn errno_slot() -> *mut c_int {
    #[cfg(target_os = "macos")]
    return unsafe { __error() };
    #[cfg(target_os = "linux")]
    return unsafe { __errno_location() };
}

/// What one wait saw: a watched file or directory moved, and which of
/// the pipes handed in can be read (or are at end of file).
#[derive(Debug, Default)]
pub(crate) struct Wake {
    pub(crate) fs: bool,
    pub(crate) ready: Vec<RawFd>,
}

/// The lines about paths that cannot be watched as asked, each printed
/// once while it holds: one watch pass collects its lines between
/// `begin` and `end`, and a line an earlier pass printed is printed
/// again only after a pass that went without it.
#[derive(Debug, Default)]
pub(crate) struct Notices {
    shown: BTreeSet<String>,
    now: BTreeSet<String>,
}

impl Notices {
    pub(crate) fn begin(&mut self) {
        self.now.clear();
    }

    pub(crate) fn note(&mut self, line: String) {
        if !self.shown.contains(&line) {
            eprintln!("{line}");
        }
        self.now.insert(line);
    }

    /// A path that cannot be opened for watching; one that names
    /// nothing is not news (its directory reports its return).
    pub(crate) fn cannot_watch(&mut self, path: &std::path::Path, e: &io::Error) {
        if e.raw_os_error() != Some(ENOENT) {
            self.note(format!("tr watch: cannot watch {}: {e}", path.display()));
        }
    }

    /// A watched file whose directory is gone: its nearest existing
    /// ancestor is watched instead, which sees the directory return.
    pub(crate) fn dir_gone(&mut self, dir: &std::path::Path, ancestor: &std::path::Path) {
        self.note(format!(
            "tr watch: {} is gone, watching {} for it to return",
            dir.display(),
            ancestor.display()
        ));
    }

    pub(crate) fn end(&mut self) {
        self.shown = std::mem::take(&mut self.now);
    }
}

pub(crate) fn send_signal(pid: u32, sig: c_int) {
    // the child is ours and reaped only after this, so the pid is live
    // or a zombie; either way there is nothing to report
    unsafe { kill(pid as c_int, sig) };
}

/// A pipe whose write end a child inherits (std opens both ends
/// close-on-exec).
pub(crate) fn inheritable_pipe() -> io::Result<(PipeReader, PipeWriter)> {
    let (r, w) = io::pipe()?;
    if unsafe { fcntl(w.as_raw_fd(), F_SETFD, 0 as c_int) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok((r, w))
}

/// Marks an inherited fd close-on-exec, so nothing its holder starts
/// keeps it open.
pub(crate) fn close_on_exec(fd: RawFd) -> io::Result<()> {
    if unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn set_nonblocking(fd: RawFd) -> io::Result<()> {
    let flags = unsafe { fcntl(fd, F_GETFL) };
    if flags == -1 || unsafe { fcntl(fd, F_SETFL, flags | O_NONBLOCK) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

static SIGNAL_PIPE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_signal(sig: c_int) {
    // the interrupted code may read errno right after this returns
    let slot = errno_slot();
    let saved = unsafe { *slot };
    let byte = sig as u8;
    let fd = SIGNAL_PIPE.load(Ordering::Relaxed);
    // the end is non-blocking: a full pipe already has bytes to wake on
    unsafe { write(fd, (&raw const byte).cast(), 1) };
    unsafe { *slot = saved };
}

/// From here on `SIGINT`, `SIGTERM` and `SIGCHLD` each write their
/// number as one byte to the returned pipe, and the first two no longer
/// end the process. The write end stays open for the life of the
/// process; a run's child gets the default handlers back at exec.
pub(crate) fn signals_to_pipe() -> io::Result<PipeReader> {
    let (r, w) = io::pipe()?;
    set_nonblocking(w.as_raw_fd())?;
    SIGNAL_PIPE.store(w.as_raw_fd(), Ordering::Relaxed);
    std::mem::forget(w);
    for sig in [SIGINT, SIGTERM, SIGCHLD] {
        unsafe { signal(sig, on_signal as extern "C" fn(c_int) as usize) };
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::Watcher;
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::Duration;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tr-watch-sys-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Waits until a file event arrives, two seconds at most.
    fn saw_fs(w: &mut Watcher) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return false;
            }
            if w.wait(&[], Some(left)).unwrap().fs {
                return true;
            }
        }
    }

    #[test]
    fn quiet_files_time_out_and_a_write_wakes() {
        let d = dir("write");
        let x = d.join("x.ts");
        std::fs::write(&x, "1").unwrap();
        let mut w = Watcher::new().unwrap();
        w.watch(std::slice::from_ref(&x)).unwrap();
        let wake = w.wait(&[], Some(Duration::from_millis(50))).unwrap();
        assert!(!wake.fs);
        std::fs::OpenOptions::new()
            .append(true)
            .open(&x)
            .unwrap()
            .write_all(b"2")
            .unwrap();
        assert!(saw_fs(&mut w));
        std::fs::remove_dir_all(&d).unwrap();
    }

    // an editor's save: a new file renamed over the watched one, then a
    // write to the new inode once it is watched again
    #[test]
    fn a_rename_over_wakes_and_the_new_inode_is_watched() {
        let d = dir("rename");
        let x = d.join("x.ts");
        std::fs::write(&x, "1").unwrap();
        let mut w = Watcher::new().unwrap();
        w.watch(std::slice::from_ref(&x)).unwrap();
        let tmp = d.join("x.ts.tmp");
        std::fs::write(&tmp, "2").unwrap();
        std::fs::rename(&tmp, &x).unwrap();
        assert!(saw_fs(&mut w));
        w.watch(std::slice::from_ref(&x)).unwrap();
        while w.wait(&[], Some(Duration::from_millis(50))).unwrap().fs {}
        std::fs::write(&x, "3").unwrap();
        assert!(saw_fs(&mut w));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_pipe_handed_in_wakes_when_written_and_at_end() {
        let d = dir("pipe");
        let mut w = Watcher::new().unwrap();
        w.watch(&[d.join("x.ts")]).unwrap();
        let (r, mut wr) = std::io::pipe().unwrap();
        let fd = std::os::fd::AsRawFd::as_raw_fd(&r);
        let wake = w.wait(&[fd], Some(Duration::from_millis(50))).unwrap();
        assert!(wake.ready.is_empty());
        wr.write_all(b"a").unwrap();
        drop(wr);
        let wake = w.wait(&[fd], Some(Duration::from_secs(2))).unwrap();
        assert_eq!(wake.ready, [fd]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    // the directory of a watched file removed and made again: the
    // ancestor watched meanwhile sees it return, and once watched again
    // a write inside it wakes
    #[test]
    fn a_removed_directory_is_followed_through_its_ancestor() {
        let d = dir("gone");
        let sub = d.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let x = sub.join("x.ts");
        std::fs::write(&x, "1").unwrap();
        let mut w = Watcher::new().unwrap();
        std::fs::remove_dir_all(&sub).unwrap();
        w.watch(std::slice::from_ref(&x)).unwrap();
        assert!(w.has_stand_ins());
        std::fs::create_dir_all(&sub).unwrap();
        assert!(saw_fs(&mut w));
        w.watch(std::slice::from_ref(&x)).unwrap();
        assert!(!w.has_stand_ins());
        std::fs::write(&x, "2").unwrap();
        assert!(saw_fs(&mut w));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
