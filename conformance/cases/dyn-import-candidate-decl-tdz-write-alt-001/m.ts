// §13.15.2 / §9.1.1.1.5 — writes alternating two bindings, nested in
// one another's right-hand sides: each runs its right-hand side, then
// throws at its own PutValue while its binding is uninitialized
function side(): number { console.log("side"); return 1; }
function tag(v: string): string { console.log("tag", v); return v + "!"; }
function put(): void {
  x = y = x = y = x = y = x = y = x = y = x = y = x = y = x = y = x = y = x = y = x = y = x = y = side();
}
function wrap(): void {
  s = tag(t = tag(s = tag(t = tag("a"))));
}
function report(e: any): void {
  console.log("threw", e && e.constructor && e.constructor.name, e && e.message);
}
try { put(); } catch (e: any) { report(e); }
try { wrap(); } catch (e: any) { report(e); }
export let x: number = 0;
export let t: string = "t0";
try { put(); } catch (e: any) { report(e); }
try { wrap(); } catch (e: any) { report(e); }
console.log(t);
export let y: number = 0;
export let s: string = "s0";
put();
wrap();
console.log(x, y, s, t);
console.log(x = y = 5, x + y);
export const z = x + y;
