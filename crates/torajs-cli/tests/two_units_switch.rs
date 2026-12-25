//! `TORAJS_BUILTIN_UNITS=error,streams` reads the `Error` hierarchy's
//! unit and the streams unit from `TORAJS_UNIT_DIR` and hands both to
//! the link. A program built so must run as the one linking the
//! hierarchy alone; a streams unit whose class tags do not follow the
//! hierarchy's, or no directory to read from, must stop the build.
//!
//! The units are the ones this tr writes (`tr debug unit --out`).

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Tells the classes of the hierarchy apart, and from two classes and a
/// layout of its own, by tag: which `instanceof` holds, which arm of a
/// catch runs, what the runtime's own errors are.
const PROGRAM: &str = "class Own { kind: string = \"own\"; }
class Other { n: number = 2; }
function raise(k: number) {
  if (k === 0) throw new Error(\"plain\");
  if (k === 1) throw new TypeError(\"type\");
  if (k === 2) throw new RangeError(\"range\");
  if (k === 3) throw new Own();
  if (k === 4) throw new Other();
  if (k === 5) throw { a: 1, b: \"two\" };
  const o: any = undefined;
  return o.x;
}
for (let k = 0; k < 7; k++) {
  try { raise(k); } catch (e: any) {
    if (e instanceof TypeError) console.log(k, \"type\", e.name, e instanceof Error);
    else if (e instanceof RangeError) console.log(k, \"range\", e.name, e.message, String(e));
    else if (e instanceof Error) console.log(k, \"error\", e.name, e.message, Error.isError(e));
    else if (e instanceof Own) console.log(k, \"own\", e.kind, Error.isError(e));
    else console.log(k, \"other\", e instanceof Other, JSON.stringify(e));
  }
}
";

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A directory of the test `name` holding [`PROGRAM`] as `main.ts`.
fn dir_with_program(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-two-units-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.ts"), PROGRAM).unwrap();
    dir
}

/// Write the unit `name` into `dir`; its class tags start after
/// `tag_base`, by default after those of the unit it depends on.
fn write_unit(dir: &Path, name: &str, tag_base: Option<u32>) {
    let mut tr = Command::new(env!("CARGO_BIN_EXE_tr"));
    tr.args(["debug", "unit", name, "--out"]);
    tr.arg(dir.join(format!("{name}.unit")));
    if let Some(n) = tag_base {
        tr.args(["--tag-base", &n.to_string()]);
    }
    let o = tr.output().unwrap();
    assert!(o.status.success(), "{name}: {}", text(&o.stderr));
}

/// Build the program of `dir` into `out` under
/// `TORAJS_BUILTIN_UNITS=<units>`, the units read from `from`.
fn build(dir: &Path, out: &Path, units: &str, from: Option<&Path>) -> Output {
    let mut tr = Command::new(env!("CARGO_BIN_EXE_tr"));
    tr.arg("build").arg(dir.join("main.ts")).arg("-o").arg(out);
    tr.env("TORAJS_BUILTIN_UNITS", units);
    tr.env("TORAJS_UNIT_STUB_DIAG", "1");
    match from {
        Some(units) => tr.env("TORAJS_UNIT_DIR", units),
        None => tr.env_remove("TORAJS_UNIT_DIR"),
    };
    tr.output().unwrap()
}

/// What running `bin` prints and how it exits.
fn run(bin: &Path) -> (String, String, Option<i32>) {
    let o = Command::new(bin).output().unwrap();
    (text(&o.stdout), text(&o.stderr), o.status.code())
}

#[test]
fn a_program_linking_both_units_runs_as_the_one_linking_the_error_unit() {
    let dir = dir_with_program("run");
    write_unit(&dir, "error", None);
    write_unit(&dir, "streams", None);
    let mut runs = Vec::new();
    for (units, linked) in [("error", 1), ("error,streams", 2)] {
        let out = dir.join(format!("main-{linked}"));
        let o = build(&dir, &out, units, Some(&dir));
        let diag = text(&o.stderr);
        assert!(o.status.success(), "{units}: {diag}");
        assert!(
            diag.contains(&format!("unit-targets units={linked} ")),
            "{units}: {linked} units were not linked: {diag}"
        );
        runs.push(run(&out));
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(runs[0].0.lines().count(), 7, "{:?}", runs[0]);
    assert_eq!(runs[0], runs[1], "error alone, then error,streams");
}

#[test]
fn a_streams_unit_whose_tags_do_not_follow_the_error_unit_s_stops_the_build() {
    let dir = dir_with_program("tags");
    write_unit(&dir, "error", None);
    write_unit(&dir, "streams", Some(1000));
    let out = dir.join("main");
    let o = build(&dir, &out, "error,streams", Some(&dir));
    let (err, built) = (text(&o.stderr), out.exists());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!o.status.success() && !built, "the build went through");
    assert!(
        err.contains("`streams` start at 1001") && err.contains("`error` end at "),
        "{err}"
    );
}

#[test]
fn both_units_without_a_directory_to_read_them_from_stop_the_build() {
    let dir = dir_with_program("no-dir");
    let out = dir.join("main");
    let o = build(&dir, &out, "error,streams", None);
    let (err, built) = (text(&o.stderr), out.exists());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!o.status.success() && !built, "the build went through");
    assert!(err.contains("TORAJS_UNIT_DIR names the directory"), "{err}");
}
