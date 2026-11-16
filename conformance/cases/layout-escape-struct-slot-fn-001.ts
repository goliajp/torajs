// A function-typed field of an object literal laid out on its own (an
// `any` value into the field, a function of another face) is read by
// name through a receiver of the declared type. The read answers the
// very function the literal holds: `===` the original, the same answer
// when called, through the member call and through a binding, from
// main and from a function body, and `undefined` for an optional
// member left out.
type F = () => number;
type T = (y?: number) => number;
const inc = (): number => 41 + 1;
const g: any = inc;
const o: { f: F } = { f: g };
console.log(o.f === inc, o.f === g, o.f(), typeof o.f);
const read = o.f;
console.log(read === inc, read());

const mk = (k: number) => (y?: number) => (y === undefined ? 5 : y) + k;
const m = mk(1);
const p: { f: T } = { f: m };
console.log(p.f === m, p.f(), p.f(2), m(2));

function viaParam(q: { f: F }, want: unknown): string {
  const h = q.f;
  return `${q.f === want} ${h === want} ${q.f()} ${h()}`;
}
console.log(viaParam(o, inc));

class Box {
  v = 7;
  get(): number {
    return this.v;
  }
}
const b = new Box();
const bound: any = b.get.bind(b);
const r: { f: F; n: number } = { f: bound, n: 1 };
console.log(r.f === bound, r.f());

const opt: { f?: F; n: number } = { n: 2 };
console.log(opt.f === undefined, typeof opt.f);
