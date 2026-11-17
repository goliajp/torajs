// A local holding `undefined` or `null` stored into an object literal's
// optional member keeps the value it holds, bare or asserted.
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
type S = { value: number | undefined | null; done: boolean };
function mk(): S {
  const h = undefined;
  return { value: h, done: false };
}
function mkn(): S {
  const h = null;
  return { value: h, done: false };
}
function f(x: number | undefined | null): string {
  return show(x);
}
function r(): number | undefined | null {
  const h = undefined;
  return h;
}
const h = undefined;
const v: number | undefined | null = h;
const a: any = mk();
const an: any = mkn();
console.log(show(mk().value), show(a.value), show(mkn().value), show(an.value), f(h), show(r()), show(v));

type T = { a: number | undefined | null; b: number | undefined | null };
function both(): T {
  const u = undefined;
  return { a: u as number | undefined | null, b: u };
}
function bothNull(): T {
  const n = null;
  return { a: n as number | undefined | null, b: n };
}
const s = both();
const sa: any = s;
console.log(s.a === s.b, sa.a === sa.b, show(s.a), show(s.b), show(sa.a), show(sa.b));
const t = bothNull();
const ta: any = t;
console.log(t.a === t.b, ta.a === ta.b, show(t.a), show(t.b), show(ta.a), show(ta.b));
