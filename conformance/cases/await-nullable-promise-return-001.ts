// An async function declared to settle with a nullable number may
// return a nullable promise of one: the result adopts the promise, or
// settles with the nullish value.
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
async function f(c: boolean): Promise<number | undefined> {
  const p = mk(c);
  return p;
}
async function g(c: boolean): Promise<number | null> {
  return mkn(c);
}
(async () => {
  console.log(show(await f(no)), show(await f(!no)));
  console.log(show(await g(no)), show(await g(!no)));
})();
