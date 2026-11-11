// `f?.call(t, …)` hands `f` the explicit receiver, as `f.call(t, …)`
// does, and short-circuits to undefined on a nullish `f`.
class E {
  n = 1;
}
const e = new E();
function h(this: any, x: number) {
  return (this instanceof E ? "E" : typeof this) + ":" + x;
}
const g2: (this: any, x: number) => string = h;
console.log(g2?.call(e, 1), g2.call(e, 1));
const hs = [h];
console.log(hs[0]?.call(e, 2), hs[0].call(e, 2));
const o = { m: h };
console.log(o.m?.call(e, 3));
console.log(o?.m.call(e, 4));
console.log(g2?.apply(e, [5]));

const fs = [
  function (this: E, x: number) {
    return (this instanceof E ? "E" : typeof this) + ":" + x;
  },
];
const g = fs[0];
console.log(g?.call(e, 6));
console.log(fs[0]?.call(e, 7));

let n: ((this: any, x: number) => string) | undefined = undefined;
if (e.n > 5) n = h;
console.log(n?.call(e, 8));
console.log(fs[3]?.call(e, 9));
