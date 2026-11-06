// A typed default after a parameter whose default moved into the body
// moves too; one that reads a name the body declares again still reads
// the binding around the function.
type Nd = { n: number };
let base: Nd = { n: 7 };
function mu(): Nd | undefined {
  return undefined;
}
function h(a: Nd | undefined = { n: 1 }, x: Nd | null = base): number {
  let base = 4;
  return a.n * 100 + (x === null ? -1 : x.n) + base;
}
console.log(h(mu(), mu()), h(), h(undefined, null), h({ n: 2 }, { n: 5 }));
function g(a: Nd | null = { n: 1 }, x: Nd = base): number {
  const base = 8;
  return (a === null ? 0 : a.n) * 100 + x.n + base;
}
console.log(g(mu()), g(), g(null), g(undefined, { n: 3 }));
