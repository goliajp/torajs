// A function-typed slot an `any` value was stored into may hold a
// callable that is no closure (a Proxy over a function, a class
// object). Handed on as a callback — to an array method, a Map / Set
// walk, `Array.from`, a sort comparator, a promise reaction — it is
// called through its own [[Call]] (§7.3.14 Call): the proxy's target,
// and for a class object a TypeError at the call (§10.2.1 step 2).
type F = (x: number) => number;
type C = (a: number, b: number) => number;
const fs: F[] = [(x: number) => x];
fs[0] = new Proxy((x: number) => x * 4, {}) as any;
console.log("elem map", [1, 2].map(fs[0]));
console.log("elem filter", [1, 2, 3].filter(fs[0]), [1, 2].find(fs[0]), [1].every(fs[0]));
console.log("elem from", Array.from([1], fs[0]), Array.from(new Set([2]), fs[0]));
new Map([[1, 2]]).forEach(fs[0]);
const cs: C[] = [(a: number, b: number) => a - b];
cs[0] = new Proxy((a: number, b: number) => b - a, {}) as any;
console.log("elem sort", [3, 1, 2].sort(cs[0]));
class K {
  f: F = (x: number) => x;
  c: C = (a: number, b: number) => a - b;
}
const k = new K();
k.f = new Proxy((x: number) => x * 3, {}) as any;
k.c = new Proxy((a: number, b: number) => b - a, {}) as any;
console.log("field", [1, 2].map(k.f), [5, 9, 7].sort(k.c), [4].some(k.f));
new Set([8]).forEach(k.f);
function viaParam(cb: F, cmp: C): string {
  return [1, 2].map(cb).join() + " " + [2, 3, 1].sort(cmp).join();
}
console.log(
  "param",
  viaParam(new Proxy((x: number) => x + 10, {}) as any, new Proxy((a: number, b: number) => a - b, {}) as any),
);
function viaLet(): number[] {
  let h: F = (x: number) => x;
  h = new Proxy((x: number) => x * 6, {}) as any;
  return [1, 2].map(h).concat([3].filter(h));
}
console.log("let", viaLet());
function meta(f: F): string {
  return [f.length, JSON.stringify(f.name), f.call(null, 2), f.apply(null, [3]), f.bind(null, 4)()].join();
}
console.log("meta param", meta(new Proxy((x: number) => x * 5, {}) as any));
console.log("meta elem", meta(cs[0] as any), [fs[0].length, fs[0].call(null, 1), fs[0].bind(null, 2)()].join());
fs[0] = class {} as any;
try {
  console.log("class map", [1].map(fs[0]));
} catch (e) {
  console.log("class map threw", e instanceof TypeError);
}
cs[0] = class {} as any;
try {
  console.log("class sort", [2, 1].sort(cs[0]));
} catch (e) {
  console.log("class sort threw", e instanceof TypeError);
}
Promise.resolve(5).then(k.f).then((v) => console.log("then field", v));
Promise.resolve(6).then(fs[0]).then(
  (v) => console.log("then class", v),
  (e) => console.log("then class threw", e instanceof TypeError),
);
const fs2: F[] = [(x: number) => x];
fs2[0] = new Proxy((x: number) => x * 7, {}) as any;
Promise.reject(3).catch(fs2[0]).then((v) => console.log("catch elem", v));
