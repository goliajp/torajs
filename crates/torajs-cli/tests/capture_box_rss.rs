//! A ring that passes through a capture box (the cell a binding lives
//! in once a closure captures it and something writes it) is reclaimed
//! once nothing outside it reaches it: a closure env holding the box,
//! the box holding an object, the object holding the closure; the same
//! with several envs on one box, an `any` box, a suspended async frame
//! or generator holding the box.
//!
//! Each program makes one such ring per iteration and drops it,
//! leaving the collections to the runtime. The peak resident set of a
//! run at `10 * N` iterations must stay within a bound of the run at
//! `N`: a ring left behind each iteration grows it by a hundred bytes
//! or more per iteration, tens of megabytes at these counts.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::path::Path;
use std::process::Command;

const PRELUDE: &str = "type Ev = { id: number; cbs: any[] };
const count = parseInt(process.argv[2], 10);
const spare: Ev = { id: -1, cbs: [] };
let t = 0;
function never(): Promise<number> { return new Promise<number>(() => {}); }
";

const PROGRAMS: [(&str, &str); 8] = [
    (
        "self-const",
        "function make(id: number, cb: () => number): Ev { return { id: id, cbs: [cb] }; }
for (let k = 0; k < count; k++) { const x = make(k, () => x.id); x.cbs.push(() => x.id * 2); t += x.cbs[1](); }
",
    ),
    (
        "let-two-closures",
        "for (let k = 0; k < count; k++) {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id); x.cbs.push(() => x.id * 2);
  if (k < 0) x = spare;
  t += x.cbs[0]();
}
",
    ),
    (
        "any-box",
        "for (let k = 0; k < count; k++) {
  let x: any = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  if (k < 0) x = 1;
  t += x.cbs[0]();
}
",
    ),
    (
        "forward-box",
        "function f(k: number): number {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => read());
  function read(): number { if (k < 0) x = spare; return x.id; }
  return x.cbs[0]();
}
for (let k = 0; k < count; k++) t += f(k);
",
    ),
    (
        "async-abandoned",
        "async function wait(k: number): Promise<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  await never();
  if (k < 0) x = spare;
  return x.id;
}
for (let k = 0; k < count; k++) { wait(k); t++; }
",
    ),
    (
        "async-collected",
        "async function wait(k: number): Promise<number> {
  let keep: any = null;
  const peek = () => keep;
  const p = new Promise<number>((r) => { keep = r; });
  const v = await p;
  return v + k + (peek() === null ? 0 : 1);
}
for (let k = 0; k < count; k++) { wait(k); t++; }
",
    ),
    (
        "async-collected-aside",
        "async function wait(k: number): Promise<void> {
  let keep: any = null;
  let extra: any = { k: k };
  const peek = () => (extra === null ? null : keep);
  try { throw new Error(\"aside\"); } finally {
    const p = new Promise<number>((r) => { keep = r; extra = { k: k + 1 }; });
    await p;
    t += peek() === null ? 0 : 1;
  }
}
for (let k = 0; k < count; k++) { wait(k).catch(() => {}); t++; }
",
    ),
    (
        "generator",
        "function* gen(k: number): Generator<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  yield x.cbs[0]();
  if (k < 0) x = spare;
  yield x.id;
}
for (let k = 0; k < count; k++) { const g = gen(k); t += g.next().value; }
",
    ),
];

/// Iterations of the shorter run; the longer one runs ten times as
/// many.
const N: u64 = 30_000;

/// The most the peak resident set may grow from the shorter run to
/// the longer one.
const BOUND: u64 = 2 << 20;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The peak resident set of `bin` run with `count`, in bytes, as
/// `/usr/bin/time -l` reports it.
fn peak_rss(bin: &Path, count: u64) -> u64 {
    let o = Command::new("/usr/bin/time")
        .arg("-l")
        .arg(bin)
        .arg(count.to_string())
        .output()
        .unwrap();
    let err = text(&o.stderr);
    assert!(o.status.success(), "{} {count}: {err}", bin.display());
    let line = (err.lines())
        .find(|l| l.contains("maximum resident set size"))
        .unwrap_or_else(|| panic!("{} {count}: no peak in {err}", bin.display()));
    line.split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn a_ring_through_a_capture_box_is_reclaimed() {
    let dir = std::env::temp_dir().join(format!("tr-capbox-rss-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut grown = Vec::new();
    for (name, body) in PROGRAMS {
        let src = dir.join(format!("{name}.ts"));
        std::fs::write(&src, format!("{PRELUDE}{body}console.log(t);\n")).unwrap();
        let bin = dir.join(name);
        let o = Command::new(env!("CARGO_BIN_EXE_tr"))
            .arg("build")
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(o.status.success(), "{name}: {}", text(&o.stderr));
        let (short, long) = (peak_rss(&bin, N), peak_rss(&bin, 10 * N));
        eprintln!("{name}: {short} -> {long} bytes");
        if long.saturating_sub(short) > BOUND {
            grown.push(format!("{name}: {short} -> {long} bytes"));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(grown.is_empty(), "{}", grown.join("\n"));
}
