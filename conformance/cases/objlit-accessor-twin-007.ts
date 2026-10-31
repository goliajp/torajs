// An object literal's setter that writes a typed outer binding a value
// it reads off its receiver through a caught value or a closure: each
// runs on a foreign receiver and still stores what that receiver holds.
let caught: string = "";
let viaFn: string[] = [];
const lit = {
  items: ["a", "b"],
  set fail(v: number) {
    try {
      throw this.items[v];
    } catch (e) {
      caught = "caught " + e;
    }
  },
  set mapped(v: number) {
    viaFn = this.items.map((s: string) => s + v);
  },
};
const other = Object.create(lit);
other.items = ["x", "y", "z"];
other.fail = 2;
console.log(caught);
other.mapped = 3;
console.log(viaFn.join(","));
lit.mapped = 4;
console.log(viaFn.join(","));
