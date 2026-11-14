//! A program that links the `Error` hierarchy from its unit
//! (`TORAJS_BUILTIN_UNITS=error`) must print and exit as the same
//! program with the hierarchy compiled from source.
//!
//! Each program below is built both ways and run; the build linking
//! the unit must report that the classes landed as stubs, so a program
//! that fell back to source compares nothing and fails. The unit is the
//! one tr carries, or the `error.unit` in `TORAJS_UNIT_DIR` when the
//! caller sets it, which is how a unit file is checked.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::path::Path;
use std::process::{Command, Output};

const PROGRAMS: [(&str, &str); 6] = [
    (
        "runtime-type-error",
        "function read(o: any) { return o.x.y; }
try { read({}); } catch (e: any) {
  console.log(e instanceof TypeError, e instanceof Error, e instanceof RangeError);
  console.log(e.name, typeof e.message, typeof e.stack);
}
",
    ),
    (
        "constructed",
        "const e = new RangeError(\"out of range\", { cause: 7 });
console.log(e.name, e.message, e.cause, String(e));
console.log(Object.keys(e).length, e.stack);
const plain = Error(\"no new\");
console.log(plain instanceof Error, plain.message, plain.toString());
console.log(Error.isError(e), Error.isError({}), Error.isError(plain));
",
    ),
    (
        "unwinds",
        "function deep(n: number): number {
  if (n > 3) throw new EvalError(\"deep \" + n);
  return deep(n + 1) + 1;
}
try { deep(0); } catch (e: any) {
  console.log(e instanceof EvalError, e.name + \": \" + e.message);
}
try { throw new URIError(\"u\"); } catch (e: any) { console.log(String(e)); }
",
    ),
    (
        "runtime-raised",
        "try { new Array(-1); } catch (e: any) { console.log(e instanceof RangeError, e.name); }
try { decodeURIComponent(\"%\"); } catch (e: any) { console.log(e instanceof URIError, e.name); }
try { JSON.parse(\"{\"); } catch (e: any) { console.log(e instanceof SyntaxError, e.name); }
try { (undefined as any)(); } catch (e: any) { console.log(e instanceof TypeError, e.name); }
",
    ),
    (
        "aggregate",
        "const a = new AggregateError([new TypeError(\"t\"), 2], \"many\");
console.log(a.name, a.message, a.errors.length, a.errors[0] instanceof TypeError);
console.log(a instanceof Error, Object.prototype.toString.call(a));
",
    ),
    (
        "uncaught",
        "console.log(\"before\");
throw new TypeError(\"nobody catches this\");
",
    ),
];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Build `src` into `out`, linking the unit when `unit`; the output of
/// the build.
fn build(src: &Path, out: &Path, unit: bool) -> Output {
    let mut tr = Command::new(env!("CARGO_BIN_EXE_tr"));
    tr.arg("build").arg(src).arg("-o").arg(out);
    tr.env_remove("TORAJS_BUILTIN_UNITS");
    if unit {
        tr.env("TORAJS_BUILTIN_UNITS", "error");
        tr.env("TORAJS_UNIT_STUB_DIAG", "1");
    } else {
        tr.env_remove("TORAJS_UNIT_DIR");
    }
    let o = tr.output().unwrap();
    assert!(o.status.success(), "{}: {}", src.display(), text(&o.stderr));
    o
}

/// What running `bin` prints and how it exits.
fn run(bin: &Path) -> (String, String, Option<i32>) {
    let o = Command::new(bin).output().unwrap();
    (text(&o.stdout), text(&o.stderr), o.status.code())
}

#[test]
fn a_program_linking_the_error_unit_runs_as_the_one_compiled_from_source() {
    let dir = std::env::temp_dir().join(format!("tr-error-unit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut differing = Vec::new();
    for (name, program) in PROGRAMS {
        let src = dir.join(format!("{name}.ts"));
        std::fs::write(&src, program).unwrap();
        let whole = dir.join(format!("{name}-src"));
        let linked = dir.join(format!("{name}-unit"));
        build(&src, &whole, false);
        let diag = text(&build(&src, &linked, true).stderr);
        assert!(
            diag.contains("unit-stub error: stub "),
            "{name}: the unit was not linked: {diag}"
        );
        let (want, got) = (run(&whole), run(&linked));
        assert!(!want.0.is_empty(), "{name}: prints nothing");
        if want != got {
            differing.push(format!("{name}:\n source {want:?}\n unit   {got:?}"));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}
