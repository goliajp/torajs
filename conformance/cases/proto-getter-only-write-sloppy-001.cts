// A getter-only accessor inherited through `F.prototype = o` or
// Object.create: §10.1.9.2 OrdinarySet finds it on the chain, step 3
// refuses, and sloppy code discards the refusal — no own property is
// created, and the inherited getter still answers the read.
var o = { get p() { return "a"; } };
function T() {}
T.prototype = o;
var y = new (T as any)();
y.p = "b";
console.log(y.p, Object.keys(y).length, Object.getPrototypeOf(y) === o);
function inner() {
  function U() {}
  U.prototype = o;
  var w = new (U as any)();
  var r = (w.p = "c");
  return r + "/" + w.p;
}
console.log(inner());
var z = Object.create(o);
z.p = "d";
console.log(z.p, Object.keys(z).length);
class C { get g(): number { return 1; } }
const k: any = Object.create(new C());
k.g = 5;
console.log(Object.keys(k).length);
