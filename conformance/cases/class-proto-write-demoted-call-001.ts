// A program that writes onto a class prototype calls a method on an
// `any` receiver with an argument of its own: the receiver is the
// member's object, never the first argument, whichever arm runs.
class C {
  tag = "C";
  m(v: any, w?: any): any {
    console.log("in m", (this as any).tag, typeof v, typeof w);
    return v;
  }
}
(C.prototype as any)[Symbol.iterator] = function () { return 1; };
var c: any = new C();
const lit = { tag: "lit" };
console.log(c.m(lit) === lit);
console.log(typeof c.m({}, (_: any) => {}));
console.log(typeof c.m(1, lit));
try { c.m({}); } catch (e) { console.log("caught", (e as any).message); }
(C.prototype as any).m = function (v: any) { return "patched " + typeof v; };
console.log(c.m(lit), c.m({}));
const t = new C();
console.log(t.m(lit));

const stack = new DisposableStack();
const res = {};
console.log(stack.adopt(res, (_: any) => { console.log("dispose"); }) === res);
var s2: any = new DisposableStack();
console.log(s2.adopt({}, (_: any) => {}) !== undefined, typeof s2.adopt(1, (_: any) => {}));
stack.dispose();
s2.dispose();
console.log(stack.disposed, s2.disposed);
