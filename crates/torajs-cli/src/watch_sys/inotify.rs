//! Linux: one inotify instance watching the directories that hold the
//! watched files (a directory watch reports writes to its entries and
//! renames over them by name, so a new inode needs no new watch), and
//! `poll` over it and the pipes a wait is handed.

use std::collections::BTreeSet;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::raw::{c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::time::Duration;

use super::{Notices, Wake};

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

const POLLIN: i16 = 0x1;
const POLLERR: i16 = 0x8;
const POLLHUP: i16 = 0x10;
const IN_NONBLOCK: c_int = 0o4000;
const IN_CLOEXEC: c_int = 0o2000000;
const IN_MODIFY: u32 = 0x2;
const IN_ATTRIB: u32 = 0x4;
const IN_CLOSE_WRITE: u32 = 0x8;
const IN_MOVED_FROM: u32 = 0x40;
const IN_MOVED_TO: u32 = 0x80;
const IN_CREATE: u32 = 0x100;
const IN_DELETE: u32 = 0x200;
const IN_DELETE_SELF: u32 = 0x400;
const IN_MOVE_SELF: u32 = 0x800;
const IN_ONLYDIR: u32 = 0x0100_0000;
const EINTR: i32 = 4;

unsafe extern "C" {
    fn inotify_init1(flags: c_int) -> c_int;
    fn inotify_add_watch(fd: c_int, path: *const c_char, mask: u32) -> c_int;
    fn poll(fds: *mut PollFd, nfds: u64, timeout: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, n: usize) -> isize;
}

pub(crate) struct Watcher {
    fd: OwnedFd,
    notices: Notices,
    /// some watched file's directory is gone and an ancestor stands in
    stand_ins: bool,
    /// the directories the last pass watched
    dirs: BTreeSet<PathBuf>,
}

fn instance() -> io::Result<OwnedFd> {
    let fd = unsafe { inotify_init1(IN_NONBLOCK | IN_CLOEXEC) };
    if fd == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

impl Watcher {
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Watcher {
            fd: instance()?,
            notices: Notices::default(),
            stand_ins: false,
            dirs: BTreeSet::new(),
        })
    }

    /// Directory watches hold no fd per file, so the open-file limit
    /// needs no change for a run to put back.
    pub(crate) fn prepare_child(&self, _cmd: &mut std::process::Command) {}

    /// Whether a watched file's directory is missing, so a watch pass
    /// after it returns is needed to watch it again.
    pub(crate) fn has_stand_ins(&self) -> bool {
        self.stand_ins
    }

    /// Watch the directories of exactly `files`, or for one that is
    /// gone its nearest existing ancestor; a fresh instance, so a
    /// directory no longer holding a watched file stops waking. Says
    /// whether the directories watched are not the previous pass's.
    pub(crate) fn watch(&mut self, files: &[PathBuf]) -> io::Result<bool> {
        let fd = instance()?;
        let mask = IN_MODIFY
            | IN_ATTRIB
            | IN_CLOSE_WRITE
            | IN_MOVED_FROM
            | IN_MOVED_TO
            | IN_CREATE
            | IN_DELETE
            | IN_DELETE_SELF
            | IN_MOVE_SELF
            | IN_ONLYDIR;
        let dirs = crate::watch_set::watch_dirs(files);
        self.notices.begin();
        for (dir, at) in &dirs.gone {
            self.notices.dir_gone(dir, at);
        }
        for dir in &dirs.watch {
            let mut c = dir.as_os_str().as_bytes().to_vec();
            c.push(0);
            if unsafe { inotify_add_watch(fd.as_raw_fd(), c.as_ptr().cast(), mask) } == -1 {
                self.notices.cannot_watch(dir, &io::Error::last_os_error());
            }
        }
        self.notices.end();
        self.stand_ins = !dirs.gone.is_empty();
        self.fd = fd;
        let moved = dirs.watch != self.dirs;
        self.dirs = dirs.watch;
        Ok(moved)
    }

    /// Block until a watched directory reports, one of `fds` can be
    /// read, or `timeout` passes. An interrupting signal returns an
    /// empty wake.
    pub(crate) fn wait(&mut self, fds: &[RawFd], timeout: Option<Duration>) -> io::Result<Wake> {
        let mut polls: Vec<PollFd> = std::iter::once(self.fd.as_raw_fd())
            .chain(fds.iter().copied())
            .map(|fd| PollFd {
                fd,
                events: POLLIN,
                revents: 0,
            })
            .collect();
        let ms = timeout.map_or(-1, |t| {
            t.as_micros().div_ceil(1000).min(i32::MAX as u128) as c_int
        });
        let n = unsafe { poll(polls.as_mut_ptr(), polls.len() as u64, ms) };
        let mut wake = Wake::default();
        if n == -1 {
            let e = io::Error::last_os_error();
            return if e.raw_os_error() == Some(EINTR) {
                Ok(wake)
            } else {
                Err(e)
            };
        }
        let ready = |p: &PollFd| p.revents & (POLLIN | POLLERR | POLLHUP) != 0;
        if ready(&polls[0]) {
            wake.fs = true;
            self.drain();
        }
        wake.ready = polls[1..]
            .iter()
            .filter(|p| ready(p))
            .map(|p| p.fd)
            .collect();
        Ok(wake)
    }

    /// The events themselves are not read for their names: the watch
    /// loop compares stamps.
    fn drain(&self) {
        let mut buf = [0u8; 4096];
        while unsafe { read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
    }
}
