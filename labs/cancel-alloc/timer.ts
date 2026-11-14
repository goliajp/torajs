// Allocation probe for timer cancellation, run by run.sh under a census tr.
// argv: mode n
//   loop: n times setTimeout then clearTimeout, one after the other
//   s:    n timers armed and kept, then exit
//   sc:   n timers armed and kept, then all cleared, then exit
// (count(sc) - count(s)) / n is what one clearTimeout allocates.
const mode = process.argv[2];
const n = Number(process.argv[3]);
const f = (): void => {};
for (let i = 0; i < 64; i++) {
  clearTimeout(setTimeout(f, 100000));
}
if (mode === "loop") {
  for (let i = 0; i < n; i++) {
    clearTimeout(setTimeout(f, 100000));
  }
} else {
  const keep: any[] = [];
  for (let i = 0; i < n; i++) {
    keep.push(setTimeout(f, 100000));
  }
  if (mode === "sc") {
    for (let i = 0; i < n; i++) {
      clearTimeout(keep[i]);
    }
  }
}
process.exit(0);
