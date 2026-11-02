// The rows of an argument-reading slot reached through `any`, through
// `.call` / `.apply`, and next to a rest parameter on another slot
// (whose values are its parameters).
class Q {
  m(a: number, b?: number) {
    let s = "Q " + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += " " + arguments[i];
    return s + " a=" + a + " b=" + b;
  }
  r(a: number, ...rest: number[]) {
    return "Q.r " + arguments[0] + " " + arguments[2] + " rest=" + rest.length;
  }
}
class R extends Q {
  m(a: number, b?: number) {
    let s = "R " + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += " " + arguments[i];
    return s + " a=" + a + " b=" + b;
  }
  r(a: number, ...rest: number[]) {
    return "R.r " + arguments[0] + " " + arguments[2] + " rest=" + rest.length;
  }
}
const q: Q = new R();
console.log((q as any).m(7, 8, 9));
console.log((q as any).m(7));
console.log(q.m(1, 2, 3, 4));
console.log(q.m.call(q, 5, 6, 7));
console.log(q.m.apply(q, [5]));
console.log(Q.prototype.m.call(q, 1, 2, 3));
const plain = new Q();
console.log((plain as any).m(3, 2, 1));
console.log(plain.m(9));
console.log(q.r(1, 2, 3));
console.log(plain.r(1));
