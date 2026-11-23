let xs: number[] = [];
for (let k = 0; k < 100000; k++) xs.push(k + 0.5);
function shrink(): void {
  xs.length = 0;
}
let s = 0;
let bad = 0;
for (let i = 0; i < xs.length; i++) {
  if (i === 50000) {
    shrink();
    const junk: number[] = [];
    for (let k = 0; k < 100000; k++) junk.push(-7);
    s += junk.length;
  }
  const v = xs[i];
  if (i >= 50000 && v !== undefined) bad++;
  if (i === 50000) console.log("read", v);
}
console.log("s", s, "bad", bad, "len", xs.length);
