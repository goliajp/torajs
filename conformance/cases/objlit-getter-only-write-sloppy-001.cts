// Sloppy code (a CommonJS script) discards a [[Set]] refusal: writing
// a getter-only accessor of a typed object literal or class instance
// writes nothing, the assignment answers its right-hand side, and
// compound / update forms read through the getter first (§10.1.9.2
// step 3, §6.2.5.6). A delete of the accessor turns the next write
// into an ordinary data property.
var o = { get p() { return "a"; } };
var r = (o.p = "b");
console.log(o.p, r);
function f() { o.p = "c"; return o.p; }
console.log(f());
var n = { get v() { return 1; } };
var c1 = (n.v += 1);
console.log(c1, n.v);
var c2 = n.v++;
console.log(c2, n.v);
var c3 = ++n.v;
console.log(c3, n.v);
var s = { tag: "x", get label() { return "L:" + this.tag; } };
var r2 = (s.label = "y" + s.tag);
console.log(r2, s.label);
class D {
  get q(): number { return 3; }
}
const d = new D();
var w = (d.q = 5);
console.log(w, d.q);
d.q += 2;
console.log(d.q);
var b = { get p() { return 1; } };
delete (b as any).p;
(b as any).p = 4;
console.log((b as any).p);
