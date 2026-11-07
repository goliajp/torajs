// a top-level assertion out of `any` in other statement shapes (an
// exported binding, a parenthesized or doubled assertion, a pattern)
// keeps the value it asserts, which a later write changes; a `??` over
// an asserted undefined with an rhs of another type is that rhs
interface Foo {
  v: number;
}
const raw: any = { v: 1 };
export const f = raw as Foo;
const p = (raw as Foo);
const q = raw as unknown as Foo;
const { v } = raw as Foo;
raw.v = 9;
function read(): string {
  return `${f.v} ${p.v} ${q.v} ${v}`;
}
console.log(f.v, p.v, q.v, v, read());
const u: any = undefined;
const cs = u as Set<number>;
const ok = new Set<number>([1]);
console.log(typeof (cs ?? "s"), cs ?? "s", (ok ?? "s") === ok);
function inBody(): string {
  return `${typeof (cs ?? 1)} ${cs ?? 1}`;
}
console.log(inBody());
