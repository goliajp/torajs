// `.call(thisArg, …)` / `.apply(thisArg, [...])` on a function value
// hand thisArg to the callee as its `this` (§20.2.3.3 / §20.2.3.1):
// a binding, an any parameter, a typed function parameter, a class
// method's callback, a method read off an object.
function show(this: any, a: any, b: any): string {
  return String(this && this.tag) + ":" + a + ":" + b;
}
const ctx = { tag: "ctx" };
const fv = show;
console.log(fv.call(ctx, 1, 2), fv.apply(ctx, [3, 4]));
function callIt(fn: any, c: any): void {
  console.log(fn.call(c, 5, 6), fn.apply(c, [7, 8]));
}
callIt(show, ctx);
function callTyped(fn: (a: any, b: any) => string, c: any): void {
  console.log(fn.call(c, 9, 10), fn.apply(c, [11, 12]));
}
callTyped(show, ctx);
const fe = function (this: any): string {
  return String(this && this.tag);
};
console.log(fe.call(ctx), fe.apply(ctx, []));
class H {
  #v: string[] = ["a", "b"];
  forEach(cb: (value: string, i: number, parent: H) => void, thisArg?: any): void {
    for (let i = 0; i < this.#v.length; i++) cb.call(thisArg, this.#v[i], i, this);
  }
  forEach2(cb: (value: string, i: number, parent: H) => void, thisArg?: any): void {
    for (let i = 0; i < this.#v.length; i++) cb.apply(thisArg, [this.#v[i], i, this]);
  }
}
const h = new H();
h.forEach(function (this: any, v: string, i: number) {
  console.log("fe", this && this.tag, v, i);
}, ctx);
h.forEach2(function (this: any, v: string, i: number) {
  console.log("fe2", this && this.tag, v, i);
}, ctx);
function decl(this: any, v: string): void {
  console.log("decl", this && this.tag, v);
}
h.forEach(decl, ctx);
h.forEach2(decl, ctx);
const obj: any = {
  tag: "obj",
  m() {
    return this.tag;
  },
};
const m = obj.m;
console.log(m.call(obj), m.apply(obj, []));
