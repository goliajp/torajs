//! The source of tr's own `tr:bench` module: vitest 4's `bench(name,
//! fn, options?)` and `describe(name, fn)`, which groups the benchmarks
//! its body declares. Outside a `tr bench` build ([`bench_build`])
//! `bench` throws vitest's "`bench()` is only available in benchmark
//! mode." and `describe` only runs its body.
//!
//! In a bench build, once the declarations are done every suite's
//! benchmarks run, each suite after the suites in it, and print
//! vitest's table. A benchmark runs as tinybench 2.9 runs a task:
//! `setup(task, "warmup")`, one untimed call, the warmup loop,
//! `teardown`, then the same for `"run"`; a loop calls the function
//! until both `time` milliseconds and `iterations` calls are reached,
//! timing each call with `performance.now()`, so a sample includes one
//! clock read. The function's result is stored in a module binding, so
//! the call is not dropped as unused. A benchmark that throws reports
//! no figures and fails the file; with `throws: true` it stops the file
//! at once. Under `tr bench` (`TORAJS_BENCH_FILE` names the file) the
//! summary goes to `tr bench` behind a marker line, which prints every
//! file's together.

/// The part a bench build replaces with [`RUNNER`].
pub(super) const STUB: &str = r#"function __bench_declare(name: any, fn: any, options: any): void {
  throw new Error("`bench()` is only available in benchmark mode.");
}

export function describe(name?: any, fn?: any): void {
  if (typeof fn === "function") fn();
}
"#;

// vitest's `skip`, `only`, `todo`, `skipIf` and `runIf` are left out:
// a property of `bench` named like a method of a class in the program
// is called as that method (`bench.skip(...)` beside a class with a
// `skip` method fails to compile)
pub(super) const SRC: &str = r#"
export function bench(name?: any, fn?: any, options?: any): void {
  __bench_declare(name, fn, options);
}
"#;

/// The module's source `src` as a bench build reads it.
pub(in crate::modules) fn bench_build(src: String) -> String {
    src.replacen(STUB, RUNNER, 1)
}

const RUNNER: &str = r#"const __benches: any[] = [];
// the suites `describe` declares, under the file's own
const __bench_root: any = { name: "", parent: null, children: [] };
// the suite whose body is running; a benchmark declared now is its
let __bench_current: any = __bench_root;
// the promises of suite bodies that have not settled
const __bench_building: any[] = [];
let __bench_scheduled = false;
// where each call's result goes
let __bench_sink: any = undefined;
// a sample whose mean is under ten of these says more about the clock
let __bench_tick = 0;
let __bench_failed = false;
// tinybench's t-distribution critical values, for 1 to 120 degrees of
// freedom, as tinybench has them: its 115th (1.9819) is out of order,
// and is kept so that the margins agree with tinybench's
const __BENCH_T: number[] = [
  12.71, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.16, 2.145, 2.131, 2.12, 2.11, 2.101, 2.093, 2.086,
  2.08, 2.074, 2.069, 2.064, 2.06, 2.056, 2.052, 2.048, 2.045, 2.042, 2.0399, 2.0378, 2.0357, 2.0336, 2.0315, 2.0294, 2.0273, 2.0252, 2.0231, 2.021,
  2.0198, 2.0186, 2.0174, 2.0162, 2.015, 2.0138, 2.0126, 2.0114, 2.0102, 2.009, 2.0081, 2.0072, 2.0063, 2.0054, 2.0045, 2.0036, 2.0027, 2.0018, 2.0009, 2,
  1.9995, 1.999, 1.9985, 1.998, 1.9975, 1.997, 1.9965, 1.996, 1.9955, 1.995, 1.9945, 1.994, 1.9935, 1.993, 1.9925, 1.992, 1.9915, 1.991, 1.9905, 1.99,
  1.9897, 1.9894, 1.9891, 1.9888, 1.9885, 1.9882, 1.9879, 1.9876, 1.9873, 1.987, 1.9867, 1.9864, 1.9861, 1.9858, 1.9855, 1.9852, 1.9849, 1.9846, 1.9843, 1.984,
  1.9838, 1.9836, 1.9834, 1.9832, 1.983, 1.9828, 1.9826, 1.9824, 1.9822, 1.982, 1.9818, 1.9816, 1.9814, 1.9812, 1.9819, 1.9808, 1.9806, 1.9804, 1.9802, 1.98,
];
const __BENCH_HEAD: string[] = ["name", "hz", "min", "max", "mean", "p75", "p99", "p995", "p999", "rme", "samples"];

