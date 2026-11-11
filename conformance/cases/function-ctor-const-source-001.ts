// §20.2.1.1 — the argument texts of `Function(...)` / `new Function(...)`
// are read off the argument values, so a name bound once to a constant
// string, ahead of any statement that could run user code, is the same
// text written in place (`var source = '…'; Function(source)`, the
// staging/sm PrivateName/unicode-names shape).
var s = "return 1";
var p = "a";
var body = "return a * 2";
const q: any = "b, c";
var source = `class A {
  #℘ = 4;
  get() { return this.#℘; }
}
return new A().get();`;
console.log(Function(s)());
console.log(new Function(p, body)(21));
const sum: any = Function(q, "return b + c");
console.log(sum(2, 3), sum.length);
console.log(Function(source)());
console.log("done");
