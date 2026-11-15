//! A cell of a wider layout held in a slot typed with a narrower one
//! (a subclass instance in a base-class slot or array element, an
//! object literal with more fields than its slot's type) is released
//! whole once nothing reaches it: what its own layout adds, a cycle
//! through itself or a heap child, goes with it.
//!
//! Each program makes one such cell per iteration and drops it. The
//! peak resident set of a run at `10 * N` iterations must stay within
//! a bound of the run at `N`: a cell left behind each iteration grows
//! it by tens of bytes per iteration, megabytes at these counts.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::path::Path;
use std::process::Command;

const PRELUDE: &str = "class Base {
  n: number;
  constructor(n: number) { this.n = n; }
}
class Wide extends Base {
  other: Wide | null = null;
  s: string = \"\";
  held: Base | null = null;
  constructor(n: number) { super(n); }
}
type Narrow = { n: number };
type Ring = { n: number; self: Ring | null };
type Parent = { n: number; child: Base };
const count = parseInt(process.argv[2], 10);
let t = 0;
";

const PROGRAMS: [(&str, &str); 6] = [
    (
        "base-slot-ring",
        "function make(i: number): Base { const w = new Wide(i); w.other = w; return w; }
for (let i = 0; i < count; i++) { const b: Base = make(i); t += b.n; }
",
    ),
    (
        "base-slot-string",
        "function make(i: number): Base { const w = new Wide(i); w.s = String(i) + \"-\"; return w; }
for (let i = 0; i < count; i++) { const b: Base = make(i); t += b.n; }
",
    ),
    (
        "array-elem-ring",
        "function make(i: number): Wide { const w = new Wide(i); w.other = w; return w; }
for (let i = 0; i < count; i++) { const xs: Base[] = [make(i), new Base(i)]; t += xs[0].n + xs[1].n; }
",
    ),
    (
        "array-elem-child",
        "function make(i: number): Wide { const w = new Wide(i); w.held = new Base(i); return w; }
for (let i = 0; i < count; i++) { const xs: Base[] = [make(i), new Base(i)]; t += xs[0].n + xs[1].n; }
",
    ),
    (
        "literal-field-ring",
        "function make(i: number): Narrow { const o: Ring = { n: i, self: null }; o.self = o; return o; }
for (let i = 0; i < count; i++) { const l: Narrow = make(i); t += l.n; }
",
    ),
    (
        "literal-field-child",
        "function make(i: number): Narrow { const o: Parent = { n: i, child: new Base(i) }; return o; }
for (let i = 0; i < count; i++) { const l: Narrow = make(i); t += l.n; }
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
fn a_wider_cell_in_a_narrower_slot_is_released_whole() {
    let dir = std::env::temp_dir().join(format!("tr-wider-rss-{}", std::process::id()));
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
        if long.saturating_sub(short) > BOUND {
            grown.push(format!("{name}: {short} -> {long} bytes"));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(grown.is_empty(), "{}", grown.join("\n"));
}