// a function given as the name names the benchmark, as vitest takes it
function __bench_declare(name: any, fn: any, options: any): void {
  if (typeof name === "function") name = name.name || "<anonymous>";
  if (options === null || typeof options !== "object") options = {};
  const b: any = { name: `${name}`, fn: fn, opts: options, suite: __bench_current, ran: false, failed: false, error: undefined, stats: null };
  __benches.push(b);
  __bench_schedule();
}

function __bench_schedule(): void {
  if (!__bench_scheduled) {
    __bench_scheduled = true;
    Promise.resolve().then(() => {
      __bench_main();
    });
  }
}

function __bench_thenable(v: any): boolean {
  return v !== null && (typeof v === "object" || typeof v === "function") && typeof v.then === "function";
}

function __bench_noop(): void {}

// the body runs now; what it declares, up to when the promise it may
// return settles, is the suite's
export function describe(name?: any, fn?: any): void {
  if (typeof name === "function") name = name.name || "<anonymous>";
  const outer = __bench_current;
  const s: any = { name: `${name}`, parent: outer, children: [] };
  outer.children.push(s);
  __bench_current = s;
  const r = typeof fn === "function" ? fn() : undefined;
  if (__bench_thenable(r)) {
    __bench_building.push(
      Promise.resolve(r).then(() => {
        __bench_current = outer;
      }),
    );
    __bench_schedule();
  } else __bench_current = outer;
}

function __bench_opt(o: any, key: string, value: number): number {
  const v = o[key];
  return v === undefined || v === null ? value : v;
}

// the smallest step `performance.now()` takes
function __bench_clock_tick(): number {
  let tick = Infinity;
  for (let k = 0; k < 5; k++) {
    const a = performance.now();
    let b = performance.now();
    while (b === a) b = performance.now();
    if (b - a < tick) tick = b - a;
  }
  return tick;
}

async function __bench_loop(b: any, time: number, iterations: number): Promise<any> {
  const fn = b.fn;
  // whether `fn` returns a promise, which each call then awaits
  let wait = false;
  try {
    const r = fn.call(b);
    wait = __bench_thenable(r);
    if (wait)
      try {
        await r;
      } catch (e) {}
  } catch (e) {}
  const samples: number[] = [];
  let total = 0;
  try {
    while (total < time || samples.length < iterations) {
      let d = 0;
      if (wait) {
        const t0 = performance.now();
        await fn.call(b);
        d = performance.now() - t0;
      } else {
        const t0 = performance.now();
        __bench_sink = fn.call(b);
        d = performance.now() - t0;
      }
      samples.push(d);
      total += d;
    }
  } catch (e) {
    b.failed = true;
    b.error = e;
    return null;
  }
  return samples;
}

function __bench_stats(samples: number[]): any {
  samples.sort((x: number, y: number) => x - y);
  const n = samples.length;
  let total = 0;
  for (const x of samples) total += x;
  const mean = total / n || 0;
  let sq = 0;
  for (const x of samples) sq += (x - mean) * (x - mean);
  const variance = sq / (n - 1) || 0;
  const sem = Math.sqrt(variance) / Math.sqrt(n);
  const df = Math.round(n - 1) || 1;
  const critical = df <= __BENCH_T.length ? __BENCH_T[df - 1] : 1.96;
  const at = (q: number): number => samples[Math.ceil(n * q) - 1];
  return {
    hz: 1000 / (total / n),
    min: samples[0],
    max: samples[n - 1],
    mean: mean,
    p75: at(0.75),
    p99: at(0.99),
    p995: at(0.995),
    p999: at(0.999),
    rme: ((sem * critical) / mean) * 100,
    n: n,
  };
}

async function __bench_task(b: any): Promise<void> {
  const o = b.opts;
  const setup: any = typeof o.setup === "function" ? o.setup : __bench_noop;
  const teardown: any = typeof o.teardown === "function" ? o.teardown : __bench_noop;
  b.ran = true;
  try {
    await setup(b, "warmup");
    await __bench_loop(b, __bench_opt(o, "warmupTime", 100), __bench_opt(o, "warmupIterations", 5));
    teardown(b, "warmup");
    if (b.failed) return;
    await setup(b, "run");
    const samples = await __bench_loop(b, __bench_opt(o, "time", 500), __bench_opt(o, "iterations", 10));
    teardown(b, "run");
    if (samples !== null) b.stats = __bench_stats(samples);
  } catch (e) {
    b.failed = true;
    b.error = e;
  }
}

