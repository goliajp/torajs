//! The kernels behind the built-in `child_process` module's
//! synchronous calls. `__torajs_cp_run` starts one program, feeds it
//! its input, collects both of its output streams and waits for it;
//! `__torajs_cp_utf8` decodes the bytes a Latin-1 string spells as
//! UTF-8, for the `Buffer` that `child_process` and `http` hand out. The host side is
//! `torajs_syscall::spawn`.
//!
//! The module's source packs the argument vector and the environment
//! into one string each, every item ended by a NUL: a NUL cannot occur
//! inside an argument or a variable that `execve` takes. The argument
//! vector's string starts with one more item, the `PATH` a name is
//! searched along: the child's own when its environment has one, else
//! the program's.
//!
//! An archive member of its own: every program links the
//! torajs-process member for its argv entry, so code living there
//! costs every build, and these kernels are reached only through the
//! module.

use core::ffi::c_char;

use torajs_abi::str::STR_HDR_SIZE;
use torajs_process::os_str::alloc_str;
use torajs_syscall::spawn::{
    self, Command, EAGAIN, Exit, POLLERR, POLLHUP, POLLIN, POLLNVAL, POLLOUT, PollFd, QuietPipe,
    Stdio,
};
use torajs_syscall::{Errno, close};

#[cfg(not(test))]
unsafe extern "C" {
    /// torajs-str: the WTF-8 spelling of any string cell into
    /// `buf[..cap]`, answering its full length.
    fn __torajs_str_wtf8_into(s: *const u8, buf: *mut u8, cap: u32) -> u32;
    fn __torajs_str_alloc_pooled_enc(len: u64, is_latin1: i64) -> *mut u8;
    fn __torajs_arr_alloc(initial_cap: u64) -> *mut u8;
    fn __torajs_arr_push(arr: *mut u8, val: i64) -> *mut u8;
    /// torajs-io: drain the buffered stdout.
    fn __torajs_io_flush();
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_wtf8_into(_s: *const u8, _buf: *mut u8, _cap: u32) -> u32 {
    panic!("torajs-child-process test stub: __torajs_str_wtf8_into");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_alloc_pooled_enc(_len: u64, _is_latin1: i64) -> *mut u8 {
    panic!("torajs-child-process test stub: __torajs_str_alloc_pooled_enc");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_alloc(_cap: u64) -> *mut u8 {
    panic!("torajs-child-process test stub: __torajs_arr_alloc");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_push(_arr: *mut u8, _val: i64) -> *mut u8 {
    panic!("torajs-child-process test stub: __torajs_arr_push");
}

/// The `flags` bits the module passes. A stream neither piped nor
/// ignored is inherited.
const PIPE: [u32; 3] = [1, 2, 4];
/// Answer the output as Latin-1 strings, one code unit per byte.
const LATIN1_OUT: u32 = 8;
const IGNORE: [u32; 3] = [16, 32, 64];
/// The input is a Latin-1 string whose code units are the bytes.
const LATIN1_IN: u32 = 128;

/// Where a program is searched for when neither the child's
/// environment nor the program's has a `PATH`.
const DEFAULT_PATH: &[u8] = b"/usr/bin:/bin";

/// How one run ended.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// No directory of `PATH` holds an executable of that name.
    NotFound,
    /// The program could not be started at `path`.
    Failed { errno: i32, path: Vec<u8> },
    Done {
        pid: i32,
        exit: Exit,
        out: Vec<u8>,
        err: Vec<u8>,
    },
}

/// Run the program, as `[pid, status, signal, errno, code,
/// description, path, stdout, stderr]`, all strings. `status` is empty
/// for a program a signal ended, `signal` empty for one that exited or
/// whose signal has no name (Linux's real-time signals);
/// `errno` is empty when it started. A program not found leaves `path`
/// empty.
///
/// # Safety
/// `argv`, `env`, `cwd` and `input` are live string cells; the string
/// and array runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_cp_run(
    argv: *const u8,
    env: *const u8,
    cwd: *const u8,
    input: *const u8,
    flags: f64,
) -> *mut u8 {
    let flags = flags as u32;
    let input = unsafe {
        if flags & LATIN1_IN != 0 {
            latin1_bytes(input)
        } else {
            wtf8(input)
        }
    };
    let (argv, env, mut cwd) = unsafe { (wtf8(argv), wtf8(env), wtf8(cwd)) };
    if !cwd.is_empty() {
        cwd.push(0);
    }
    let outcome = run(&argv, &env, &cwd, &input, flags);
    unsafe { answer(outcome, flags & LATIN1_OUT != 0) }
}

/// The bytes the code units of a Latin-1 string spell, decoded as
/// UTF-8 with the lossy rule `Buffer.prototype.toString` applies.
///
/// # Safety
/// `raw` is a live string cell; the string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_cp_utf8(raw: *const u8) -> *mut u8 {
    unsafe { alloc_str(&latin1_bytes(raw)) }
}

/// Drain the program's buffered stdout. The tests link no I/O runtime
/// and buffer nothing.
#[cfg(not(test))]
fn flush_stdout() {
    unsafe { __torajs_io_flush() };
}

#[cfg(test)]
fn flush_stdout() {}

/// A string's WTF-8 spelling.
unsafe fn wtf8(s: *const u8) -> Vec<u8> {
    let len = unsafe { __torajs_str_wtf8_into(s, core::ptr::null_mut(), 0) };
    let mut out = vec![0u8; len as usize];
    unsafe { __torajs_str_wtf8_into(s, out.as_mut_ptr(), len) };
    out
}

/// A string's code units, each cut to its low byte, as Node's `latin1`
/// encoding writes them.
unsafe fn latin1_bytes(s: *const u8) -> Vec<u8> {
    let spelled = unsafe { wtf8(s) };
    let mut out = Vec::with_capacity(spelled.len());
    let mut at = 0;
    while let Some(&lead) = spelled.get(at) {
        // the code point's length from its lead byte; WTF-8 is well formed
        let (len, mut cp) = match lead {
            0x00..=0x7F => (1, lead as u32),
            0xC0..=0xDF => (2, (lead & 0x1F) as u32),
            0xE0..=0xEF => (3, (lead & 0x0F) as u32),
            _ => (4, (lead & 0x07) as u32),
        };
        for &b in spelled.iter().skip(at + 1).take(len - 1) {
            cp = (cp << 6) | (b & 0x3F) as u32;
        }
        out.push(cp as u8);
        at += len;
    }
    out
}

/// The items of a packed string, each ended by a NUL, as pointers into
/// `packed` followed by a null pointer.
fn items(packed: &[u8]) -> Vec<*const c_char> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &b) in packed.iter().enumerate() {
        if b == 0 {
            out.push(packed[start..].as_ptr().cast());
            start = i + 1;
        }
    }
    out.push(core::ptr::null());
    out
}

