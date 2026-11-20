// A parameter named `performance` shadows the global only in its own body.
type Clock = { now(): number };
function use(performance: Clock): number {
  let x = -1;
  x = performance.now();
  return x;
}
console.log("parameter", use({ now: () => 7 }));
let last = -1;
function write(): void {
  last = performance.now();
}
let saw = false;
for (let i = 0; i < 1000 && !saw; i++) {
  write();
  if (last !== Math.floor(last)) saw = true;
}
console.log("global", saw, last >= 0);
