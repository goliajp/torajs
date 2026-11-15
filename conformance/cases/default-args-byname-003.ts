// a method reached through an any receiver still takes its own
// defaults, for a missing argument and for a written undefined
class Store {
  v = 0;
  set(k: number, v = 5) {
    this.v = k + v;
    return this;
  }
}
const o = new Store();
(o as any).set(1);
console.log(o.v);
(o as any).set(2, undefined);
console.log(o.v);
(o as any).set(3, 4);
console.log(o.v);
const a: any = new Store();
console.log(a.set(10).v, a.set(10, undefined).v);
const m = new Map();
console.log((m as any).set(1, undefined).get(1));