/// The file to start for `file`, NUL-terminated: `file` itself when it
/// holds a `/`, else the first executable `dir/file` along `path` (an
/// empty entry is the working directory).
fn resolve(file: &[u8], path: &[u8], executable: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    if file.contains(&b'/') {
        return Some([file, b"\0"].concat());
    }
    for dir in path.split(|&b| b == b':') {
        let dir: &[u8] = if dir.is_empty() { b"." } else { dir };
        let candidate = [dir, b"/", file, b"\0"].concat();
        if executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(candidate: &[u8]) -> bool {
    core::ffi::CStr::from_bytes_with_nul(candidate).is_ok_and(spawn::executable)
}

/// `packed` is the search path, then the argument vector: see the
/// module doc.
fn run(packed: &[u8], env: &[u8], cwd: &[u8], input: &[u8], flags: u32) -> Outcome {
    let at = packed
        .iter()
        .position(|&b| b == 0)
        .map_or(packed.len(), |i| i + 1);
    let (search, argv) = packed.split_at(at);
    let search = search.strip_suffix(b"\0").unwrap_or(search);
    let search = if search.is_empty() {
        DEFAULT_PATH
    } else {
        search
    };
    let file = argv.split(|&b| b == 0).next().unwrap_or_default();
    let Some(path) = resolve(file, search, is_executable) else {
        return Outcome::NotFound;
    };
    let failed = |Errno(errno): Errno, path: &[u8]| Outcome::Failed {
        errno,
        path: path[..path.len() - 1].to_vec(),
    };
    let streams = match Streams::open(flags) {
        Ok(streams) => streams,
        Err(e) => return failed(e, &path),
    };
    if streams.child.contains(&Stdio::Inherit) {
        // what the program has buffered goes out before the child's own output
        flush_stdout();
    }
    let (argv, envp) = (items(argv), items(env));
    let cmd = Command {
        path: core::ffi::CStr::from_bytes_with_nul(&path).unwrap_or(c""),
        argv: &argv,
        envp: &envp,
        cwd: core::ffi::CStr::from_bytes_with_nul(cwd).ok(),
        stdio: streams.child,
    };
    let spawned = unsafe { spawn::spawn(&cmd) };
    let parent = streams.close_child_side();
    let pid = match spawned {
        Ok(pid) => pid,
        Err(e) => {
            parent.into_iter().filter(|&fd| fd >= 0).for_each(|fd| {
                let _ = close(fd);
            });
            return failed(e, &path);
        }
    };
    let [out, err] = pump(parent, input);
    match spawn::wait(pid) {
        Ok(exit) => Outcome::Done {
            pid,
            exit,
            out,
            err,
        },
        Err(e) => failed(e, &path),
    }
}

/// The descriptors one run hands its child and keeps for itself.
struct Streams {
    child: [Stdio; 3],
    /// The parent's end of each piped stream, -1 for the others.
    parent: [i32; 3],
    /// Descriptors only the child needs, closed once it started.
    child_only: [i32; 4],
}

impl Streams {
    fn open(flags: u32) -> Result<Streams, Errno> {
        let mut s = Streams {
            child: [Stdio::Inherit; 3],
            parent: [-1; 3],
            child_only: [-1; 4],
        };
        for i in 0..3 {
            if flags & PIPE[i] != 0 {
                let [rd, wr] = spawn::pipe().inspect_err(|_| s.close_all())?;
                let (mine, theirs) = if i == 0 { (wr, rd) } else { (rd, wr) };
                s.parent[i] = mine;
                s.child[i] = Stdio::Fd(theirs);
                s.child_only[i] = theirs;
            } else if flags & IGNORE[i] != 0 {
                if s.child_only[3] < 0 {
                    s.child_only[3] = spawn::dev_null().inspect_err(|_| s.close_all())?;
                }
                s.child[i] = Stdio::Fd(s.child_only[3]);
            }
        }
        Ok(s)
    }

    fn close_child_side(self) -> [i32; 3] {
        for fd in self.child_only.into_iter().filter(|&fd| fd >= 0) {
            let _ = close(fd);
        }
        self.parent
    }

    fn close_all(&self) {
        for fd in (self.parent.into_iter().chain(self.child_only)).filter(|&fd| fd >= 0) {
            let _ = close(fd);
        }
    }
}

/// Write `input` to the child's stdin while reading its stdout and
/// stderr, until all three are closed: a child that fills one output
/// pipe while the parent waits on another would never finish. A child
/// that stops reading its input ends the writing, not the process.
fn pump(mut fds: [i32; 3], input: &[u8]) -> [Vec<u8>; 2] {
    let mut outputs = [Vec::new(), Vec::new()];
    if fds[0] >= 0 && input.is_empty() {
        let _ = close(fds[0]);
        fds[0] = -1;
    }
    let _quiet = (fds[0] >= 0).then(|| QuietPipe::new(fds[0]));
    for &fd in fds.iter().filter(|&&fd| fd >= 0) {
        let _ = spawn::set_nonblocking(fd);
    }
    let mut written = 0;
    loop {
        // only the open streams are polled, each at its stream number
        let mut set = [PollFd {
            fd: -1,
            events: 0,
            revents: 0,
        }; 3];
        let mut at = [3usize; 3];
        let mut n = 0;
        for (i, &fd) in fds.iter().enumerate().filter(|(_, fd)| **fd >= 0) {
            let events = if i == 0 { POLLOUT } else { POLLIN };
            set[n] = PollFd {
                fd,
                events,
                revents: 0,
            };
            at[i] = n;
            n += 1;
        }
        if n == 0 {
            break;
        }
        if spawn::poll(&mut set[..n]).is_err() {
            fds.into_iter().filter(|&fd| fd >= 0).for_each(|fd| {
                let _ = close(fd);
            });
            break;
        }
        let ready = |i: usize| set.get(at[i]).map_or(0, |p| p.revents);
        if ready(0) & (POLLOUT | POLLERR | POLLHUP | POLLNVAL) != 0 {
            let rest = &input[written..];
            match unsafe { torajs_syscall::write(fds[0], rest) } {
                Ok(n) => written += n,
                // not ready yet, or interrupted: the next poll comes back here
                Err(Errno(EAGAIN | 4)) => {}
                Err(_) => written = input.len(),
            }
            if written == input.len() {
                let _ = close(fds[0]);
                fds[0] = -1;
            }
        }
        for i in 1..3 {
            if ready(i) != 0 && !drain(fds[i], &mut outputs[i - 1]) {
                let _ = close(fds[i]);
                fds[i] = -1;
            }
        }
    }
    outputs
}

/// Read what `fd` holds into `out`: whether it is still open.
fn drain(fd: i32, out: &mut Vec<u8>) -> bool {
    loop {
        out.reserve(64 * 1024);
        let spare = out.spare_capacity_mut();
        let buf =
            unsafe { core::slice::from_raw_parts_mut(spare.as_mut_ptr().cast(), spare.len()) };
        match unsafe { torajs_syscall::read(fd, buf) } {
            Ok(0) => return false,
            Ok(n) => unsafe { out.set_len(out.len() + n) },
            Err(Errno(EAGAIN)) => return true,
            Err(Errno(4)) => {}
            Err(_) => return false,
        }
    }
}

/// The outcome as the module reads it: see [`__torajs_cp_run`].
unsafe fn answer(outcome: Outcome, latin1: bool) -> *mut u8 {
    let (mut pid_buf, mut code_buf) = ([0u8; 12], [0u8; 12]);
    match &outcome {
        Outcome::Done {
            pid,
            exit,
            out,
            err,
        } => {
            let pid = decimal(*pid as i64, &mut pid_buf);
            let (status, signal): (&[u8], &[u8]) = match *exit {
                Exit::Code(code) => (decimal(code as i64, &mut code_buf), b""),
                Exit::Signal(sig) => (b"", spawn::signal_name(sig).unwrap_or("").as_bytes()),
            };
            let head: [&[u8]; 7] = [pid, status, signal, b"", b"", b"", b""];
            unsafe { array(head, [out, err], latin1) }
        }
        Outcome::NotFound => unsafe { failure(2, b"", latin1) },
        Outcome::Failed { errno, path } => unsafe { failure(*errno, path, latin1) },
    }
}

/// A run that never started: pid 0, the errno with its name and
/// description, and the file it tried.
unsafe fn failure(errno: i32, path: &[u8], latin1: bool) -> *mut u8 {
    let mut buf = [0u8; 12];
    let number = decimal(errno as i64, &mut buf);
    let (code, text) = spawn::errno_name(errno).unwrap_or(("UNKNOWN", "unknown error"));
    let head: [&[u8]; 7] = [
        b"0",
        b"",
        b"",
        number,
        code.as_bytes(),
        text.as_bytes(),
        path,
    ];
    unsafe { array(head, [&[], &[]], latin1) }
}

/// Nine owned strings in a fresh array: the first seven decoded as
/// UTF-8, the outputs as `latin1` asks.
unsafe fn array(head: [&[u8]; 7], outputs: [&[u8]; 2], latin1: bool) -> *mut u8 {
    let mut arr = unsafe { __torajs_arr_alloc(9) };
    for text in head {
        arr = unsafe { __torajs_arr_push(arr, alloc_str(text) as i64) };
    }
    for bytes in outputs {
        let s = if latin1 {
            unsafe { latin1_str(bytes) }
        } else {
            unsafe { alloc_str(bytes) }
        };
        arr = unsafe { __torajs_arr_push(arr, s as i64) };
    }
    arr
}

unsafe fn latin1_str(bytes: &[u8]) -> *mut u8 {
    let s = unsafe { __torajs_str_alloc_pooled_enc(bytes.len() as u64, 1) };
    let dst = unsafe { s.add(STR_HDR_SIZE) };
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len()) };
    s
}

/// `n` in decimal, written into `buf`.
fn decimal(n: i64, buf: &mut [u8; 12]) -> &[u8] {
    let mut at = buf.len();
    let mut v = n.unsigned_abs();
    loop {
        at -= 1;
        buf[at] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    if n < 0 {
        at -= 1;
        buf[at] = b'-';
    }
    &buf[at..]
}

#[cfg(test)]
mod tests;
