// A type asserted on a property or element read keeps the Reference
// (§13.2.10): `(o.m as F)()` calls `o.m` with `o` as `this`, and
// `(a[0] as F)()` calls `a[0]` with `a` as `this`, as the plain call
// does, whatever face the assertion names.
type F = () => string;
class K {
  tag = "k";
  m(): string {
    return this === undefined ? "undef" : this.tag;
  }
  add(n: number): number {
    return n + this.tag.length;
  }
}
const k = new K();
console.log((k.m as F)());
console.log((k.m as () => string)());
console.log((k.m as any as F)());
console.log((k.m as unknown as F)());
console.log((k.m as any)());
console.log((k.add as (n: number) => number)(41));
console.log((k.add as any as (n: number) => number)(1) + 1);
const ks: K[] = [k];
console.log((ks[0].m as any as F)());
const s: string = (k.m as F)();
console.log(s.toUpperCase());

const o: any = { tag: "o", m() { return this === undefined ? "undef" : this.tag; } };
console.log((o.m as any as F)());
console.log((o.m as F)());
const arr: any = [function (this: any) { return Array.isArray(this) ? "arr" : String(this); }];
console.log((arr[0] as any as F)());
console.log((arr[0] as F)());
const ms: any[] = [k.m];
console.log((ms[0] as F)());
console.log((ms[0] as any as F)());

const lit = { tag: "lit", m(): string { return this === undefined ? "undef" : this.tag; } };
console.log((lit.m as F)());
console.log((lit.m as any as F)());
let hits = 0;
for (let i = 0; i < 1000; i++) if ((k.m as F)() === "k") hits++;
console.log(hits);
