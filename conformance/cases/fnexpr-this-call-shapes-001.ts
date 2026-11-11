// A function expression reading `this`, reached through spread, bind,
// Reflect.apply, a returned array, and builtins that call it.
class E {
  n = 1;
}
const e = new E();
const fs = [
  function (this: E, x: number) {
    return (this instanceof E ? "E" : typeof this) + ":" + x;
  },
];
const g = fs[0];
const xs = [3, 4];
console.log(g.call(e, ...xs));
console.log(fs[0].call(e, ...xs));
console.log(g.bind(e)(5));
console.log(fs[0].bind(e)(6));
console.log(Reflect.apply(g, e, [7]));
console.log(Reflect.apply(fs[0], e, [8]));
function getFs() {
  return fs;
}
console.log(getFs()[0].call(e, 1));
const rs = [
  function (this: unknown, m: string) {
    return typeof this + m;
  },
];
console.log("ab".replace(/a/, rs[0]));
const js = [
  function (this: any, k: string, v: any) {
    return k === "" ? v : typeof this + ":" + v;
  },
];
console.log(JSON.stringify({ a: 1 }, js[0]));
