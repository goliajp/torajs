//! `tr watch` over an entry and the modules it imports: the program runs
//! once at start and again after an in-place write to the entry, a
//! rename over a module (an editor's atomic save), an edit to a module
//! the entry only started importing on the way, and an edit to a newly
//! imported module made while the build that first imports it runs;
//! each earlier run is still blocked on stdin when it is stopped.
//! `SIGINT` ends the watcher with 130 and leaves none of the programs
//! alive; a program that exits by itself is reported and the watch
//! goes on until `SIGTERM`, which ends it with 143.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(60);
/// functions in a module whose compile keeps a build busy well past
/// the point where it has read its imports
const BULK: usize = 2000;

fn entry(tag: &str, extra: &str) -> String {
    format!(
        "import {{ readFileSync }} from \"node:fs\";\nimport {{ y }} from \"./y.ts\";\n{extra}\
         console.log(\"run\", \"{tag}\", y, process.pid);\nreadFileSync(\"/dev/stdin\");\n"
    )
}

/// stdout lines as they are, stderr lines behind `E `
struct Watch {
    child: Child,
    lines: Receiver<String>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn forward(out: impl Read + Send + 'static, tx: Sender<String>, tag: &'static str) {
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines() {
            if tx.send(format!("{tag}{}", line.unwrap())).is_err() {
                break;
            }
        }
    });
}

impl Watch {
    fn start(dir: &Path, file: &str) -> Watch {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tr"))
            .args(["watch", file])
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (tx, lines) = channel();
        forward(child.stdout.take().unwrap(), tx.clone(), "");
        forward(child.stderr.take().unwrap(), tx, "E ");
        Watch { child, lines }
    }

    /// The words after `prefix` on the next line that starts with it.
    fn next(&self, prefix: &str) -> Vec<String> {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line =
                (self.lines.recv_timeout(left)).unwrap_or_else(|_| panic!("`{prefix}` in time"));
            if let Some(rest) = line.strip_prefix(prefix) {
                return rest.split(' ').map(str::to_string).collect();
            }
        }
    }

    fn next_run(&self) -> Vec<String> {
        self.next("run ")
    }

    fn signal_and_wait(&mut self, sig: &str) -> ExitStatus {
        let pid = self.child.id().to_string();
        assert!(
            Command::new("kill")
                .args([sig, &pid])
                .status()
                .unwrap()
                .success()
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                return s;
            }
            assert!(
                Instant::now() < deadline,
                "tr watch still running after {sig}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

fn write_atomically(path: &Path, text: &str) {
    let tmp = path.with_extension("ts.tmp");
    std::fs::write(&tmp, text).unwrap();
    std::fs::rename(&tmp, path).unwrap();
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-watch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn edits_to_the_entry_and_its_imports_rerun_and_sigint_ends_all() {
    let dir = scratch("command");
    let (x, y, z, w) = (
        dir.join("x.ts"),
        dir.join("y.ts"),
        dir.join("z.ts"),
        dir.join("w.ts"),
    );
    std::fs::write(&x, entry("x1", "")).unwrap();
    std::fs::write(&y, "export const y = \"y1\";\n").unwrap();
    std::fs::write(&z, "export const z = \"z1\";\n").unwrap();
    std::fs::write(&w, "export const w = \"w1\";\n").unwrap();
    let mut watch = Watch::start(&dir, "x.ts");

    let mut pids = Vec::new();
    let mut expect = |w: &Watch, tag: &str, yv: &str| {
        let run = w.next_run();
        assert_eq!(run[..2], [tag.to_string(), yv.to_string()]);
        pids.push(run[2].clone());
    };
    expect(&watch, "x1", "y1");
    std::fs::write(&x, entry("x2", "")).unwrap();
    expect(&watch, "x2", "y1");
    write_atomically(&y, "export const y = \"y2\";\n");
    expect(&watch, "x2", "y2");
    // z joins the watched files only through the build that imports it
    let with_z = "import { z } from \"./z.ts\";\nconsole.log(\"has\", z);\n";
    std::fs::write(&x, entry("x3", with_z)).unwrap();
    expect(&watch, "x3", "y2");
    std::fs::write(&z, "export const z = \"z2\";\n").unwrap();
    expect(&watch, "x3", "y2");

    // w is written while the build that first imports it runs: soon
    // after the restart is announced, by when the build has read its
    // imports and is still compiling the bulk module. If the write lands
    // before the read the run shows w2 at once; otherwise one more run
    // must follow that does.
    let bulk: String = (0..BULK)
        .map(|i| format!("export function f{i}(a: number): number {{ return a * {i} + 1; }}\n"))
        .collect();
    std::fs::write(dir.join("bulk.ts"), bulk).unwrap();
    let with_w = "import { w } from \"./w.ts\";\nimport { f1 } from \"./bulk.ts\";\n\
                  console.log(\"has\", w, f1(1));\n";
    std::fs::write(&x, entry("x4", with_w)).unwrap();
    watch.next("E tr watch: x.ts changed");
    let announced = Instant::now();
    std::thread::sleep(Duration::from_millis(250));
    std::fs::write(&w, "export const w = \"w2\";\n").unwrap();
    let first = watch.next("has ");
    eprintln!(
        "built with w = {} {} ms after the restart line",
        first[0],
        announced.elapsed().as_millis()
    );
    expect(&watch, "x4", "y2");
    if first[0] == "w1" {
        assert_eq!(watch.next("has ")[0], "w2");
        expect(&watch, "x4", "y2");
    }

    let status = watch.signal_and_wait("-INT");
    assert_eq!(status.code(), Some(130));
    for p in &pids {
        assert!(!alive(p), "run {p} outlived tr watch");
    }
    drop(watch);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_program_that_exits_is_reported_and_sigterm_ends_the_watch() {
    let dir = scratch("exit");
    std::fs::write(
        dir.join("x.ts"),
        "console.log(\"done\");\nprocess.exit(3);\n",
    )
    .unwrap();
    let mut watch = Watch::start(&dir, "x.ts");
    assert_eq!(
        watch.next("E tr watch: x.ts "),
        [
            "exited", "with", "code", "3,", "waiting", "for", "a", "change"
        ]
    );
    let status = watch.signal_and_wait("-TERM");
    assert_eq!(status.code(), Some(143));
    drop(watch);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_program_sees_its_script_as_argv_1() {
    let dir = scratch("argv");
    std::fs::write(
        dir.join("x.ts"),
        "console.log(\"argv\", process.argv[1]);\nprocess.exit(0);\n",
    )
    .unwrap();
    let mut watch = Watch::start(&dir, "x.ts");
    let real = std::fs::canonicalize(dir.join("x.ts")).unwrap();
    assert_eq!(watch.next("argv "), [real.to_string_lossy().into_owned()]);
    assert_eq!(watch.signal_and_wait("-TERM").code(), Some(143));
    drop(watch);
    std::fs::remove_dir_all(&dir).unwrap();
}
