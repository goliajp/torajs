// await at module top level of an operand whose type is a promise or null / undefined
class H {
  p: Promise<number> | undefined;
}
class O {
  p?: Promise<string> | null;
}
const h = new H();
console.log("before");
const a = await h.p;
console.log("field-u", typeof a, String(a));
const o = new O();
const b = await o.p;
console.log("opt-undef", typeof b, String(b));
o.p = null;
const c = await o.p;
console.log("opt-null", typeof c, String(c));
h.p = Promise.resolve(5);
const d = await h.p;
console.log("real", typeof d, String(d));
