// A value-returning closure handed to a `=> void` position still
// answers its value wherever the call does not go through the void
// face: through `any`, after the value escapes the slot, and through
// its own name. A throw out of it still propagates.
function keep(f: (x: number) => void): any { return f; }
const g: any = keep((x) => [x, x]);
console.log(g(1));
const h: () => void = () => 7;
console.log((h as any)());
function each(n: number, f: (x: number) => void): void { f(n); }
each(2, function me(x: number) {
  if (x > 0) console.log("me", me(x - 1));
  return [x];
});
try {
  each(1, (x) => { if (x > 0) throw new Error("boom" + x); return [x]; });
} catch (e) {
  console.log("caught", (e as Error).message);
}
function show(f: (x: number, y: number) => void): void {
  const a: any = f;
  console.log(f.length, a(2, 3));
  f(1, 2);
}
show((x, y) => [x, y]);
show((x, y) => "s" + x + y);
let caught = 0;
for (let i = 0; i < 1000; i++) {
  try {
    each(i, (x) => { if (x % 2 == 0) throw new Error("e"); return ["a" + x, "b"]; });
  } catch (e) {
    caught++;
  }
}
console.log(caught);
