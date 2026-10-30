// Strict code turns a getter-only accessor's [[Set]] refusal into a
// TypeError (§6.2.5.6 step 6.b → §10.1.9.2 step 3). The typed lane
// knows the literal declared no setter, so the write raises after the
// right-hand side evaluates; the getter is still what reads back.
const o = { get p() { return "a"; } };
let order: string[] = [];
function rhs(): string { order.push("rhs"); return "b"; }
try { o.p = rhs(); console.log("no throw"); } catch (e) { console.log(e instanceof TypeError, (e as any).name); }
console.log(order.join(","), o.p);
const n = { get v() { return 1; } };
try { n.v += 1; console.log("no throw"); } catch (e) { console.log(e instanceof TypeError, n.v); }
try { n.v++; console.log("no throw"); } catch (e) { console.log(e instanceof TypeError, n.v); }
function inner(): number {
  let k = 0;
  try { o.p = "c"; } catch (e) { k = e instanceof TypeError ? 1 : 2; }
  return k;
}
console.log(inner());
class C {
  get q(): number { return 3; }
  m(): string {
    try { this.q = 4; return "no throw"; } catch (e) { return String(e instanceof TypeError) + " " + (e as any).name; }
  }
}
console.log(new C().m());
const c = new C();
try { c.q = 9; console.log("no throw"); } catch (e) { console.log(e instanceof TypeError, c.q); }
const t = { s: [1, 2], get g() { return 0; } };
try { t.g = t.s.length; } catch (e) { console.log("caught", t.s.length, t.g); }
for (let i = 0; i < 3; i++) {
  try { o.p = "x" + i + order.length; } catch (e) { order.push("t" + i); }
}
console.log(order.join(","), o.p);
