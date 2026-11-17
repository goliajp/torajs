// console.log's argument read through a cast or a comma borrows the
// binding, so the binding is still alive for the next line.

function f(n: number): void {
  const s = "ab" + "cd" + n;
  console.log(s as any);
  const t = "zz" + n;
  console.log(s, t);
  console.log((n, s));
  const u = "yy" + n;
  console.log(s, u);
  console.log(n, s as any, (n, s));
  const w = "ww" + n;
  console.log(s, w);
}
for (let i = 0; i < 3; i++) f(i);
const s = "ab" + "cd" + String(7);
console.log(s as any);
const t = "zz" + String(7);
console.log(s, t);
