// A string array whose comparator pops, truncates, pushes and re-sorts it.
function mk(): string[] {
  const r: string[] = [];
  for (const v of [58, 13, 97, 41, 2, 76, 30, 64]) r.push("s" + v + "-" + "x".repeat(20));
  return r;
}
let a = mk();
let done = false;
a.sort((x: string, y: string): number => {
  if (!done) { done = true; a.pop(); a.pop(); a.pop(); a.pop(); a.pop(); a.pop(); }
  return x < y ? -1 : x > y ? 1 : 0;
});
const junk: string[] = [];
for (let k = 0; k < 8; k++) junk.push("junk-" + k + "-" + "y".repeat(20));
console.log("pop", a.length, a.map((s) => s.slice(0, 3)).join(","), junk.length);

let b = mk();
done = false;
b.sort((x: string, y: string): number => {
  if (!done) { done = true; b.length = 0; }
  return x < y ? -1 : x > y ? 1 : 0;
});
console.log("len0", b.length, b.map((s) => s.slice(0, 3)).join(","));

let c = mk();
done = false;
c.sort((x: string, y: string): number => {
  if (!done) { done = true; for (let k = 0; k < 50; k++) c.push("p" + k); }
  return x < y ? -1 : x > y ? 1 : 0;
});
console.log("push", c.length, c.slice(0, 9).map((s) => s.slice(0, 3)).join(","));

let d = mk();
done = false;
d.sort((x: string, y: string): number => {
  if (!done) { done = true; d.sort((p, q) => (p < q ? 1 : p > q ? -1 : 0)); }
  return x < y ? -1 : x > y ? 1 : 0;
});
console.log("nested", d.map((s) => s.slice(0, 3)).join(","), new Set(d).size);

const parts = "q,c,x,a,m".split(",");
let pdone = false;
parts.sort((x: string, y: string): number => {
  if (!pdone) { pdone = true; parts.pop(); }
  return x < y ? -1 : 1;
});
parts.push("zz");
console.log("split", parts.length, parts.join(","));
