// The same binding inside a function body, mutable, and handed on: the
// parameter receives the object itself, and a later assignment stores
// another object of the same kind.
type P = { b: { k: number } };
function read(o: P): number {
  return o.b.k;
}
function run(): void {
  const m: any = { k: 5 };
  const h = { b: m, n: 2 };
  let q: P = h;
  console.log(q === h, q.b === m, q.b.k, read(q));
  q.b.k = 6;
  console.log(m.k, h.b.k);
  const t = { b: { k: 8 } as any };
  q = t;
  console.log(q === t, q.b.k, read(q));
}
run();
