// `??` over a pointer-shaped lhs whose rhs takes the lhs's type from it
// (an empty array, a `new Map()`, an object literal of the same fields
// or optional ones left out): the join keeps the lhs's type, and reads
// past the end still take the rhs
interface Foo {
  v: number;
}
interface Cfg {
  a?: number;
  b?: string;
}
class Tree {
  kids: Tree[] = [];
  constructor(public n: number) {}
  count(): number {
    return (this.kids ?? []).length;
  }
}
function len(xs: number[]): number {
  return (xs ?? []).length;
}
const rows: number[][] = [[1]];
console.log(len([1, 2, 3]), (rows[3] ?? []).length, (rows[0] ?? []).length);
const r3 = rows[3] ?? [];
r3.push(4.5);
console.log(r3[0] + 1, r3.length, rows.length);
const t = new Tree(1);
t.kids.push(new Tree(2));
console.log(t.count(), t.kids[0].count());
function cfgA(cfg: Cfg): number {
  const c = cfg ?? {};
  return c.a ?? -1;
}
console.log(cfgA({ a: 3 }), cfgA({}));
const xs: Foo[] = [{ v: 1 }];
const miss = xs[5] ?? { v: 7 };
const hit = xs[0] ?? { v: 7 };
console.log(miss.v, hit.v, JSON.stringify(miss), Object.keys(hit).length);
const wider = xs[5] ?? { v: 2, w: 3 };
console.log(wider.v, JSON.stringify(wider), Object.keys(wider).length);
const ms: Map<string, number>[] = [];
const m = ms[0] ?? new Map();
m.set("k", 1.5);
console.log(m.get("k"), m.size, ms.length);
const typedMiss = ms[1] ?? new Map<string, number>([["z", 2]]);
console.log(typedMiss.get("z"));
