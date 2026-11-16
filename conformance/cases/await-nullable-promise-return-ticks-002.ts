// A returned nullable promise still pending when the function returns:
// the result settles once it does, and jobs queued from its handler run
// after it.
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
const log: string[] = [];
function later(): Promise<number> | undefined {
  return new Promise<number>((res) => setTimeout(() => res(5), 0));
}
async function f(): Promise<number | undefined> {
  return later();
}
f().then((v) => {
  log.push("f:" + show(v));
  Promise.resolve()
    .then(() => log.push("t1"))
    .then(() => log.push("t2"));
});
setTimeout(() => setTimeout(() => console.log(log.join(",")), 0), 0);
