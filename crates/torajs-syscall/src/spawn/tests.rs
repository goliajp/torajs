use core::ffi::{CStr, c_char};

use super::*;

/// `/bin/sh -c script` with stdout and stderr on one pipe: what it
/// printed and how it ended.
fn sh(script: &CStr, cwd: Option<&CStr>) -> Result<(Vec<u8>, Exit), Errno> {
    let _children = crate::test_children::lock();
    let [rd, wr] = pipe()?;
    let argv: [*const c_char; 4] = [
        c"sh".as_ptr(),
        c"-c".as_ptr(),
        script.as_ptr(),
        core::ptr::null(),
    ];
    let envp: [*const c_char; 2] = [c"GREETING=hi there".as_ptr(), core::ptr::null()];
    let cmd = Command {
        path: c"/bin/sh",
        argv: &argv,
        envp: &envp,
        cwd,
        stdio: [Stdio::Inherit, Stdio::Fd(wr), Stdio::Fd(wr)],
    };
    let spawned = unsafe { spawn(&cmd) };
    crate::close(wr).unwrap();
    let pid = match spawned {
        Ok(pid) => pid,
        Err(e) => {
            crate::close(rd).unwrap();
            return Err(e);
        }
    };
    let mut out = Vec::new();
    let mut buf = [0u8; 256];
    loop {
        let n = unsafe { crate::read(rd, &mut buf) }.unwrap();
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    crate::close(rd).unwrap();
    Ok((out, wait(pid).unwrap()))
}

#[test]
fn a_child_gets_its_env_streams_and_exit_code() {
    let (out, exit) = sh(c"echo \"$GREETING\"; echo err 1>&2; exit 3", None).unwrap();
    assert_eq!(out, b"hi there\nerr\n");
    assert_eq!(exit, Exit::Code(3));
}

#[test]
fn a_child_runs_in_the_directory_it_is_given() {
    let (out, exit) = sh(c"pwd -P", Some(c"/")).unwrap();
    assert_eq!((out.as_slice(), exit), (&b"/\n"[..], Exit::Code(0)));
    let missing = sh(c"pwd", Some(c"/no/such/dir/for/spawn")).unwrap_err();
    assert_eq!(errno_name(missing.0).unwrap().0, "ENOENT");
}

#[test]
fn a_signalled_child_reports_the_signal() {
    let (_, exit) = sh(c"kill -TERM $$", None).unwrap();
    assert_eq!(exit, Exit::Signal(15));
    assert_eq!(signal_name(15), Some("SIGTERM"));
    assert_eq!(signal_name(9), Some("SIGKILL"));
    assert_eq!(signal_name(99), None);
}

#[test]
fn a_missing_program_fails_to_spawn() {
    let _children = crate::test_children::lock();
    let argv: [*const c_char; 2] = [c"x".as_ptr(), core::ptr::null()];
    let envp: [*const c_char; 1] = [core::ptr::null()];
    let cmd = Command {
        path: c"/no/such/program",
        argv: &argv,
        envp: &envp,
        cwd: None,
        stdio: [Stdio::Inherit; 3],
    };
    let e = unsafe { spawn(&cmd) }.unwrap_err();
    assert_eq!(
        errno_name(e.0),
        Some(("ENOENT", "no such file or directory"))
    );
    assert!(executable(c"/bin/sh"));
    assert!(!executable(c"/no/such/program"));
    // a directory passes `access(X_OK)` but is no program
    assert!(!executable(c"/bin"));
}

#[test]
fn writing_to_a_child_that_left_answers_epipe() {
    // held through the write: a child started meanwhile by another test
    // could still hold `rd` when the write runs
    let _children = crate::test_children::lock();
    let [rd, wr] = pipe().unwrap();
    let null = dev_null().unwrap();
    let argv: [*const c_char; 4] = [
        c"sh".as_ptr(),
        c"-c".as_ptr(),
        c"exit 0".as_ptr(),
        core::ptr::null(),
    ];
    let envp: [*const c_char; 1] = [core::ptr::null()];
    let cmd = Command {
        path: c"/bin/sh",
        argv: &argv,
        envp: &envp,
        cwd: None,
        stdio: [Stdio::Fd(rd), Stdio::Fd(null), Stdio::Fd(null)],
    };
    let pid = unsafe { spawn(&cmd) }.unwrap();
    crate::close(rd).unwrap();
    crate::close(null).unwrap();
    assert_eq!(wait(pid).unwrap(), Exit::Code(0));
    set_nonblocking(wr).unwrap();
    let mut fds = [PollFd {
        fd: wr,
        events: POLLOUT,
        revents: 0,
    }];
    assert_eq!(poll(&mut fds).unwrap(), 1);
    let e = {
        let _quiet = QuietPipe::new(wr);
        unsafe { crate::write(wr, b"nobody reads this") }.unwrap_err()
    };
    assert_eq!(e.0, EPIPE);
    crate::close(wr).unwrap();
}

#[test]
fn a_wait_with_a_limit_ends_at_it_and_sees_what_is_ready_before() {
    let [rd, wr] = pipe().unwrap();
    let mut fds = [PollFd {
        fd: rd,
        events: POLLIN,
        revents: 0,
    }];
    assert_eq!(poll_for(&mut fds, 10).unwrap(), 0);
    assert_eq!(fds[0].revents, 0);
    assert_eq!(unsafe { crate::write(wr, b"x") }.unwrap(), 1);
    assert_eq!(poll_for(&mut fds, 10_000).unwrap(), 1);
    assert_eq!(fds[0].revents & POLLIN, POLLIN);
    crate::close(rd).unwrap();
    crate::close(wr).unwrap();
}
