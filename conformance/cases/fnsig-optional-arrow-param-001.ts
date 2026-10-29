// An optional fn-typed parameter of an arrow or function expression
// binds undefined when the call leaves it out (§10.2.1.4).
type F = (x: number) => number;
const dbl: F = x => x * 2;
function inc(x: number): number { return x + 1 }

const g = (o?: F): number => o ? o(1) : 0;
console.log(g(), g(dbl), g(inc), g(undefined))

const h = (a: number, o?: F): number => o ? o(a) : -a;
console.log(h(1), h(2, dbl), h(3, inc), h(4, undefined))

const fe = function (o?: F): string { return o === undefined ? "none" : String(o(5)) };
console.log(fe(), fe(dbl))

function outer(m: number): number {
  const local = (o?: F): number => o ? o(m) : m;
  return local() + local(x => x * 10)
}
console.log(outer(3))
