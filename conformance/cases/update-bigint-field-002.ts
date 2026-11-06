// `++` / `--` on a bigint property the class does not lay out as a plain
// slot, or one the program can turn into something else: a static
// field, a class accessor pair (the getter's answer is stepped, the
// setter stores it), a field `Object.defineProperty` makes an accessor
// whose getter answers a number (ToNumeric hands it back as a Number,
// so the update answers a Number), and a field an `any` write shadows
// with a string (ToNumeric makes it NaN).
class C {
  static n: bigint = 5n;
}
C.n++;
console.log(C.n);
console.log(++C.n, C.n--, C.n);

class D {
  #v: bigint = 5n;
  get n(): bigint {
    return this.#v;
  }
  set n(x: bigint) {
    console.log("set", x);
    this.#v = x;
  }
}
const d = new D();
const r = d.n++;
console.log(r, d.n);
console.log(--d.n, d.n);

class E {
  n: bigint = 5n;
}
const o = new E();
Object.defineProperty(o, "n", {
  get: () => 1,
  set(v) {
    console.log("set", v, typeof v);
  },
});
const a = o.n++;
console.log(a, typeof a);
const b = ++o.n;
console.log(b, typeof b);
const p = new E();
p.n++;
console.log(p.n);

class F {
  n: bigint = 5n;
  m: bigint = 1n;
}
const f = new F();
(f as any).n = "x";
const s = f.n++;
console.log(s, typeof s);
const q = new F();
console.log(q.n++, ++q.m, q.n, q.m);
