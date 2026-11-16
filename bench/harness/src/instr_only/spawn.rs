//! One measured process: started by `posix_spawn` with ASLR off, its
//! stdout and stderr written to files, its instruction count read from
//! the kernel's account before the zombie is reaped.

use std::ffi::{CString, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};

use crate::rusage_darwin::{
    P_PID, RUSAGE_INFO_V6, RusageInfoV6, SigInfo, WEXITED, WNOWAIT, proc_pid_rusage, waitid,
};

const POSIX_SPAWN_SETPGROUP: i16 = 0x0002;
const POSIX_SPAWN_DISABLE_ASLR: i16 = 0x0100;
const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 0x1;
const O_CREAT: i32 = 0x200;
const O_TRUNC: i32 = 0x400;
const SIGKILL: i32 = 9;

unsafe extern "C" {
    fn posix_spawnattr_init(attr: *mut *mut c_void) -> i32;
    fn posix_spawnattr_setflags(attr: *mut *mut c_void, flags: i16) -> i32;
    fn posix_spawnattr_setpgroup(attr: *mut *mut c_void, pgroup: i32) -> i32;
    fn posix_spawnattr_destroy(attr: *mut *mut c_void) -> i32;
    fn posix_spawn_file_actions_init(fa: *mut *mut c_void) -> i32;
    fn posix_spawn_file_actions_addopen(
        fa: *mut *mut c_void,
        fd: i32,
        path: *const c_char,
        oflag: i32,
        mode: u16,
    ) -> i32;
    fn posix_spawn_file_actions_destroy(fa: *mut *mut c_void) -> i32;
    fn posix_spawn(
        pid: *mut i32,
        path: *const c_char,
        fa: *const *mut c_void,
        attr: *const *mut c_void,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
}

/// How one process ended and what it executed.
#[derive(Debug, Clone)]
pub(crate) struct Exit {
    /// `None` when the process died to a signal
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub instructions: u64,
    pub cycles: u64,
}

fn cstr(b: &[u8]) -> Result<CString> {
    CString::new(b).context("argument holds a NUL byte")
}

/// Runs `argv` with exactly `env`, stdin from /dev/null, stdout to
/// `out` and stderr to `err`; the whole process group is SIGKILLed at
/// `timeout`, which is an error.
pub(crate) fn run(
    argv: &[String],
    env: &[(String, String)],
    out: &Path,
    err: &Path,
    timeout: Duration,
) -> Result<Exit> {
    anyhow::ensure!(!argv.is_empty(), "empty command");
    let args: Vec<CString> = argv
        .iter()
        .map(|a| cstr(a.as_bytes()))
        .collect::<Result<_>>()?;
    let envs: Vec<CString> = env
        .iter()
        .map(|(k, v)| cstr(format!("{k}={v}").as_bytes()))
        .collect::<Result<_>>()?;
    let mut arg_ptrs: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
    arg_ptrs.push(std::ptr::null());
    let mut env_ptrs: Vec<*const c_char> = envs.iter().map(|e| e.as_ptr()).collect();
    env_ptrs.push(std::ptr::null());
    let null = cstr(b"/dev/null")?;
    let out_c = cstr(out.as_os_str().as_bytes())?;
    let err_c = cstr(err.as_os_str().as_bytes())?;

    let mut pid: i32 = 0;
    // SAFETY: every pointer handed over outlives the call; attr and fa
    // are initialised before use and destroyed after it
    let rc = unsafe {
        let mut attr: *mut c_void = std::ptr::null_mut();
        let mut fa: *mut c_void = std::ptr::null_mut();
        posix_spawnattr_init(&mut attr);
        posix_spawnattr_setflags(&mut attr, POSIX_SPAWN_DISABLE_ASLR | POSIX_SPAWN_SETPGROUP);
        posix_spawnattr_setpgroup(&mut attr, 0);
        posix_spawn_file_actions_init(&mut fa);
        let wr = O_WRONLY | O_CREAT | O_TRUNC;
        posix_spawn_file_actions_addopen(&mut fa, 0, null.as_ptr(), O_RDONLY, 0);
        posix_spawn_file_actions_addopen(&mut fa, 1, out_c.as_ptr(), wr, 0o644);
        posix_spawn_file_actions_addopen(&mut fa, 2, err_c.as_ptr(), wr, 0o644);
        let rc = posix_spawn(
            &mut pid,
            args[0].as_ptr(),
            &fa,
            &attr,
            arg_ptrs.as_ptr(),
            env_ptrs.as_ptr(),
        );
        posix_spawn_file_actions_destroy(&mut fa);
        posix_spawnattr_destroy(&mut attr);
        rc
    };
    anyhow::ensure!(
        rc == 0,
        "posix_spawn `{}`: {}",
        argv[0],
        std::io::Error::from_raw_os_error(rc)
    );
    wait_and_account(pid, &argv[0], timeout)
}

fn wait_and_account(pid: i32, program: &str, timeout: Duration) -> Result<Exit> {
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        let fired = done_rx.recv_timeout(timeout).is_err();
        if fired {
            // SAFETY: signals the group this run created, nothing else
            unsafe { kill(-pid, SIGKILL) };
        }
        fired
    });
    let mut si: SigInfo = unsafe { std::mem::zeroed() };
    // SAFETY: si and ri are plain structs sized as the kernel expects
    let waited = unsafe { waitid(P_PID, pid as u32, &mut si, WEXITED | WNOWAIT) };
    let mut ri = RusageInfoV6::default();
    let accounted = waited == 0
        && unsafe {
            proc_pid_rusage(
                pid,
                RUSAGE_INFO_V6,
                (&mut ri as *mut RusageInfoV6).cast::<c_void>(),
            )
        } == 0;
    let mut status: i32 = 0;
    // SAFETY: reaps the child spawned above
    let reaped = unsafe { waitpid(pid, &mut status, 0) };
    let _ = done_tx.send(());
    let timed_out = watchdog.join().unwrap_or(false);
    anyhow::ensure!(
        !timed_out,
        "`{program}` timeout after {}s (SIGKILL group)",
        timeout.as_secs()
    );
    anyhow::ensure!(reaped == pid, "waitpid `{program}` failed");
    anyhow::ensure!(accounted, "proc_pid_rusage `{program}` failed");
    let signal = (status & 0x7f != 0).then_some(status & 0x7f);
    Ok(Exit {
        code: signal.is_none().then_some((status >> 8) & 0xff),
        signal,
        instructions: ri.ri_instructions,
        cycles: ri.ri_cycles,
    })
}
