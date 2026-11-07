// two object literals whose methods name each other: the later one's
// type is taken before the earlier binding is in scope, and that must
// not cost the method its capture
var a = { m() { return b.x; } };
var b = { x: 1, n() { return a; } };
console.log(a.m(), b.n() === a);
let c = { y: 2, m() { return d.z + 1; } };
let d = { z: 3, n() { return c.y; } };
console.log(c.m(), d.n());
var proto = { p: "ok" };
var proto2 = { p: "bad" };
var obj = {
  __proto__: proto,
  m() {
    return super[key];
  },
};
var key = {
  toString() {
    Object.setPrototypeOf(obj, proto2);
    return "p";
  },
};
console.log(obj.m());
