// `Object.assign` onto an instance spelled `as any` sets each source
// key: a value the field's slot cannot hold, and a key the class does
// not declare, are kept as they are.
class Q {
  x = 1;
  sum() {
    return this.x + 1;
  }
}
const q = new Q();
Object.assign(q as any, { x: "eight" });
console.log(q.sum());
console.log((q as any).x);

class M {
  x = 1;
  y = "a";
  sum() {
    return this.x + 1;
  }
}
const m = new M();
const r = Object.assign(m as any, { x: 41, extra: true });
console.log(m.sum(), m.y, (m as any).extra, r === m);
