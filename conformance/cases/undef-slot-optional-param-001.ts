// An absent optional parameter binds undefined, for array, class and
// function types, however the call is made.
class P {
  k = 3;
}
function f(a?: number[], b?: P, c?: (x: number) => number): string {
  return [a === undefined, b === undefined, c === undefined, typeof a, typeof b, typeof c].join(" ");
}
class M {
  m(a?: number[], b?: P): string {
    return `${a === undefined} ${b === undefined}`;
  }
}
console.log(f());
console.log(f(undefined, undefined, undefined));
console.log(f([1]));
console.log(f.apply(null, []));
const none: [] = [];
console.log(f(...none));
const o = new M();
const mm = o.m;
console.log(o.m());
console.log(mm.call(o));
