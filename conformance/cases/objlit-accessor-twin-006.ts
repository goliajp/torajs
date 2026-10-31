// an object literal's setter storing into an outer binding of a
// container type still runs with the receiver §10.1.9.2 OrdinarySet
// hands it: an object inheriting from the literal, or the receiver
// argument of Reflect.set
let seen: Map<string, number> | undefined = undefined;
let names: string[] = [];
let log: string[] = [];
function mk() {
  return {
    _v: 2,
    set m(v: string) {
      const mm = new Map<string, number>();
      mm.set(v, this._v);
      seen = mm;
    },
    set n(v: string) {
      names = [v, v + "!"];
      this._v = v.length;
    },
    set p(v: string) {
      log.push(v);
      log = log.slice(-2);
      this._v += 1;
    },
  };
}
const lit = mk();
lit.m = "a";
console.log(seen!.get("a"));
const child = Object.create(lit);
child._v = 7;
child.m = "b";
console.log(seen!.get("b"));
Reflect.set(lit, "m", "c", { _v: 11 });
console.log(seen!.get("c"));
child.n = "qq";
console.log(names.join(","), child._v, lit._v);
const other = { _v: 0 };
Reflect.set(lit, "n", "rrr", other);
console.log(names.join(","), other._v, lit._v);
child.p = "x";
Reflect.set(lit, "p", "y", other);
lit.p = "z";
console.log(log.join(","), child._v, other._v, lit._v);
