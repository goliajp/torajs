// A nullable parameter's default binds in the body for an `undefined`
// that only arrives at runtime, also when the default is a closure over
// a binding around the function; a closure reading the parameter sees
// the bound value, and a default that may itself be `undefined` leaves
// `undefined` in the body.
type Nd = { n: number };
let base = 3;
function mk(): (() => number) | undefined {
  return undefined;
}
function h(x: (() => number) | undefined = () => base): number {
  return x();
}
console.log(h(mk()), h(), h(() => 9));
base = 5;
console.log(h(mk()));

function mu(): Nd | undefined {
  return undefined;
}
function cap(x: Nd | undefined = { n: base }): () => number {
  return () => x.n;
}
const r1 = cap(mu());
const r2 = cap({ n: 1 });
console.log(r1(), r2());

const arrow = (x: Nd | null | undefined = { n: 2 }): (() => number) => () =>
  x === null ? -1 : x.n;
console.log(arrow(mu())(), arrow(null)(), arrow()());

function keep(x: Nd | undefined = mu()): string {
  return x === undefined ? "none" : String(x.n);
}
console.log(keep(), keep(mu()), keep({ n: 4 }));
