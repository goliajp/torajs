// a literal setter storing an array its receiver holds, through a
// method of the receiver rather than as a fresh array, into an outer
// number[] binding makes the binding that array, for the literal and
// for an object inheriting from it (§10.1.9.2 OrdinarySet)
let out: number[] = [];
function mk(seed: number) {
  return {
    _n: [seed, seed + 1],
    get() {
      return this._n;
    },
    set s(v: number) {
      out = this.get();
    },
  };
}
const lit = mk(1);
lit.s = 0;
out.push(8);
console.log(lit._n.join(), out === lit._n);
const child = Object.create(lit);
const held: any[] = [];
held.push(5.5);
held.push(6);
child._n = held;
child.s = 0;
child._n.push(9);
console.log(out.join(), out === child._n);
const c2 = Object.create(lit);
c2._n = [7, 8];
c2.s = 0;
out.push(10);
console.log(c2._n.join(), out === c2._n);
