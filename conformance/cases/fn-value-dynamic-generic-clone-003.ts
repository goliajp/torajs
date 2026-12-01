// beside a run-time address lookup, the any-widened clone of a generic
// function joins, inside a closure, a function-typed result that may be
// undefined
type F = (x: number) => number
type G = (c: boolean) => F | null
type U = (c: boolean) => F | undefined
function inc(x: number): number { return x + 1 }
function pick(c: boolean): F | null { return c ? inc : null }
function pickU(c: boolean): F | undefined { return c ? inc : undefined }
function join(o: F | undefined, g: G, c: boolean): string {
  const h = o ?? g(c)
  return h === null ? "null" : h === undefined ? "undef" : String(h(10))
}
function joinU(o: F | null, g: U, c: boolean): string {
  const h = o || g(c)
  return h === undefined ? "undef" : h === null ? "null" : String(h(10))
}
function keep(f: F | null): string { return f === null ? "null" : String(f(5)) }
function hold(g: G, c: boolean): string { return keep(g(c)) }
console.log(join(undefined, pick, true), join(undefined, pick, false), join((x) => x * 3, pick, false))
console.log(joinU(null, pickU, true), joinU(null, pickU, false), joinU((x) => x * 3, pickU, false))
console.log(hold(pick, true), hold(pick, false), keep((x) => x))
let n = 0
for (let i = 0; i < 100000; i++) if (join(undefined, pick, (i & 1) === 0) === "null") n++
console.log(n)
type N = { n: number };
let q: N | null = { n: 1 };
function nullQ(): boolean { q = null; return true }
function run(label: string, t: () => void): void {
  try { t() } catch (e) { console.log(label, (e as Error).constructor.name) }
  q = { n: 1 };
}
function idn<T>(x: T, y: N): number { return y.n }
const g = idn;
run("value", () => { if (q !== null && nullQ()) console.log(g(1, q)) });
console.log(g(1, { n: 3 }), idn("s", { n: 5 }));
type K = (x: number, y: N) => number;
function mk(c: boolean): K | undefined { return c ? (x: number, y: N) => 0 : undefined }
run("join", () => { const h = mk(false) ?? g; console.log(h(1, { n: 8 })) });
