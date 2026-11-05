// A function-typed return handed an `any` value passes any callable on
// as it is (§7.2.3 IsCallable): a Proxy over a function is called
// through its target, a class object raises the TypeError of calling
// it without `new` at the call, and anything else reads as undefined
// there.
type F = (x: number) => number;
function viaProxy(k: number): F {
  const p = new Proxy((x: number) => x + k, {});
  return p as any;
}
function viaClass(): F {
  return class {} as any;
}
function viaNumber(): F {
  const n: any = 3;
  return n;
}
for (let i = 0; i < 3; i++) {
  const g = viaProxy(i);
  console.log(g(5), typeof g, viaProxy(10)(1));
}
const c = viaClass();
console.log(typeof c);
try {
  c(1);
} catch (e) {
  console.log("class call", e instanceof TypeError);
}
const fs2: F[] = [viaProxy(100), viaProxy(200)];
console.log(fs2.map((f) => f(1)).join());
try {
  viaNumber()(1);
} catch (e) {
  console.log("number call", e instanceof TypeError);
}
