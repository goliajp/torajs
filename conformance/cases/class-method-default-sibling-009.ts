// a receiver bound once to `new P()` keeps its call-site pad
class P {
  r(a: number, k = 2): number {
    return a * k;
  }
}
class Q {
  r(a: number, k = 3): number {
    return a * k;
  }
}
const n = Number(process.argv[2] ?? "1000");
const direct = new P();
let sum = 0;
for (let i = 0; i < n; i++) sum += direct.r(i);
console.log(sum, new Q().r(1, 1));
