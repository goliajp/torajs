//! `tr bench` over a directory of bench files: the tables, the summary
//! and the exit status. The figures vary from run to run, so a table
//! row keeps its name and sample count and spells the rest as `*`, and
//! so does a summary's ratio; the benchmarks compared are far enough
//! apart that which one is fastest does not vary. Each benchmark runs a
//! fixed number of calls (`time: 0`, `warmupTime: 0`).

use std::path::{Path, PathBuf};
use std::process::Command;

const OPTS: &str = "const o = { time: 0, iterations: 5, warmupTime: 0, warmupIterations: 0 };\n";

const LOOP: &str = "() => { let s = 0; for (let i = 0; i < 1000000; i++) s += i; return s; }";

fn project(tag: &str, files: &[(&str, String)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-bench-command-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    for (name, src) in files {
        std::fs::write(dir.join(name), src).unwrap();
    }
    dir
}

/// A row of eleven columns as its name, nine `*` and its last column;
/// a summary line's ratio as `*`.
fn without_figures(out: &str) -> String {
    let mut s = String::new();
    for line in out.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        let indent = body.len() - body.trim_start().len();
        let (head, rest) = body.split_at(indent);
        let (mark, rest) = match rest.strip_prefix("\u{b7} ") {
            Some(r) => ("\u{b7} ", r),
            None => ("", rest),
        };
        let cells: Vec<&str> = rest
            .split("  ")
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .collect();
        if cells.len() == 11 {
            s.push_str(&format!(
                "{head}{mark}{} * * * * * * * * * {}\n",
                cells[0], cells[10]
            ));
        } else if let Some(at) = body.find("x faster than ") {
            s.push_str(&format!("    *{}\n", &body[at..]));
        } else {
            s.push_str(line);
        }
    }
    s
}

fn tr_bench(dir: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    let o = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("bench")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code(),
    )
}

const RUN: &str = "\n RUN  each sample includes one clock read; compare with tr's own readings\n";

