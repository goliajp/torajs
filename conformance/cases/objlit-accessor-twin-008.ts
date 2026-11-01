// an object literal's setter storing a value it reads off the receiver
// into an outer array binding runs with the receiver §10.1.9.2
// OrdinarySet hands it: an object inheriting from the literal, or the
// receiver argument of Reflect.set
let names: string[] = [];
let out: string[] = [];
let flags: boolean[] = [];
let nums: number[] = [];
let total = 0;
function mk(seed: number) {
  return {
    _n: ["p", "q"],
    _f: [true, false],
    _a: [seed, seed + 1],
    set s(v: string) {
      for (const n of this._n) {
        names = names.concat([n + v]);
      }
    },
    set t(v: string) {
      for (const n of this._n) {
        out = [n + v];
        total += n.length;
      }
    },
    set f(v: boolean) {
      flags = this._f.concat([v]);
    },
    set k(v: number) {
      nums = this._a.map((x) => x * v);
    },
  };
}
const lit = mk(1);
lit.s = "1";
lit.t = "2";
lit.f = true;
lit.k = 2;
console.log(names.join(), out.join(), total, flags.join(), nums.join());
const child = Object.create(lit);
child._n = ["zz"];
child._f = [false];
child._a = [5, 6, 7];
child.s = "3";
child.t = "4";
child.f = false;
child.k = 3;
console.log(names.join(), out.join(), total, flags.join(), nums.join());
Reflect.set(lit, "t", "5", { _n: ["r", "ss"] });
Reflect.set(lit, "k", 10, { _a: [4] });
console.log(out.join(), total, nums.join());
const grand = Object.create(child);
grand.s = "6";
console.log(names.join());
