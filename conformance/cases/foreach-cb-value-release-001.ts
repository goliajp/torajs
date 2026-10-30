const xs = [1, 2, 3];
let n = 0;
xs.forEach((x) => [x, n++]);
xs.forEach((x) => "s" + x);
xs.forEach((x) => { if (x == 2) return [x]; n++; });
const m = new Map<string, number>([["a", 1], ["b", 2]]);
m.forEach((v, k) => k + v);
new Set([4, 5]).forEach((v) => [v]);
try {
  xs.forEach((x) => { if (x == 2) throw new Error("t" + x); return [x]; });
} catch (e) {
  console.log("caught", (e as Error).message);
}
try {
  m.forEach((v) => { if (v == 2) throw new Error("m" + v); return [v]; });
} catch (e) {
  console.log("caught", (e as Error).message);
}
const anyCb: any = (x: number) => [x];
xs.forEach(anyCb);
console.log(n);
