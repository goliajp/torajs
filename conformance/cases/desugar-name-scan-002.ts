// Generator objects and method-bearing object literals in array
// annotations and generic type arguments: each is kept whole as one
// class, passed through `any` and back, and read by member.
function* g(n: number): Generator<number> {
  yield n;
  yield n + 1;
}
class Box<V> {
  v: V;
  constructor(v: V) {
    this.v = v;
  }
}
const gens = [g(1), g(10)];
const boxed = new Box(gens[0]);
console.log(boxed.v.next().value, boxed.v.next().value, gens[1].next().value);
const lits = [
  { n: 1, twice() { return this.n * 2; } },
  { n: 5, twice() { return this.n * 2; } },
];
const held: any = lits;
const back: { n: number; twice(): number }[] = held;
console.log(back.map((o) => o.twice()).join(","));
const litBox = new Box(lits);
console.log(litBox.v.length, litBox.v[1].twice());
const loose: any = new Box(g(100));
const again: typeof boxed = loose;
console.log(again.v.next().value, again.v.next().value, again.v.next().done);
const listed: any = [lits[0], lits[1]];
let sum = 0;
for (const o of listed) sum += o.twice();
console.log(sum);
