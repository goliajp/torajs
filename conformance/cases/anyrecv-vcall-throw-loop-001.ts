class P {
  v: number = 1;
  get(s: string, n: number): number { return this.v + s.length + n; }
}
class Q extends P {
  get(s: string, n: number): number { return 2 + s.length + n; }
}
const ps: P[] = [new Q()];
const u: any = ps;
u.push(42);
let threw = 0;
let sum = 0;
for (let i = 0; i < 100000; i++) {
  const s = "k" + (i % 10);
  try {
    sum += ps[i % 2].get(s, i % 3);
  } catch (e) {
    if (e instanceof TypeError) threw++;
  }
}
console.log(sum, threw);
