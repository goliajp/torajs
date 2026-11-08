//! Darwin: one kqueue; an `EVFILT_VNODE` knote on each watched file
//! (an in-place write) and on each directory holding one (a rename
//! over it, its deletion or return), and `EVFILT_READ` on the pipes a
//! wait is handed.

use std::collections::BTreeSet;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::raw::{c_char, c_int, c_void};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::{Notices, Wake};

#[repr(C)]
#[derive(Clone, Copy)]
struct Kevent {
    ident: usize,
    filter: i16,
    flags: u16,
    fflags: u32,
    data: isize,
    udata: *mut c_void,
}

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Rlimit {
    cur: u64,
    max: u64,
}

const EVFILT_READ: i16 = -1;
const EVFILT_VNODE: i16 = -4;
const EV_ADD: u16 = 0x1;
const EV_ERROR: u16 = 0x4000;
const EV_CLEAR: u16 = 0x20;
const NOTE_DELETE: u32 = 0x1;
const NOTE_WRITE: u32 = 0x2;
const NOTE_EXTEND: u32 = 0x4;
const NOTE_ATTRIB: u32 = 0x8;
const NOTE_RENAME: u32 = 0x20;
const NOTE_REVOKE: u32 = 0x40;
// open for event notification only: no read access is taken and the
// volume can still be unmounted
const O_EVTONLY: i32 = 0x8000;
const EINTR: i32 = 4;
const RLIMIT_NOFILE: c_int = 8;

// Darwin's RTLD_DEFAULT
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// The libc entries only a watch calls, looked up when a watcher is
/// made. Declared as imports they would be bound at every launch of
/// tr, `tr build` included: dyld spends tens of thousands of
/// instructions on each symbol tr does not otherwise import.
#[derive(Clone, Copy)]
struct Libc {
    kqueue: unsafe extern "C" fn() -> c_int,
    kevent: unsafe extern "C" fn(
        c_int,
        *const Kevent,
        c_int,
        *mut Kevent,
        c_int,
        *const Timespec,
    ) -> c_int,
    getrlimit: unsafe extern "C" fn(c_int, *mut Rlimit) -> c_int,
    setrlimit: unsafe extern "C" fn(c_int, *const Rlimit) -> c_int,
    sysctlbyname:
        unsafe extern "C" fn(*const c_char, *mut c_void, *mut usize, *mut c_void, usize) -> c_int,
}

impl Libc {
    fn load() -> io::Result<Self> {
        // each type is the C declaration of the symbol it is read as
        unsafe {
            Ok(Libc {
                kqueue: sym(c"kqueue")?,
                kevent: sym(c"kevent")?,
                getrlimit: sym(c"getrlimit")?,
                setrlimit: sym(c"setrlimit")?,
                sysctlbyname: sym(c"sysctlbyname")?,
            })
        }
    }
}

/// The address of the function `name` as `F`, a function pointer type
/// that must match its C declaration.
unsafe fn sym<F: Copy>(name: &std::ffi::CStr) -> io::Result<F> {
    debug_assert_eq!(size_of::<F>(), size_of::<*mut c_void>());
    let p = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
    if p.is_null() {
        return Err(io::Error::other(format!("no {}", name.to_string_lossy())));
    }
    Ok(unsafe { std::mem::transmute_copy::<*mut c_void, F>(&p) })
}

fn change(ident: usize, filter: i16, flags: u16, fflags: u32) -> Kevent {
    Kevent {
        ident,
        filter,
        flags,
        fflags,
        data: 0,
        udata: std::ptr::null_mut(),
    }
}

