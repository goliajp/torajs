// `self` (WinterTC Minimum Common API; HTML WindowOrWorkerGlobalScope):
// the global object itself, so it is `globalThis` and reads the same
// globals. bun agrees; Node 26 has no `self` (ReferenceError).
console.log(self === globalThis, typeof self);
console.log(typeof self.setTimeout, typeof self.fetch, typeof self.console);
console.log(self.Math.max(1, 2), self.JSON.stringify({ a: 1 }));
const g = self;
console.log(g === globalThis);
self.setTimeout(() => console.log("timer through self"), 0);
const read = () => self === globalThis;
console.log(read());
function f(self: number): number {
  return self + 1;
}
console.log(f(2));
{
  const self = "block";
  console.log(self);
}
console.log(typeof self);
