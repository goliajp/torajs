// A binding initialized by awaiting a call whose returns prove its
// declared promise type takes that type: the arrow handed to its method
// is typed by the method's declaration. An async function's returns are
// proved only when they are primitives (a returned object may carry a
// `then` the promise adopts), so awaiting one declared `Promise<Job>`
// leaves the binding untyped and the method passes what it passes.

class Job {
  base: number;
  constructor(base: number) { this.base = base; }
  each(cb: (n: number) => number): number { return cb(this.base) + cb(this.base + 1); }
}
async function mk(b: number): Promise<Job> { return new Job(b); }
function mkNow(b: number): Promise<Job> { return Promise.resolve(new Job(b)); }
async function main(): Promise<void> {
  const j = await mk(3);
  console.log(j.each((n) => n * 2.5));
  const k = await mkNow(4);
  console.log(k.each((m) => m * 0.5));
}
main();
