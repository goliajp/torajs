// Fields of a class type read, stepped and pushed onto through a
// receiver that holds an instance of another class laying them out
// elsewhere: each reaches the instance's own slot for the name.
class N {
  v = 1;
}
class H {
  k = 5;
  s = "a";
  n: N = new N();
  xs: number[] = [1];
  m: Map<string, number> = new Map();
  f: (x: number) => number = (x) => x + 1;
}
class HP {
  f: (x: number) => number = (x) => x * 10;
  m: Map<string, number> = new Map();
  xs: number[] = [2, 3];
  n: N = new N();
  s = "b";
  k = 6;
}
const hp = new HP();
hp.m.set("q", 2);
const h: H = hp;

console.log(h.xs.length, h.xs[1], h.m.size, h.m.get("q"), h.f(4));
h.k++;
++h.k;
h.k--;
console.log(hp.k, h.k);
h.xs.push(4);
h.xs[0] = 9;
console.log(hp.xs.join(","), h.xs.join(","));
let t = 0;
for (const x of h.xs) t += x;
console.log(t, h.xs.map((x) => x * 2).join(","));

h.f = (x) => x - 1;
console.log(hp.f(4), h.f(4));
const fresh = new Map<string, number>();
fresh.set("z", 26);
h.m = fresh;
console.log(hp.m.get("z"), h.m.get("z"), hp.m === fresh);

function grow(q: H, n: number): number {
  for (let i = 0; i < n; i++) q.xs.push(i);
  q.k += n;
  return q.xs.length;
}
console.log(grow(hp, 20), hp.xs.length, hp.k, grow(new H(), 3));
