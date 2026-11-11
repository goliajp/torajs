// the timer functions held in slots of a function type: a binding, a
// parameter, an element, a field, a return and a cast all call the
// timer itself, from main and from a function body
type Sched = (cb: () => void, ms: number) => unknown;
const st: Sched = setTimeout;
st(() => console.log("const"), 1);
let mut: Sched = setTimeout;
mut(() => console.log("let"), 2);
mut = setInterval;
const iv = mut(() => {
  console.log("let interval");
  clearInterval(iv as any);
}, 3);
function use(f: Sched, tag: string): void {
  f(() => console.log("param", tag), 4);
}
function mine(cb: () => void, ms: number): unknown {
  console.log("mine", ms);
  cb();
  return 0;
}
use(mine, "mine");
use(setTimeout, "timeout");
const both: Sched[] = [mine, setTimeout];
for (const b of both) b(() => console.log("element"), 5);
const o: { s: Sched } = { s: setTimeout };
o.s(() => console.log("field"), 6);
function pick(): Sched {
  return setTimeout;
}
pick()(() => console.log("returned"), 7);
(setTimeout as Sched)(() => console.log("cast"), 8);
const im: (cb: () => void) => unknown = setImmediate;
im(() => console.log("immediate"));
const clear: (id: unknown) => void = clearTimeout;
clear(st(() => console.log("never"), 9));
const noop: () => void = clearInterval;
noop();
function body(): void {
  st(() => console.log("global from body"), 10);
  const local: Sched = setTimeout;
  const later = (): void => {
    local(() => console.log("captured"), 11);
  };
  later();
}
body();
console.log("sync end");
