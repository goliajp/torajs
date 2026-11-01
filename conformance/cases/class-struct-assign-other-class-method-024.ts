// Instances of other classes concatenated onto an array of a class
// type, as an array argument and as a single value, keep their own
// fields and run their own methods, whether their fields lead with
// the class's own or come in another order.
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  y = 7;
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
class Q {
  x = 3;
  z = 30;
  sum(): number {
    return this.x + this.z;
  }
}
const a: N[] = [new N()];
const b = a.concat([new P()]);
for (const v of b) console.log("each", v.x, v.sum());
const c: N[] = a.concat([new Q()], new P());
console.log("typed", c.length, c[1].x, c[1].sum(), c[2].x, c[2].sum());
const d = a.concat(new Q());
console.log("scalar", d[1].x, d[1].sum());
let total = 0;
for (const v of a.concat([new P(), new Q()], [new N()])) total += v.sum();
console.log("total", total);
const e = b.concat(c);
console.log("chain", e.length, e.map((v) => v.x).join(","), e[4].sum());
