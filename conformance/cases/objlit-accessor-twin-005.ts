// an object literal's accessors reading `arguments`, and setters writing
// a number or string binding outside them, run with the receiver
// §10.1.8.1 OrdinaryGet / §10.1.9.2 OrdinarySet hand them
let total = 0;
let last = "";
function mk() {
  return {
    _v: 2,
    get g() {
      return this._v + arguments.length;
    },
    set s(v: number) {
      total += v;
      this._v = v * 10;
    },
    set q(v: number) {
      this._v = arguments[0] * 100 + arguments.length + v;
    },
    set t(v: string) {
      last = v + ":" + this._v;
    },
  };
}
const lit = mk();
console.log(lit.g, Reflect.get(lit, "g", { _v: 40 }));
const child = Object.create(lit);
child._v = 7;
console.log(child.g, lit.g);
child.s = 3;
console.log(total, child._v, lit._v);
const other = { _v: 1 };
Reflect.set(lit, "s", 5, other);
console.log(total, other._v, lit._v);
Reflect.set(lit, "t", "x", { _v: 99 });
console.log(last);
child.t = "y";
console.log(last);
lit.t = "z";
console.log(last);
const q = { _v: 0 };
Reflect.set(lit, "q", 4, q);
console.log(q._v, lit._v);
child.q = 6;
console.log(child._v, lit._v);
lit.q = 1;
console.log(lit._v);
