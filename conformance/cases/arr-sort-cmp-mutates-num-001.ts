// A comparator that changes the array it sorts: the sort works on a
// copy and writes the sorted values back afterwards.
let a: number[] = [58, 13, 97, 41, 2, 76, 30, 64];
let done = false;
a.sort((x: number, y: number): number => {
  if (!done) { done = true; a.pop(); a.pop(); a.pop(); a.pop(); a.pop(); a.pop(); }
  return x - y;
});
console.log("pop", a.length, JSON.stringify(a));

let b: number[] = [58, 13, 97, 41, 2, 76, 30, 64];
done = false;
b.sort((x: number, y: number): number => {
  if (!done) { done = true; b.length = 0; }
  return x - y;
});
console.log("len0", b.length, JSON.stringify(b));

let c: number[] = [58, 13, 97, 41, 2, 76, 30, 64];
done = false;
c.sort((x: number, y: number): number => {
  if (!done) { done = true; for (let k = 0; k < 100; k++) c.push(9000 + k); }
  return x - y;
});
let cs = 0;
for (let k = 0; k < c.length; k++) cs += c[k];
console.log("push", c.length, JSON.stringify(c.slice(0, 10)), cs);

let d: number[] = [58, 13, 97, 41, 2, 76, 30, 64];
done = false;
d.sort((x: number, y: number): number => {
  if (!done) { done = true; d.sort((p, q) => q - p); }
  return x - y;
});
console.log("nested", JSON.stringify(d));

let e: number[] = [58, 13, 97, 41, 2, 76, 30, 64];
done = false;
e.sort((x: number, y: number): number => {
  if (!done) { done = true; e.shift(); e.unshift(500, 501); }
  return x - y;
});
console.log("shift-unshift", e.length, JSON.stringify(e));

let f: number[] = [58, 13, 97, 41, 2, 76, 30, 64];
const seen: number[] = [];
f.sort((x: number, y: number): number => {
  seen.push(f[0]);
  return x - y;
});
console.log("read", JSON.stringify(f), seen.every((v) => v === 58));
