let xs: number[] = [];
for (let k = 0; k < 100000; k++) xs.push(k + 0.25);
function shrink(): void {
  while (xs.length > 1) xs.pop();
}
let bad = 0;
for (let i = 0; i < xs.length; i++) {
  if (i === 60000) {
    shrink();
    const junk: number[] = [];
    for (let k = 0; k < 100000; k++) junk.push(-9);
    console.log("junk", junk.length);
  }
  const v = xs[i];
  if (i === 60000) console.log("read", v);
  if (i >= 60000 && v !== undefined) bad++;
}
console.log("bad", bad, "len", xs.length);
