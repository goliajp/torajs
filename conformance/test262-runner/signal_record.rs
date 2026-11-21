//! Evidence for a case that a signal or the run deadline ends.
//!
//! A signal death in a parallel sweep that does not happen again when
//! the case runs alone leaves nothing behind: the verdict keeps the
//! signal number and the first stderr line, and the slot directory is
//! reused by the next case. With a record directory configured
//! (`--signal-dir`, or one under the temp directory with `--json`), every
//! tr run gets `TORAJS_TIME_PHASES` so its stderr shows how far the
//! pipeline got; those phase lines are taken out again before the
//! verdict sees the stderr, so verdicts do not change. A run that a
//! signal ends leaves one directory under the record directory with
//! the stage it reached, its full stderr and stdout, the signal, how
//! many tr processes this runner had running at that moment, the load
//! average, the crash reports written since it started, the staged
//! source with its fixtures, and a `tr build` product of that source.
//! A run killed at the deadline leaves the same record with the
//! deadline in place of the signal, so a case pushed past it by load
//! (high in-flight count and load average, phases still advancing) can
//! be told from one that hung (stuck after one phase on a quiet host).

use std::cell::RefCell;
use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::bounded_wait::{KillTarget, wait_output_within};

unsafe extern "C" {
    fn getloadavg(loadavg: *mut f64, nelem: i32) -> i32;
}

struct Config {
    dir: PathBuf,
    workers: usize,
}

static CONFIG: OnceLock<Config> = OnceLock::new();
static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
static SEQ: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static CASE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Turn recording on for this process. A directory that cannot be
/// created leaves recording off and says so: the sweep itself must not
/// depend on the evidence it may leave.
pub fn configure(dir: PathBuf, workers: usize) {
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("signal records off: create {}: {e}", dir.display());
        return;
    }
    let _ = CONFIG.set(Config { dir, workers });
}

pub fn enabled() -> bool {
    CONFIG.get().is_some()
}

/// The corpus path of the case this worker thread is running.
pub fn set_case(path: &Path) {
    CASE.with(|c| *c.borrow_mut() = path.to_string_lossy().into_owned());
}

/// How a recorded run ended.
pub enum Ending {
    Signal(i32),
    /// Killed at the deadline, in seconds.
    Timeout(u64),
}

/// One tr run, counted in the runner's in-flight total until dropped.
pub struct Flight {
    started: SystemTime,
    in_flight_at_spawn: usize,
}

impl Flight {
    pub fn begin() -> Flight {
        Flight {
            started: SystemTime::now(),
            in_flight_at_spawn: IN_FLIGHT.fetch_add(1, Ordering::SeqCst) + 1,
        }
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `phase <label> <ms>` as the compiler's phase timers print it (any
/// indent after the first space, two or three decimals).
fn is_phase_line(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("phase ") else {
        return false;
    };
    let toks: Vec<&str> = rest.split_whitespace().collect();
    let [label, ms] = toks.as_slice() else {
        return false;
    };
    let label_ok = label
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let ms_ok = ms.bytes().filter(|&b| b == b'.').count() == 1
        && ms.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && !ms.starts_with('.')
        && !ms.ends_with('.');
    label_ok && ms_ok
}

/// Split tr's stderr into the bytes the verdict judges (everything but
/// the phase lines, unchanged) and the phase lines themselves.
pub fn split_phase_lines(stderr: &[u8]) -> (Vec<u8>, Vec<String>) {
    let mut kept = Vec::with_capacity(stderr.len());
    let mut phases = Vec::new();
    for line in stderr.split_inclusive(|&b| b == b'\n') {
        let text = String::from_utf8_lossy(line);
        let bare = text.strip_suffix('\n').unwrap_or(&text);
        if is_phase_line(bare) {
            phases.push(bare.to_string());
        } else {
            kept.extend_from_slice(line);
        }
    }
    (kept, phases)
}

fn label(phase: &str) -> &str {
    phase.split_whitespace().nth(1).unwrap_or("")
}

/// How far `tr run` got, read from its phase lines.
fn stage(phases: &[String]) -> String {
    let spawned = std::env::var_os("TORAJS_RUN_SPAWN").is_some_and(|v| v == "1");
    if phases.iter().any(|p| label(p) == "inproc_place") {
        return "program, running inside tr".to_string();
    }
    match phases.last() {
        None => "front end: no phase finished (parse, check, lower)".to_string(),
        Some(p) if spawned && phases.iter().any(|q| label(q) == "post_egraph_prune") => {
            format!(
                "codegen, link or the spawned program (last phase {})",
                label(p)
            )
        }
        Some(p) => format!("compiler, after phase {}", label(p)),
    }
}

fn unix_ms(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

/// Crash reports modified at or after `since` (less two seconds for
/// clock granularity).
fn crash_reports_since(since: SystemTime) -> Vec<String> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let dir = PathBuf::from(home).join("Library/Logs/DiagnosticReports");
    let floor = since - Duration::from_secs(2);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|m| m >= floor)
        })
        .map(|e| e.path().display().to_string())
        .collect();
    names.sort();
    names
}

