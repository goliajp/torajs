// An optional call on a method that is statically there is the plain
// method call: class methods, builtin methods (whose own misses answer
// undefined), and results that keep their type.
const Z = process.argv.length > 99 ? 1 : 0;
function show(tag: string, v: unknown): void {
  console.log(tag, String(v), typeof v, v === undefined, v === null);
}
class C {
  n = 5;
  get1(): number { return this.n + 1; }
  twice(k: number): number { return this.n * k; }
  name(): string { return "c" + this.n; }
  arr(): number[] { return [this.n]; }
  maybe(k: number): number | undefined { return k > 0 ? this.n : undefined; }
}
class D extends C {
  get1(): number { return 100 + this.n; }
}
const c = new C();
show("method", c.get1?.());
show("method-arg", c.twice?.(3));
show("method-str", c.name?.());
console.log(c.twice?.(2) + 1, typeof c.name?.());
console.log(c.arr?.().length, c.arr?.()[0]);
show("maybe-undef", c.maybe?.(Z));
show("maybe-hit", c.maybe?.(Z + 1));
const e: C = Z === 0 ? new D() : new C();
show("override", e.get1?.());
const f: number[] = [1.5, 2.5];
const i: number[] = [1, 2];
const s: string[] = ["a", "b"];
const em: number[] = [];
const m = new Map<string, number>([["a", 1]]);
show("f64-at-miss", f.at?.(7));
show("f64-at-hit", f.at?.(1));
show("i64-at-miss", i.at?.(7));
show("str-at-miss", s.at?.(7));
show("pop-empty", em.pop?.());
show("find-miss", f.find?.((x) => x > 9));
show("find-hit", f.find?.((x) => x > 2));
show("map-get-miss", m.get?.("z"));
show("map-get-hit", m.get?.("a"));
