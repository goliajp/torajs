// An object array whose comparator changes it; the elements read
// afterwards must be the live sorted objects.
interface P { id: number; tag: string }
function mk(): P[] {
  const r: P[] = [];
  for (const v of [58, 13, 97, 41, 2, 76, 30, 64]) r.push({ id: v, tag: "t" + v });
  return r;
}
function show(label: string, xs: P[]): void {
  const junk: P[] = [];
  for (let k = 0; k < 8; k++) junk.push({ id: -1 - k, tag: "J" + k });
  let sum = 0;
  let tl = 0;
  for (let k = 0; k < xs.length; k++) { sum += xs[k].id; tl += xs[k].tag.length; }
  console.log(label, xs.length, JSON.stringify(xs.slice(0, 9)), sum, tl, junk.length);
}
let a = mk();
let done = false;
a.sort((x: P, y: P): number => {
  if (!done) { done = true; a.pop(); a.pop(); a.pop(); a.pop(); a.pop(); a.pop(); }
  return x.id - y.id;
});
show("pop", a);

let b = mk();
done = false;
b.sort((x: P, y: P): number => {
  if (!done) { done = true; b.length = 0; }
  return x.id - y.id;
});
show("len0", b);

let c = mk();
done = false;
c.sort((x: P, y: P): number => {
  if (!done) { done = true; for (let k = 0; k < 100; k++) c.push({ id: 9000 + k, tag: "p" + k }); }
  return x.id - y.id;
});
show("push", c);

let d = mk();
done = false;
d.sort((x: P, y: P): number => {
  if (!done) { done = true; d.sort((p, q) => q.id - p.id); }
  return x.id - y.id;
});
show("nested", d);
console.log("distinct", new Set(d).size);

let e = mk();
done = false;
e.sort((x: P, y: P): number => {
  if (!done) { done = true; e.splice(0, 8, { id: 1, tag: "n1" }); }
  return x.id - y.id;
});
show("splice", e);