// vitest's spelling: fixed to 4 places under 100, else 2, with commas
// every three characters from the point back
function __bench_num(x: number): string {
  const s = x.toFixed(x < 100 ? 4 : 2);
  const dot = s.indexOf(".");
  const whole = dot < 0 ? s : s.slice(0, dot);
  let out = "";
  for (let i = 0; i < whole.length; i++) {
    if (i > 0 && (whole.length - i) % 3 === 0) out += ",";
    out += whole[i];
  }
  return dot < 0 ? out : out + s.slice(dot);
}

function __bench_cells(b: any): string[] {
  const s = b.stats;
  if (s === null) return [b.name, "0.0000", "0.0000", "0.0000", "0.0000", "0.0000", "0.0000", "0.0000", "0.0000", "±0.00%", "0"];
  const nums = [s.hz, s.min, s.max, s.mean, s.p75, s.p99, s.p995, s.p999];
  const cells: string[] = [b.name];
  for (const x of nums) cells.push(__bench_num(x));
  cells.push(`±${s.rme.toFixed(2)}%`);
  cells.push(`${s.n}`);
  return cells;
}

function __bench_path(s: any, file: string): string {
  return s.parent === null ? file : __bench_path(s.parent, file) + " > " + s.name;
}

function __bench_print(own: any[], path: string, summary: string[]): void {
  const rows: string[][] = [__BENCH_HEAD];
  for (const b of own) if (b.ran) rows.push(__bench_cells(b));
  const widths: number[] = [];
  for (let i = 0; i < __BENCH_HEAD.length; i++) {
    let w = 0;
    for (const r of rows) if (r[i].length > w) w = r[i].length;
    widths.push(w);
  }
  const pad = (r: string[]): string => {
    const out: string[] = [];
    for (let i = 0; i < r.length; i++) out.push(i === 0 ? r[i].padEnd(widths[i]) : r[i].padStart(widths[i]));
    return out.join("  ");
  };
  console.log("");
  console.log(" ✓ " + path);
  console.log("     " + pad(__BENCH_HEAD));
  let i = 1;
  for (const b of own) {
    if (b.ran) console.log("   · " + pad(rows[i++]));
    else console.log(`   ↓ ${b.name} [skipped]`);
  }
  for (const b of own)
    if (b.stats !== null && b.stats.mean < 10 * __bench_tick) console.log(`   ! ${b.name}: mean is under ten clock ticks`);
  // the fastest, by mean, and how many times faster it is than the rest
  const ranked: any[] = [];
  for (const b of own) if (b.stats !== null) ranked.push(b);
  if (ranked.length === 0) return;
  ranked.sort((x: any, y: any) => x.stats.mean - y.stats.mean);
  for (const b of own) if (b.ran && b.stats === null) ranked.push(b);
  const top = ranked[0];
  summary.push(`  ${top.name} - ${path}`);
  for (let k = 1; k < ranked.length; k++) {
    const s = ranked[k].stats;
    const ratio = s === null ? NaN : s.mean / top.stats.mean;
    summary.push(`    ${ratio.toFixed(2)}x faster than ${ranked[k].name}`);
  }
  summary.push("");
}

// `s`'s benchmarks, after those of the suites in it; false once one
// with `throws` has thrown
async function __bench_suite(s: any, file: string, summary: string[]): Promise<boolean> {
  for (const c of s.children) if (!(await __bench_suite(c, file, summary))) return false;
  const own: any[] = [];
  for (const b of __benches) if (b.suite === s) own.push(b);
  if (own.length === 0) return true;
  const path = __bench_path(s, file);
  let go = true;
  for (const b of own) {
    if (!go) break;
    await __bench_task(b);
    if (b.failed) {
      __bench_failed = true;
      console.error(` FAIL  ${path} > ${b.name}`);
      console.error(`${b.error}`);
      if (b.opts.throws === true) go = false;
    }
  }
  __bench_print(own, path, summary);
  return go;
}

async function __bench_main(): Promise<void> {
  while (__bench_building.length > 0) await __bench_building.shift();
  __bench_tick = __bench_clock_tick();
  const named = process.env.TORAJS_BENCH_FILE;
  const file = named === undefined ? "<root>" : named;
  const summary: string[] = [];
  await __bench_suite(__bench_root, file, summary);
  if (named !== undefined) console.log("\u0001torajs-bench-summary");
  else {
    console.log("");
    console.log(" BENCH  Summary");
    console.log("");
  }
  for (const line of summary) console.log(line);
  if (__bench_failed) process.exit(1);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bench_build_replaces_the_stub() {
        let src = [STUB, SRC].concat();
        let out = bench_build(src);
        assert!(!out.contains(STUB));
        assert_eq!(out.matches("function __bench_declare(").count(), 1);
        assert_eq!(out.matches("export function describe(").count(), 1);
        assert!(out.ends_with(SRC));
    }
}
