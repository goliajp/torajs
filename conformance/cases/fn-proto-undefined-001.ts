// a function's `prototype` set to undefined stays undefined: reads answer
// it, §7.3.22 OrdinaryHasInstance step 5 throws on it, and construction
// falls back to %Object.prototype%
function F() {}
F.prototype = undefined as any;
try {
  console.log(({}) instanceof F);
} catch (e: any) {
  console.log(e instanceof TypeError);
}
console.log(String(F.prototype), String((F as any)["prototype"]), "prototype" in F, Object.hasOwn(F, "prototype"));
function mk(): any {
  return function (this: any) {
    this.a = 1;
  };
}
const G: any = mk();
G.prototype = undefined;
for (const lhs of [{}, [], () => 1, 1, "s", null, undefined] as any[]) {
  try {
    console.log(lhs instanceof G);
  } catch (e: any) {
    console.log("TypeError", e instanceof TypeError);
  }
}
console.log(String(G.prototype), String(Object.getOwnPropertyDescriptor(G, "prototype").value));
const o = new G();
console.log(o.a, Object.getPrototypeOf(o) === Object.prototype);
const r = Reflect.construct(G, []);
console.log(r.a, Object.getPrototypeOf(r) === Object.prototype);
console.log(Object.getPrototypeOf(Reflect.construct(Object, [], G)) === Object.prototype);
const fe = function () {};
(fe as any).prototype = undefined;
try {
  console.log(({}) instanceof fe);
} catch (e: any) {
  console.log(e instanceof TypeError);
}
function T(this: any) {
  this.b = 2;
}
(T as any).prototype = undefined;
const t = new (T as any)();
console.log(t.b, Object.getPrototypeOf(t) === Object.prototype);
G.prototype = { z: 1 };
console.log(({}) instanceof G, Object.create(G.prototype) instanceof G, new G().z);
function U() {}
console.log(({}) instanceof U, new (U as any)() instanceof U, typeof U.prototype);
