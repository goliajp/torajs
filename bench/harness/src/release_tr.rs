//! hardev bench B0 — guarantee `target/release/tr` is the *current*
//! fat-LTO ship binary before any timing run.

use anyhow::{Context, Result};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::timings::{self, Item};

/// Idempotent: cargo no-ops (~0.05 s) when fresh, rebuilds when stale.
/// Fail-fast on a build error — a loud build failure beats silently
/// benchmarking a stale or missing binary (first hard rule: bench must
/// measure the real ship artifact, full coverage/correctness).
pub fn ensure_release_tr(workspace: &Path) -> Result<()> {
    // polish A4 — invoke scripts/release-build.sh if present so the
    // benchmarked tr is the polish-A4 build (nightly + build-std +
    // panic=immediate-abort, -90% user binary size). Falls back to
    // vanilla `cargo build --release` when the script is absent
    // (older checkouts / non-mac targets / no nightly toolchain).
    let release_script = workspace.join("scripts/release-build.sh");
    let success = if release_script.is_file() {
        eprintln!(
            "→ hardev B0: scripts/release-build.sh (polish-A4 release tr — accurate user-binary size)"
        );
        let mut cmd = Command::new(&release_script);
        cmd.arg("-p").arg("torajs-cli").current_dir(workspace);
        run_script(cmd)?
    } else {
        eprintln!(
            "→ hardev B0: cargo build --release -p torajs-cli (vanilla release; no polish-A4 win)"
        );
        timings::span(Item::ReleaseBuild, || {
            Command::new("cargo")
                .args(["build", "--release", "-p", "torajs-cli"])
                .current_dir(workspace)
                .status()
        })
        .context("spawning `cargo build --release -p torajs-cli`")?
        .success()
    };
    if !success {
        anyhow::bail!(
            "release build of torajs-cli failed — refusing to benchmark a stale/missing target/release/tr"
        );
    }
    let tr = workspace.join("target/release/tr");
    if !tr.is_file() {
        anyhow::bail!(
            "release build reported success but {} is missing",
            tr.display()
        );
    }
    Ok(())
}

/// Runs the release script with its output passed through line by line,
/// to split its wall time: the order-file check runs between cargo's
/// last `Finished` line (stderr) and the script's last `order-file:`
/// line (stdout). Without both markers the whole time is the build's.
fn run_script(mut cmd: Command) -> Result<bool> {
    let t0 = Instant::now();
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("spawning scripts/release-build.sh")?;
    let out = child.stdout.take().context("script stdout")?;
    let err = child.stderr.take().context("script stderr")?;
    let finished = std::thread::spawn(move || relay(err, std::io::stderr(), "Finished"));
    let order_end = relay(out, std::io::stdout(), "order-file:");
    let finished = finished.join().unwrap_or(None);
    let status = child
        .wait()
        .context("waiting for scripts/release-build.sh")?;
    let total = t0.elapsed();
    let order = match (finished, order_end) {
        (Some(a), Some(b)) if b > a => b - a,
        _ => std::time::Duration::ZERO,
    };
    timings::add(Item::ReleaseBuild, total - order, 1);
    timings::add(Item::OrderFile, order, u64::from(!order.is_zero()));
    Ok(status.success())
}

/// Copies `from` to `to` line by line; the time the last line holding
/// `marker` arrived.
fn relay(from: impl Read, mut to: impl Write, marker: &str) -> Option<Instant> {
    let mut last = None;
    let mut reader = BufReader::new(from);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        if String::from_utf8_lossy(&line)
            .trim_start()
            .starts_with(marker)
        {
            last = Some(Instant::now());
        }
        let _ = to.write_all(&line);
        let _ = to.flush();
        line.clear();
    }
    last
}
