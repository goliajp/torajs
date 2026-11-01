// A write to an import-initialized binding is typed by the binding's
// declared type, in its dead zone (§13.15.2: it throws at the PutValue)
// and once initialized: an object literal in another field order, `[0]`
// into `any[]`, `[]` into `number[]`, an arrow with untyped parameters
// into a function slot (NamedEvaluation names it after the binding)
function report(e: any): void {
  console.log("threw", e && e.constructor && e.constructor.name, e && e.message);
}
function putO(): void { o = { b: "y", a: 2 }; }
function putXs(): void { xs = [0]; }
function putXsMixed(): void { xs = [0, "z"]; }
function putNs(): void { ns = []; }
function putF(): void { f = (k) => k * 2; }
function run(): void {
  try { putO(); } catch (e: any) { report(e); }
  try { putXs(); } catch (e: any) { report(e); }
  try { putXsMixed(); } catch (e: any) { report(e); }
  try { putNs(); } catch (e: any) { report(e); }
  try { putF(); } catch (e: any) { report(e); }
}
run();
export let o: { a: number; b: string } = { a: 1, b: "x" };
export let xs: any[] = [];
export let ns: number[] = [1, 2];
export let f: (n: number) => number = (n) => n;
console.log(o.a, o.b, xs.length, ns.length, f.name, f(3));
putXs();
console.log(xs.length, xs[0]);
run();
console.log(o.a, o.b, xs.length, xs[0], xs[1], ns.length, f.name, f(3));
ns.push(7);
xs.push("w");
console.log(ns[0], xs.length, xs[2]);
