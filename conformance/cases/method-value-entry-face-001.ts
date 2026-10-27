// A static method or an async object-literal method read as a value
// is still that method (§10.2): it has its own name and length, no
// prototype and no [[Construct]]; an async one is an async function.
let K = 3;
class C {
  static s(a: number, b: number = K, c = a) { return a + b + c; }
  static w(x: number = K) { return x * 2; }
}
const f = C.s;
console.log(f(1), f(1, 2), f(1, 2, 3), f(1, undefined, 5));
console.log(f.name, f.length, typeof f, "prototype" in f);
try {
  new (f as any)(1);
  console.log("constructed");
} catch (e) {
  console.log(e instanceof TypeError);
}
const ws = [C.w];
console.log(ws[0](), ws[0](4), ws[0].name, ws[0].length);
const o = { async a(x: number = 4) { return x + 1; } };
const h = o.a;
const AsyncProto = Object.getPrototypeOf(async function () {});
console.log(h.length, "prototype" in h, Object.getPrototypeOf(h) === AsyncProto);
try {
  new (h as any)();
  console.log("constructed");
} catch (e) {
  console.log(e instanceof TypeError);
}
async function main() {
  console.log(await h(), await h(9), await o.a());
}
main();
