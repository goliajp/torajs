//! `tr watch` — `tr run`, again each time a file the program is built
//! from changes, as `bun --watch` / `node --watch`.
//!
//! Each run is a child `tr` (the hidden `__watch-child` command) that
//! builds through `tr run`'s own path, writes the files the imports
//! resolved to into a pipe, closes it and execs the binary. The build
//! is out of process because a compile that panics aborts its process;
//! the exec makes the child's pid the program's, so stopping a run is
//! one signal to one process. The watcher waits on the kernel's file
//! events, that pipe and its own signals together, and rebuilds when a
//! watched file's stamp moved (`watch_set`).

use std::io::{PipeReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::time::{Duration, Instant, SystemTime};

use crate::watch_set::{CAP, Debounce, QUIET, Snapshot, watch_list};
use crate::watch_sys::{
    SIGCHLD, SIGINT, SIGTERM, Watcher, close_on_exec, inheritable_pipe, send_signal,
    signals_to_pipe,
};

/// How long a stopped run has to exit on `SIGTERM` before `SIGKILL`.
const GRACE: Duration = Duration::from_millis(300);

/// A run in flight: the child, the binary it builds and execs, the
/// pipe its file list arrives on until that has been read, whether the
/// build got as far as the exec, and whether the program's own exit
/// has been reported.
struct Run {
    child: Child,
    bin: PathBuf,
    deps: Option<PipeReader>,
    built: bool,
    ended: bool,
}

pub(crate) fn run(args: &[String]) -> ExitCode {
    let path = match crate::cmd_run::parse_args(args) {
        Ok((_, _, "-", _)) => {
            eprintln!("error: tr watch needs a file to watch, not stdin");
            return ExitCode::from(2);
        }
        Ok((_, _, path, _)) => path,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let entry = match std::fs::canonicalize(path) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {path}: {e}");
            return ExitCode::from(2);
        }
    };
    match watch(args, &entry) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("tr watch: {e}");
            ExitCode::from(1)
        }
    }
}

fn watch(args: &[String], entry: &Path) -> std::io::Result<ExitCode> {
    let exe = std::env::current_exe()?;
    let mut signals = signals_to_pipe()?;
    let mut watcher = Watcher::new()?;
    let mut files = vec![entry.to_path_buf()];
    loop {
        // watched before the build reads anything, so an edit made
        // while it runs is seen
        watcher.watch(&files)?;
        let since = SystemTime::now();
        let mut snap = Snapshot::take(&files);
        let mut run = start(&exe, args, &watcher)?;
        let mut debounce = Debounce::new(QUIET, CAP);
        loop {
            let mut fds = vec![signals.as_raw_fd()];
            fds.extend(run.deps.as_ref().map(AsRawFd::as_raw_fd));
            let timeout =
                (debounce.deadline()).map(|d| d.saturating_duration_since(Instant::now()));
            let wake = watcher.wait(&fds, timeout)?;
            if let Some(reported) = take_deps(&mut run, &wake.ready)? {
                files = watch_list(entry, &reported);
                snap = snap.retarget(&files, since);
                watcher.watch(&files)?;
                // a file new to the set had no watch until now: its
                // stamp is compared at least once from here
                debounce.note(Instant::now());
            }
            if wake.ready.contains(&signals.as_raw_fd())
                && let Some(sig) = take_signals(&mut signals, &mut run, entry)?
            {
                stop(run);
                return Ok(ExitCode::from(128 + sig as u8));
            }
            if wake.fs {
                debounce.note(Instant::now());
            }
            if debounce.take_due(Instant::now()) {
                if let Some(first) = snap.changed().first() {
                    eprintln!("tr watch: {} changed, restarting", shown(first));
                    stop(run);
                    break;
                }
                // a missing directory may be back: watched again, the
                // files in it are compared once more
                if watcher.has_stand_ins() && watcher.watch(&files)? {
                    debounce.note(Instant::now());
                }
            }
        }
    }
}

/// The run's file list once its pipe is readable: read to the end,
/// which comes when the child execs or exits. Nothing written means
/// the build failed (it printed why) and the files stay as they were.
fn take_deps(run: &mut Run, ready: &[RawFd]) -> std::io::Result<Option<Vec<PathBuf>>> {
    let Some(pipe) = run.deps.as_mut() else {
        return Ok(None);
    };
    if !ready.contains(&pipe.as_raw_fd()) {
        return Ok(None);
    }
    let mut buf = Vec::new();
    pipe.read_to_end(&mut buf)?;
    run.deps = None;
    if buf.is_empty() {
        eprintln!("tr watch: build failed, waiting for a change");
        return Ok(None);
    }
    run.built = true;
    Ok(Some(parse_deps(&buf)))
}

/// The signals the handler wrote since the last read: the first
/// `SIGINT` or `SIGTERM` is returned, to end the watch with; a
/// `SIGCHLD` looks for the program having exited on its own.
fn take_signals(
    signals: &mut PipeReader,
    run: &mut Run,
    entry: &Path,
) -> std::io::Result<Option<i32>> {
    let mut buf = [0u8; 64];
    let n = signals.read(&mut buf)?;
    let mut end = None;
    for &b in &buf[..n] {
        match i32::from(b) {
            sig @ (SIGINT | SIGTERM) => {
                end.get_or_insert(sig);
            }
            SIGCHLD => report_exit(run, entry),
            _ => {}
        }
    }
    Ok(end)
}

