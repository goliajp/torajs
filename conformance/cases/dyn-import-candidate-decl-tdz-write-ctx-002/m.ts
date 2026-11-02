// §13.15.2 — a write to a binding in its dead zone evaluates its
// right-hand side, typed by the binding's declared type, and then
// throws at the PutValue (§9.1.1.1.5): the calls inside it print first
function tag(v: string): string { console.log("tag", v); return v; }
function num(v: number): number { console.log("num", v); return v; }
function report(e: any): void {
  console.log("threw", e && e.constructor && e.constructor.name, e && e.message);
}
function putO(): void { o = { b: tag("y"), a: num(2) }; }
function putXs(): void { xs = [num(0)]; }
function putNs(): void { ns = [num(1)]; }
function putF(): void { f = (tag("f"), (k) => k * 2); }
function run(): void {
  try { putO(); } catch (e: any) { report(e); }
  try { putXs(); } catch (e: any) { report(e); }
  try { putNs(); } catch (e: any) { report(e); }
  try { putF(); } catch (e: any) { report(e); }
}
run();
export let o: { a: number; b: string } = { a: 1, b: "x" };
export let xs: any[] = [];
export let ns: number[] = [1, 2];
export let f: (n: number) => number = (n) => n;
console.log(o.a, o.b, xs.length, ns.length, f(3));
run();
console.log(o.a, o.b, xs.length, xs[0], ns.length, f(3));