// suites run after the suites in them, the file's own benchmarks last
#[test]
fn a_directory_s_bench_files_run_in_order_and_sum_up() {
    let a = format!(
        "import {{ bench, describe }} from \"tr:bench\";\n{OPTS}\
         bench(\"top\", () => 1, o);\n\
         describe(\"group\", () => {{\n  \
           bench(\"empty\", () => {{}}, o);\n  \
           bench(\"loop\", {LOOP}, {{ ...o, iterations: 3 }});\n  \
           describe(\"inner\", () => {{\n    bench(\"deep\", () => {{}}, o);\n  }});\n  \
         }});\n"
    );
    let b = format!(
        "import {{ bench, describe }} from \"tr:bench\";\n{OPTS}\
         describe(\"second\", () => {{\n  \
           bench(\"marked\", () => {{}}, o);\n\
         }});\n"
    );
    let dir = project(
        "dir",
        &[
            ("a.bench.ts", a),
            ("sub/b.benchmark.ts", b),
            ("c.ts", "x".into()),
        ],
    );
    let (out, err, code) = tr_bench(&dir, &[]);
    let expected = format!(
        "{RUN}
 \u{2713} a.bench.ts > group > inner
     name * * * * * * * * * samples
   \u{b7} deep * * * * * * * * * 5
   ! deep: mean is under ten clock ticks

 \u{2713} a.bench.ts > group
     name * * * * * * * * * samples
   \u{b7} empty * * * * * * * * * 5
   \u{b7} loop * * * * * * * * * 3
   ! empty: mean is under ten clock ticks

 \u{2713} a.bench.ts
     name * * * * * * * * * samples
   \u{b7} top * * * * * * * * * 5
   ! top: mean is under ten clock ticks

 \u{2713} sub/b.benchmark.ts > second
     name * * * * * * * * * samples
   \u{b7} marked * * * * * * * * * 5
   ! marked: mean is under ten clock ticks

 BENCH  Summary

  deep - a.bench.ts > group > inner

  empty - a.bench.ts > group
    *x faster than loop

  top - a.bench.ts

  marked - sub/b.benchmark.ts > second

"
    );
    assert_eq!(without_figures(&out), expected);
    assert_eq!(err, "");
    assert_eq!(code, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

// setup and teardown around the warmup and the run, each loop after one
// untimed call (an async function's too); its promise is awaited
#[test]
fn setup_teardown_and_async_functions() {
    let a = "import { bench } from \"tr:bench\";\n\
             let n = 0;\n\
             bench(\"count\", () => { n++; }, { time: 0, iterations: 7, warmupTime: 0, warmupIterations: 2,\n  \
               setup: (t: any, mode: string) => console.log(\"setup\", t.name, mode, n),\n  \
               teardown: (t: any, mode: string) => console.log(\"teardown\", t.name, mode, n) });\n\
             let done = 0;\n\
             bench(\"async\", async () => { await Promise.resolve(1); done++; }, \
               { time: 0, iterations: 4, warmupTime: 0, warmupIterations: 0, \
               teardown: () => console.log(\"done\", done) });\n"
        .to_string();
    let dir = project("hooks", &[("a.bench.ts", a)]);
    let (out, err, code) = tr_bench(&dir, &[]);
    let out = without_figures(&out);
    let head = format!(
        "{RUN}setup count warmup 0\nteardown count warmup 3\nsetup count run 3\n\
         teardown count run 11\ndone 1\ndone 6\n\n \u{2713} a.bench.ts\n     \
         name * * * * * * * * * samples\n   \u{b7} count * * * * * * * * * 7\n   \
         \u{b7} async * * * * * * * * * 4\n"
    );
    assert!(out.starts_with(&head), "{out}");
    assert_eq!(err, "");
    assert_eq!(code, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

// a benchmark that throws reports no figures and fails the run; with
// `throws: true` the file stops there
#[test]
fn a_throwing_benchmark_fails_the_run() {
    let a = format!(
        "import {{ bench, describe }} from \"tr:bench\";\n{OPTS}\
         describe(\"errors\", () => {{\n  \
           bench(\"ok\", {LOOP}, o);\n  \
           bench(\"boom\", () => {{ throw new Error(\"bad thing\"); }}, o);\n\
         }});\n\
         describe(\"stops\", () => {{\n  \
           bench(\"fatal\", () => {{ throw new Error(\"thrown\"); }}, {{ ...o, throws: true }});\n  \
           bench(\"after\", () => {{}}, o);\n\
         }});\n\
         describe(\"never\", () => {{\n  bench(\"x\", () => {{}}, o);\n}});\n"
    );
    let dir = project("throws", &[("a.bench.ts", a)]);
    let (out, err, code) = tr_bench(&dir, &[]);
    let expected = format!(
        "{RUN}
 \u{2713} a.bench.ts > errors
     name * * * * * * * * * samples
   \u{b7} ok * * * * * * * * * 5
   \u{b7} boom * * * * * * * * * 0

 \u{2713} a.bench.ts > stops
     name * * * * * * * * * samples
   \u{b7} fatal * * * * * * * * * 0
   \u{2193} after [skipped]

 \u{276f} a.bench.ts failed

 BENCH  Summary

  ok - a.bench.ts > errors
    *x faster than boom

"
    );
    assert_eq!(without_figures(&out), expected);
    assert_eq!(
        err,
        " FAIL  a.bench.ts > errors > boom\nError: bad thing\n \
         FAIL  a.bench.ts > stops > fatal\nError: thrown\n"
    );
    assert_eq!(code, Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

// node:test's tests in a bench file run as node:test runs them, beside
// the benchmarks; a suite body's await keeps what follows in the suite
#[test]
fn a_bench_file_may_hold_node_test_tests() {
    let a = format!(
        "import {{ bench, describe }} from \"tr:bench\";\n\
         import {{ test }} from \"node:test\";\n{OPTS}\
         describe(\"later\", async () => {{\n  \
           await Promise.resolve();\n  \
           bench(\"after await\", () => {{}}, o);\n\
         }});\n\
         test(\"runs\", () => console.log(\"test ran\"));\n"
    );
    let dir = project("node-test", &[("a.bench.ts", a)]);
    let (out, err, code) = tr_bench(&dir, &[]);
    let out = without_figures(&out);
    let table = " \u{2713} a.bench.ts > later\n     name * * * * * * * * * samples\n   \
                 \u{b7} after await * * * * * * * * * 5\n";
    assert!(out.contains(table), "{out}");
    assert!(out.contains("test ran\n"), "{out}");
    assert_eq!((err.as_str(), code), ("", Some(0)), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_bench_file_is_an_error() {
    let dir = project("none", &[("a.test.ts", "x".into())]);
    let (out, err, code) = tr_bench(&dir, &[]);
    assert_eq!(
        (out.as_str(), err.as_str(), code),
        ("", "error: no bench files found\n", Some(1))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
