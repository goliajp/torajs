// Awaiting a nullable promise of a string, an object, a class instance
// or an array reads the value at its own type: a fractional field or
// element keeps its fraction, an inner `undefined` stays undefined, and
// the result flows into typed and `any` consumers alike.
const no = Date.now() < 0;
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
type Foo = { n: number };
class C {
  constructor(public n: number) {}
  get twice(): number {
    return this.n * 2;
  }
}
function ms(c: boolean): Promise<string> | undefined {
  return c ? Promise.resolve("abc") : undefined;
}
function msu(c: boolean): Promise<string | undefined> | undefined {
  return c ? Promise.resolve(no ? "x" : undefined) : undefined;
}
function mf(c: boolean): Promise<Foo> | undefined {
  return c ? Promise.resolve({ n: 1.5 }) : undefined;
}
function mc(c: boolean): Promise<C> | undefined {
  if (c) {
    return Promise.resolve(new C(2.5));
  }
  return undefined;
}
function ma(c: boolean): Promise<number[]> | null {
  return c ? Promise.resolve([1, 2.5, 3]) : null;
}
function take(x?: string): string {
  return x === undefined ? "u" : x;
}
function takef(x?: Foo): number {
  return x === undefined ? -1 : x.n;
}
(async () => {
  const s = await ms(!no);
  const so: { f: string | undefined } = { f: s };
  const sa: { f: any } = { f: s };
  console.log(s, typeof s, s === "abc", `${s}`, s?.length, take(s), so.f, show(sa.f), s + "!");
  const u = await msu(!no);
  console.log(show(u), typeof u);
  const f = await mf(!no);
  const fo: { f: Foo | undefined } = { f: f };
  console.log(typeof f, f?.n, f ? f.n + 1 : -1, takef(f), fo.f?.n, JSON.stringify(f));
  const c = await mc(!no);
  console.log(c ? c.twice : -1, c instanceof C);
  const a = await ma(!no);
  console.log(typeof a, a?.length, a ? a[1] : -1, JSON.stringify(a), `${a}`);
  const r1 = await Promise.resolve(ms(no));
  const r2 = await Promise.resolve(ms(!no));
  const r3 = await Promise.resolve(mf(no));
  const r4 = await Promise.resolve(mf(!no));
  const r5 = await Promise.resolve(1).then(() => ms(no));
  console.log(show(r1), show(r2), show(r3), r4 ? r4.n : -1, show(r5));
})();
