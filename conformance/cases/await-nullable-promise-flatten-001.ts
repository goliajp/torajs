// A nullable promise handed to `Promise.resolve` or returned from a
// `then` handler is adopted (§27.2.1.3.2): the result settles with the
// promise's value, or with the nullish value itself, never with a
// promise. Annotated and unannotated bindings read the same values.
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined {
  return c ? Promise.resolve(7) : undefined;
}
function mkn(c: boolean): Promise<number> | null {
  return c ? Promise.resolve(7) : null;
}
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
(async () => {
  const a = await Promise.resolve(mk(no));
  const b = await Promise.resolve(mk(!no));
  const c = await Promise.resolve(mkn(no));
  console.log("resolve", show(a), show(b), show(c), typeof b);
  const d = await Promise.resolve(1).then(() => mk(no));
  const e = await Promise.resolve(1).then(() => mk(!no));
  console.log("then", show(d), show(e));
  const f: number | undefined = await Promise.resolve(mk(no));
  const g: number | undefined = await Promise.resolve(mk(!no));
  console.log("resolve typed", show(f), show(g), (g ?? 0) + 1);
  const h: number | undefined = await Promise.resolve(1).then(() => mk(no));
  const i: number | undefined = await Promise.resolve(1).then(() => mk(!no));
  console.log("then typed", show(h), show(i));
})();