/// Each watched file and directory holds an open fd, and the soft
/// limit on them starts at 256. It is raised to the most this process
/// may have: the hard limit (often `RLIM_INFINITY`) capped at
/// `kern.maxfilesperproc`, since setrlimit refuses a soft limit above
/// that. The limit as it was comes back for each run to restore.
fn raise_open_files(libc: &Libc) -> io::Result<Rlimit> {
    let mut old = Rlimit { cur: 0, max: 0 };
    if unsafe { (libc.getrlimit)(RLIMIT_NOFILE, &mut old) } == -1 {
        return Err(io::Error::last_os_error());
    }
    let mut per_proc: c_int = 0;
    let mut len = size_of::<c_int>();
    let name = c"kern.maxfilesperproc";
    let got = unsafe {
        (libc.sysctlbyname)(
            name.as_ptr(),
            (&raw mut per_proc).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if got == -1 {
        return Err(io::Error::last_os_error());
    }
    let cur = old.max.min(per_proc.max(0) as u64);
    if cur > old.cur {
        let new = Rlimit { cur, max: old.max };
        if unsafe { (libc.setrlimit)(RLIMIT_NOFILE, &new) } == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(old)
}

pub(crate) struct Watcher {
    libc: Libc,
    kq: OwnedFd,
    /// the open watched files and directories; closing one drops its knote
    held: Vec<File>,
    /// the open-file limit the process started with, for each run
    limit: Option<Rlimit>,
    notices: Notices,
    /// some watched file's directory is gone and an ancestor stands in
    stand_ins: bool,
    /// the directories the last pass watched
    dirs: BTreeSet<PathBuf>,
}

impl Watcher {
    pub(crate) fn new() -> io::Result<Self> {
        let libc = Libc::load()?;
        let kq = unsafe { (libc.kqueue)() };
        if kq == -1 {
            return Err(io::Error::last_os_error());
        }
        // left as it was, the files past the limit fail to open and
        // each is reported as it does
        let limit = raise_open_files(&libc)
            .inspect_err(|e| eprintln!("tr watch: cannot raise the open file limit: {e}"))
            .ok();
        Ok(Watcher {
            libc,
            kq: unsafe { OwnedFd::from_raw_fd(kq) },
            held: Vec::new(),
            limit,
            notices: Notices::default(),
            stand_ins: false,
            dirs: BTreeSet::new(),
        })
    }

    /// The run's process starts with the open-file limit `tr run`'s
    /// would have.
    pub(crate) fn prepare_child(&self, cmd: &mut Command) {
        let Some(old) = self.limit else {
            return;
        };
        let setrlimit = self.libc.setrlimit;
        let restore = move || {
            // lowering a soft limit is always allowed
            if unsafe { setrlimit(RLIMIT_NOFILE, &old) } == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        };
        // only setrlimit runs between fork and exec
        unsafe { cmd.pre_exec(restore) };
    }

    /// Whether a watched file's directory is missing, so a watch pass
    /// after it returns is needed to watch it again.
    pub(crate) fn has_stand_ins(&self) -> bool {
        self.stand_ins
    }

    /// Watch exactly `files` and their directories, each at the inode
    /// its path names now. A path naming nothing is left to its
    /// directory's events; a directory naming nothing, to its nearest
    /// existing ancestor's. Says whether the directories watched are
    /// not the previous pass's.
    pub(crate) fn watch(&mut self, files: &[PathBuf]) -> io::Result<bool> {
        let dirs = crate::watch_set::watch_dirs(files);
        let moved = dirs.watch != self.dirs;
        self.notices.begin();
        for (dir, at) in &dirs.gone {
            self.notices.dir_gone(dir, at);
        }
        let mut held = Vec::new();
        for path in files.iter().chain(&dirs.watch) {
            let opened = File::options()
                .read(true)
                .custom_flags(O_EVTONLY)
                .open(path);
            match opened {
                Ok(f) => held.push(f),
                Err(e) => self.notices.cannot_watch(path, &e),
            }
        }
        self.notices.end();
        self.stand_ins = !dirs.gone.is_empty();
        let fflags =
            NOTE_DELETE | NOTE_WRITE | NOTE_EXTEND | NOTE_ATTRIB | NOTE_RENAME | NOTE_REVOKE;
        let changes: Vec<Kevent> = (held.iter())
            .map(|f| {
                change(
                    f.as_raw_fd() as usize,
                    EVFILT_VNODE,
                    EV_ADD | EV_CLEAR,
                    fflags,
                )
            })
            .collect();
        self.submit(&changes, &mut [], None)?;
        self.held = held;
        self.dirs = dirs.watch;
        Ok(moved)
    }

    /// Block until a watched path moves, one of `fds` can be read, or
    /// `timeout` passes. An interrupting signal returns an empty wake.
    pub(crate) fn wait(&mut self, fds: &[RawFd], timeout: Option<Duration>) -> io::Result<Wake> {
        let changes: Vec<Kevent> = (fds.iter())
            .map(|&fd| change(fd as usize, EVFILT_READ, EV_ADD, 0))
            .collect();
        let mut events = [change(0, 0, 0, 0); 32];
        let n = match self.submit(&changes, &mut events, timeout) {
            Ok(n) => n,
            Err(e) if e.raw_os_error() == Some(EINTR) => 0,
            Err(e) => return Err(e),
        };
        let mut wake = Wake::default();
        for ev in &events[..n] {
            if ev.flags & EV_ERROR != 0 {
                continue;
            }
            match ev.filter {
                EVFILT_VNODE => wake.fs = true,
                EVFILT_READ => wake.ready.push(ev.ident as RawFd),
                _ => {}
            }
        }
        Ok(wake)
    }

    fn submit(
        &self,
        changes: &[Kevent],
        events: &mut [Kevent],
        timeout: Option<Duration>,
    ) -> io::Result<usize> {
        let ts = timeout.map(|t| Timespec {
            tv_sec: t.as_secs() as i64,
            tv_nsec: i64::from(t.subsec_nanos()),
        });
        let n = unsafe {
            (self.libc.kevent)(
                self.kq.as_raw_fd(),
                changes.as_ptr(),
                changes.len() as c_int,
                events.as_mut_ptr(),
                events.len() as c_int,
                ts.as_ref()
                    .map_or(std::ptr::null(), |t| t as *const Timespec),
            )
        };
        if n == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(n as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::{RLIMIT_NOFILE, Rlimit};

    // the limit a watch needs is in place once a watcher exists, and a
    // run's process gets the old one back
    #[test]
    fn the_open_file_limit_is_raised_and_a_run_gets_the_old_one() {
        let w = super::Watcher::new().unwrap();
        let old = w.limit.expect("raised");
        let mut now = Rlimit { cur: 0, max: 0 };
        assert_eq!(unsafe { (w.libc.getrlimit)(RLIMIT_NOFILE, &mut now) }, 0);
        assert!(now.cur >= old.cur && now.cur > 256, "{now:?} from {old:?}");
        let mut cmd = std::process::Command::new("/bin/sh");
        cmd.args(["-c", "ulimit -n"]);
        w.prepare_child(&mut cmd);
        let out = cmd.output().unwrap();
        let shown = String::from_utf8(out.stdout).unwrap();
        let want = if old.cur == u64::MAX >> 1 {
            "unlimited".to_string()
        } else {
            old.cur.to_string()
        };
        assert_eq!(shown.trim(), want);
    }
}
