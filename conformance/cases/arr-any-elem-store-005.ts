// an array of numbers that takes an `any` element and is then handed
// to a `number[]` parameter of a class method, a constructor (with and
// without a parameter property) and a nested function: the callee
// reads the element as given
class S {
  sum(xs: number[]) {
    let s = "";
    for (const x of xs) s += typeof x + x + ";";
    return s;
  }
}
class B {
  constructor(public xs: number[]) {}
}
class C {
  xs: number[];
  constructor(xs: number[]) {
    this.xs = xs;
  }
}
const v: any = "q";
const a = [1, 2];
a.push(v);
console.log(new S().sum(a));
const b = new B(a);
console.log(b.xs.length, b.xs[2], typeof b.xs[2]);
const c = new C(a);
console.log(c.xs.length, c.xs[2], typeof c.xs[2]);
function outer(w: any) {
  function inner(xs: number[]) {
    return xs.length + ":" + xs[2] + ":" + typeof xs[2];
  }
  const d = [1, 2];
  d.push(w);
  return inner(d);
}
console.log(outer("z"), outer(null), outer(5));