fn build_product(tr_bin: &Path, source: &Path, product: &Path) -> String {
    let child = std::process::Command::new(tr_bin)
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(product)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let child = match child {
        Ok(c) => c,
        Err(e) => return format!("spawn failed: {e}"),
    };
    match wait_output_within(child, KillTarget::Process, Duration::from_secs(60)) {
        None => "killed after 60s".to_string(),
        Some(Err(e)) => format!("wait failed: {e}"),
        Some(Ok(o)) => format!(
            "status {:?} signal {:?}; stderr: {}",
            o.status.code(),
            o.status.signal(),
            String::from_utf8_lossy(&o.stderr).trim_end()
        ),
    }
}

/// Leave the record for a run that a signal or the deadline ended.
pub fn record(
    tr_bin: &Path,
    tmp_path: &Path,
    out: &Output,
    phases: &[String],
    flight: &Flight,
    ending: Ending,
) {
    let Some(cfg) = CONFIG.get() else {
        return;
    };
    let ended = SystemTime::now();
    let in_flight_at_exit = IN_FLIGHT.load(Ordering::SeqCst);
    let mut load = [0f64; 3];
    let load_ok = unsafe { getloadavg(load.as_mut_ptr(), 3) } == 3;
    let case = CASE.with(|c| c.borrow().clone());
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let flat: String = case
        .replace('/', "__")
        .chars()
        .rev()
        .take(150)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let dir = cfg
        .dir
        .join(format!("{}-{seq:03}-{flat}", std::process::id()));
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let staged = match tmp_path.parent() {
        Some(slot) => match copy_tree(slot, &dir.join("staged")) {
            Ok(()) => "staged/".to_string(),
            Err(e) => format!("copy failed: {e}"),
        },
        None => "no slot directory".to_string(),
    };
    let product = build_product(tr_bin, tmp_path, &dir.join("product"));
    let reports = crash_reports_since(flight.started);
    let _ = std::fs::write(dir.join("stdout.bin"), &out.stdout);
    let _ = std::fs::write(dir.join("stderr.bin"), &out.stderr);
    let tail_from = out.stdout.len().saturating_sub(4096);
    let mut text = String::new();
    let mut line = |k: &str, v: String| text.push_str(&format!("{k}: {v}\n"));
    line("case", case.clone());
    match ending {
        Ending::Signal(sig) => line("signal", sig.to_string()),
        Ending::Timeout(secs) => line("timeout", secs.to_string()),
    }
    line("stage", stage(phases));
    line("workers", cfg.workers.to_string());
    line(
        "tr_in_flight_at_spawn",
        flight.in_flight_at_spawn.to_string(),
    );
    line("tr_in_flight_at_exit", in_flight_at_exit.to_string());
    line(
        "loadavg",
        if load_ok {
            format!("{:.2} {:.2} {:.2}", load[0], load[1], load[2])
        } else {
            "unavailable".to_string()
        },
    );
    line("started_unix_ms", unix_ms(flight.started).to_string());
    line("ended_unix_ms", unix_ms(ended).to_string());
    let elapsed = ended.duration_since(flight.started).unwrap_or_default();
    line("elapsed_ms", elapsed.as_millis().to_string());
    line("stdout_bytes", out.stdout.len().to_string());
    line("staged_source", staged);
    line("product", product);
    line("crash_reports", reports.len().to_string());
    for r in &reports {
        text.push_str(&format!("  {r}\n"));
    }
    text.push_str("--- phases ---\n");
    for p in phases {
        text.push_str(p);
        text.push('\n');
    }
    text.push_str("--- stderr without phase lines ---\n");
    let (kept, _) = split_phase_lines(&out.stderr);
    text.push_str(&String::from_utf8_lossy(&kept));
    text.push_str("--- stdout, last 4096 bytes ---\n");
    text.push_str(&String::from_utf8_lossy(&out.stdout[tail_from..]));
    if let Ok(mut f) = std::fs::File::create(dir.join("record.txt")) {
        let _ = f.write_all(text.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_lines_leave_the_judged_stderr_byte_for_byte() {
        let raw = b"phase lower_to_ssa 1.25\nphase   inproc_reserve 0.10\nphase   cse 0.012\nTypeError: x\nphase not a timer\n";
        let (kept, phases) = split_phase_lines(raw);
        assert_eq!(kept, b"TypeError: x\nphase not a timer\n");
        assert_eq!(phases.len(), 3);
    }

    #[test]
    fn a_last_line_without_newline_is_kept_as_is() {
        let (kept, phases) = split_phase_lines(b"phase egraph 2.00\nboom");
        assert_eq!(kept, b"boom");
        assert_eq!(phases, vec!["phase egraph 2.00".to_string()]);
    }

    #[test]
    fn near_misses_are_not_phase_lines() {
        for s in [
            "phase egraph",
            "phase egraph 1",
            "phase egraph 1.2.3",
            "phase egraph .5",
            "phase eg-raph 1.00",
            "phase egraph 1.00 extra",
            "phases egraph 1.00",
        ] {
            assert!(!is_phase_line(s), "{s}");
        }
    }

    #[test]
    fn the_stage_follows_the_last_phase() {
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(stage(&p(&[])).starts_with("front end"));
        assert_eq!(
            stage(&p(&["phase lower_to_ssa 1.00", "phase egraph 2.00"])),
            "compiler, after phase egraph"
        );
        assert_eq!(
            stage(&p(&[
                "phase post_egraph_prune 1.00",
                "phase   inproc_place 0.20"
            ])),
            "program, running inside tr"
        );
    }

    #[test]
    fn a_run_killed_at_the_deadline_leaves_a_record_under_its_case() {
        let base = std::env::temp_dir().join(format!("t262-record-test-{}", std::process::id()));
        let slot = base.join("slot");
        std::fs::create_dir_all(&slot).unwrap();
        std::fs::write(slot.join("case.js"), "while (true) {}\n").unwrap();
        configure(base.join("records"), 4);
        set_case(Path::new("test/language/x/hang.js"));
        let out = std::process::Command::new("sh")
            .args(["-c", "printf 'phase lower_to_ssa 1.00\\nboom\\n' >&2"])
            .output()
            .unwrap();
        let (_, phases) = split_phase_lines(&out.stderr);
        let flight = Flight::begin();
        let no_tr = base.join("no-such-tr");
        record(
            &no_tr,
            &slot.join("case.js"),
            &out,
            &phases,
            &flight,
            Ending::Timeout(30),
        );
        let dirs: Vec<PathBuf> = std::fs::read_dir(base.join("records"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        assert_eq!(dirs.len(), 1);
        let name = dirs[0].file_name().unwrap().to_string_lossy().into_owned();
        let prefix = format!("{}-", std::process::id());
        assert!(name.starts_with(&prefix), "{name}");
        assert!(name.ends_with("-test__language__x__hang.js"), "{name}");
        let text = std::fs::read_to_string(dirs[0].join("record.txt")).unwrap();
        let has = |l: &str| text.lines().any(|t| t == l);
        assert!(has("case: test/language/x/hang.js"), "{text}");
        assert!(has("timeout: 30"), "{text}");
        assert!(!text.contains("signal: "), "{text}");
        assert!(has("stage: compiler, after phase lower_to_ssa"), "{text}");
        assert!(
            text.lines().any(|t| t.starts_with("elapsed_ms: ")),
            "{text}"
        );
        assert!(has("boom"), "{text}");
        assert!(dirs[0].join("staged/case.js").is_file());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