/// The program ended without being stopped: said once, as
/// `node --watch` does, and the watch goes on.
fn report_exit(run: &mut Run, entry: &Path) {
    if !run.built || run.ended {
        return;
    }
    let Ok(Some(status)) = run.child.try_wait() else {
        return;
    };
    run.ended = true;
    let how = match (status.code(), status.signal()) {
        (Some(code), _) => format!("exited with code {code}"),
        (None, Some(sig)) => format!("was ended by signal {sig}"),
        (None, None) => "ended".to_string(),
    };
    eprintln!("tr watch: {} {how}, waiting for a change", shown(entry));
}

/// One path per line; the build ended the list with an empty line.
fn parse_deps(buf: &[u8]) -> Vec<PathBuf> {
    (buf.split(|&b| b == b'\n'))
        .filter(|l| !l.is_empty())
        .map(|l| PathBuf::from(std::ffi::OsStr::from_bytes(l)))
        .collect()
}

fn shown(path: &Path) -> String {
    let cwd = std::env::current_dir().ok();
    let rel = cwd.as_deref().and_then(|c| path.strip_prefix(c).ok());
    rel.unwrap_or(path).display().to_string()
}

fn start(exe: &Path, args: &[String], watcher: &Watcher) -> std::io::Result<Run> {
    let (reader, writer) = inheritable_pipe()?;
    let bin = crate::cmd_run::temp_binary_path();
    let mut cmd = Command::new(exe);
    cmd.arg("__watch-child")
        .arg(&bin)
        .arg(writer.as_raw_fd().to_string())
        .args(args);
    watcher.prepare_child(&mut cmd);
    let child = cmd.spawn()?;
    // the child's copy is the one that ends the list
    drop(writer);
    Ok(Run {
        child,
        bin,
        deps: Some(reader),
        built: false,
        ended: false,
    })
}

/// `SIGTERM`, `GRACE` to exit, then `SIGKILL`; reaped, its binary
/// removed.
fn stop(mut run: Run) {
    if run.child.try_wait().ok().flatten().is_none() {
        send_signal(run.child.id(), SIGTERM);
        let deadline = Instant::now() + GRACE;
        while run.child.try_wait().ok().flatten().is_none() {
            if Instant::now() >= deadline {
                let _ = run.child.kill();
                let _ = run.child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let _ = std::fs::remove_file(&run.bin);
}

/// `tr __watch-child <bin> <fd> <tr run's arguments>`: build to `bin`,
/// write the resolved files to `fd`, close it, exec `bin`.
pub(crate) fn child(args: &[String]) -> ExitCode {
    let (Some(bin), Some(fd), rest) = (args.first(), args.get(1), args.get(2..).unwrap_or(&[]))
    else {
        eprintln!("error: __watch-child <bin> <fd> <file> [args]...");
        return ExitCode::from(2);
    };
    let Ok(fd) = fd.parse::<RawFd>() else {
        eprintln!("error: __watch-child: bad fd `{fd}`");
        return ExitCode::from(2);
    };
    // nothing the build starts may hold the list open past this process
    if let Err(e) = close_on_exec(fd) {
        eprintln!("error: __watch-child: fd {fd}: {e}");
        return ExitCode::from(2);
    }
    let (conditions, deny, path, argv) = match crate::cmd_run::parse_args(rest) {
        Ok(split) => split,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    // the program sees its script's real path as argv[0], as under tr run
    let script = match crate::cmd_run::script_path(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let bin = Path::new(bin);
    let mut deps = Vec::new();
    // on failure the pipe closes empty as the process exits
    if let Err(code) = crate::cmd_run::build_binary(&conditions, deny, path, bin, Some(&mut deps)) {
        return code;
    }
    let mut list = Vec::new();
    for d in &deps {
        list.extend_from_slice(d.as_os_str().as_bytes());
        list.push(b'\n');
    }
    list.push(b'\n');
    // the watcher handed this fd down for exactly this write
    let mut pipe = unsafe { std::fs::File::from_raw_fd(fd) };
    if let Err(e) = pipe.write_all(&list) {
        eprintln!("error: __watch-child: {e}");
        return ExitCode::from(1);
    }
    drop(pipe);
    let e = Command::new(bin).arg0(&script).args(argv).exec();
    eprintln!("exec {}: {e}", bin.display());
    ExitCode::from(1)
}

#[cfg(test)]
mod tests {
    use super::parse_deps;
    use std::path::PathBuf;

    #[test]
    fn an_empty_import_list_still_reads_as_a_build_that_finished() {
        assert_eq!(parse_deps(b"\n"), Vec::<PathBuf>::new());
        assert_eq!(
            parse_deps(b"/p/y.ts\n/p/z.ts\n\n"),
            [PathBuf::from("/p/y.ts"), PathBuf::from("/p/z.ts")]
        );
    }
}
