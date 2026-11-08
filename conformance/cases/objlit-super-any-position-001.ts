// An object literal's methods read `super` off the literal itself
// wherever the literal is written: an argument, a property store, a
// return value, a callback body, and once per evaluation
const proto: any = { x: 5, m() { return "pm:" + this.y; } };
const r = Object.setPrototypeOf(
  { y: 1, t() { return super.x + ":" + super.m() + ":" + super["x"]; } },
  proto,
).t();
console.log(r);

function B() {}
B.prototype = {
  test() { return super.toString === Object.prototype.toString; },
};
console.log((new (B as any)()).test());

function make(p: any) {
  return Object.setPrototypeOf({ get() { return super.x; } }, p);
}
const a = make({ x: "a" });
const b = make({ x: "b" });
console.log(a.get(), b.get());

[1, 2].forEach((i) => {
  const o = Object.setPrototypeOf({ n: i, k() { return super.x + this.n; } }, proto);
  console.log(o.k());
});

const arrowed = Object.setPrototypeOf(
  { y: 7, m() { const f = () => super.m(); return f(); } },
  proto,
);
console.log(arrowed.m());

// a write lands on the receiver; an update reads off the base
const w: any = Object.setPrototypeOf({ x: 0, z: 0, set(v: number) { super.x = v; super["z"] = v + 1; return this.x + this.z; } }, proto);
console.log(w.set(10), proto.x);
const u: any = Object.setPrototypeOf({ x: 0, bump() { super.x++; ++super["x"]; return this.x; } }, proto);
console.log(u.bump(), proto.x);
