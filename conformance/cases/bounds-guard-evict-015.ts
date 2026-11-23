const xs: number[] = [51, 52, 53, 54, 55, 56];
Object.defineProperty(globalThis, "probe", {
  get(): number {
    xs.length = 2;
    return 5;
  },
  configurable: true,
});
let s = 0;
for (let i = 0; i < xs.length; i++) {
  const g = i === 3 ? probe : 0;
  const v = xs[i];
  s += v === undefined ? 1000 + g : v;
}
console.log(s, xs.length);
