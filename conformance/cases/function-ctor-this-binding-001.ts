// §10.2.1.2 OrdinaryCallBindThis for a sloppy dynamic function: an
// undefined / null thisArg binds the global object, any other thisArg
// goes through ToObject — so `.call(o)`, a method call and `new` all
// see their own receiver, never the global object.
const obj: any = { tag: "obj" };
const f: any = Function("this.x = 1; return this");
const r: any = f.call(obj);
console.log(r === obj, r === globalThis, obj.x, (globalThis as any).x);
console.log(f() === globalThis, f.call(null) === globalThis);
const t: any = Function("return typeof this");
console.log(t(), t.call(1), t.call("s"), t.call(null), t.call(undefined));
const n: any = Function("this.y = 2");
const made: any = new n();
console.log(made.y, (globalThis as any).y);
const o2: any = { m: Function("return this.tag"), tag: "o2" };
console.log(o2.m());
const boxed: any = Function("return this").call(5);
console.log(typeof boxed, boxed + 1);
console.log("done");
