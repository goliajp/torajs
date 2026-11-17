// `undefined as T` and `null as T` for a nullable `T` assert, they do
// not convert: the value stays `undefined` or `null`.
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
type S = { value: number | undefined | null; done: boolean };
type O = { x: number };
type SO = { value: O | undefined | null; done: boolean };

const h = undefined;
const v: number | undefined | null = h as number | undefined | null;
const w = undefined as number | undefined | null;
console.log(show(v), show(w));

function mkn(): S {
  const n = null;
  return { value: n as number | undefined | null, done: false };
}
const an: any = mkn();
console.log(show(mkn().value), show(an.value));

function f(x: number | undefined | null): string {
  return show(x);
}
console.log(f(h as number | undefined | null), f(undefined as number | undefined | null), f(undefined));

function ret(): number | undefined | null {
  const u = undefined;
  return u as number | undefined | null;
}
function rets(): string | undefined | null {
  return undefined as string | undefined | null;
}
console.log(show(ret()), show(rets()));

const arr: (number | undefined | null)[] = [h as number | undefined | null, undefined as number | undefined | null];
console.log(arr.map(show).join(","));

function mko(): SO {
  const u = undefined;
  return { value: u as O | undefined | null, done: false };
}
const ao: any = mko();
console.log(show(mko().value), show(ao.value));

const a1 = undefined as number | undefined;
const b1 = undefined as string | undefined;
const c1 = null as number | null;
console.log(show(a1), show(b1), show(c1));

type P = { x?: number; y: number | undefined };
const p: P = { x: undefined as number | undefined, y: undefined as number | undefined };
const q: P = { y: 3 };
console.log(show(p.x), show(p.y), p.x === undefined, typeof p.y, show(q.x), show(p.x ?? 7));

const cnd = process.argv.length > 99;
const t = cnd ? 3 : (undefined as number | undefined);
const e1 = (undefined as number | undefined) === undefined;
const e2 = typeof (undefined as string | undefined);
const e3 = (null as number | null) === null;
const e4 = typeof (null as string | null);
console.log(show(t), e1, e2, e3, e4);

function ms(i: number): string | undefined {
  return i % 2 ? (undefined as string | undefined) : "s" + i;
}
function mo(i: number): O | undefined {
  return i % 2 ? (undefined as O | undefined) : { x: i };
}
const xs: (string | undefined)[] = [];
const os: (O | undefined)[] = [];
let n = 0;
for (let i = 0; i < 20000; i++) {
  const s = ms(i);
  const o = mo(i);
  if (s === undefined) n++;
  if (o === undefined) n++;
  if (i % 1000 === 0) {
    xs.push(s);
    os.push(o);
  }
}
console.log(n, xs.length, show(xs[1]), show(os[1]), show(xs[0]));
