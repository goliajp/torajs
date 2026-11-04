// `const g: F = v as any` binds the value as it is (an `as` converts
// nothing): a callable Proxy keeps its identity and its [[Call]], so it
// is called, handed on as a callback, and read for its own `length`,
// `name`, `call`, `apply` and `bind`, at top level and in a function.
type F = (x: number) => number;
type C = (a: number, b: number) => number;
const g: F = new Proxy((x: number) => x * 2, {}) as any;
const c: C = new Proxy((a: number, b: number) => a - b, {}) as any;
console.log([1, 2].map(g), [3, 1, 2].sort(c), g(5));
console.log(g.length, JSON.stringify(g.name), g.call(null, 3), g.apply(null, [4]), g.bind(null, 5)());
Promise.resolve(1).then(g).then((v) => console.log("then", v));
function inner(): void {
  const raw: any = new Proxy(function twice(x: number) {
    return x * 2;
  }, {});
  const p: F = raw as any;
  console.log([1, 2].map(p), p(6), p.length, p.name);
  console.log(p.call(null, 1), p.apply(null, [2]), p.bind(null, 3)());
  const k: F = class {} as any;
  try {
    console.log(k(1));
  } catch (e) {
    console.log("class call threw", e instanceof TypeError);
  }
}
inner();
