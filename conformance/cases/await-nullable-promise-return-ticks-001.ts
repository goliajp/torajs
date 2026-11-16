// Adopting a returned promise takes two more jobs than settling with
// the nullish value (§27.2.1.3.2 NewPromiseResolveThenableJob), so the
// two results interleave with a `then` chain at different points.
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined {
  return c ? Promise.resolve(7) : undefined;
}
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
const log: string[] = [];
async function f(c: boolean): Promise<number | undefined> {
  return mk(c);
}
f(no).then((v) => log.push("u:" + show(v)));
f(!no).then((v) => log.push("l:" + show(v)));
Promise.resolve()
  .then(() => log.push("t1"))
  .then(() => log.push("t2"))
  .then(() => log.push("t3"))
  .then(() => log.push("t4"));
setTimeout(() => console.log(log.join(",")), 0);
