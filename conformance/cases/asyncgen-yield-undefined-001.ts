// An async generator typed `number | undefined | null` yields
// `undefined` as `undefined` and `null` as `null`.
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined {
  return c ? Promise.resolve(7) : undefined;
}
function mkn(c: boolean): Promise<number> | null {
  return c ? Promise.resolve(7) : null;
}
async function* one(): AsyncGenerator<number | undefined | null> {
  yield undefined;
}
async function* bare(): AsyncGenerator<number | undefined | null> {
  yield;
}
async function* onlyNull(): AsyncGenerator<number | undefined | null> {
  yield null;
}
async function* mixed(): AsyncGenerator<number | undefined | null> {
  yield 1;
  yield undefined;
  yield null;
  yield 2;
}
async function* forms(): AsyncGenerator<number | undefined | null> {
  const p = mk(no);
  yield p;
  yield mk(!no);
  yield mkn(no);
  const q: Promise<number> | undefined = mk(!no);
  yield q;
  yield undefined;
}
async function* pair(): AsyncGenerator<number | undefined | null> {
  yield undefined;
  yield null;
}
(async () => {
  const o1: string[] = [];
  for await (const v of one()) o1.push(show(v));
  console.log(o1.join(","));
  const o2: string[] = [];
  for await (const v of bare()) o2.push(show(v));
  console.log(o2.join(","));
  const o3: string[] = [];
  for await (const v of onlyNull()) o3.push(show(v));
  console.log(o3.join(","));
  const o4: string[] = [];
  for await (const v of mixed()) o4.push(show(v));
  console.log(o4.join(","));
  const o5: string[] = [];
  for await (const v of forms()) o5.push(show(v));
  console.log(o5.join(","));
  const it = pair();
  const a = await it.next();
  const b = await it.next();
  const c = await it.next();
  console.log(show(a.value), show(b.value), show(c.value), c.done);
})();
