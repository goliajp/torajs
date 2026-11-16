// A generic class, a generic function returning an object literal and
// one filling an array, each with a type parameter named like the
// generator its body calls: the generator objects they hold keep
// their class in every specialization.
function* T(n: number): Generator<number> {
  for (let i = 0; i < n; i++) yield i * 10;
}
class Holder<T> {
  x: T;
  it = T(3);
  constructor(x: T) {
    this.x = x;
  }
}
const h = new Holder<string>("a");
console.log(h.x, h.it.next().value, h.it.next().value);
const k = new Holder<number>(5);
console.log(k.x, k.it.next().value);
function mk<T>(a: T) {
  return { a, g: T(2) };
}
const p = mk(1);
console.log(p.a, p.g.next().value, p.g.next().value);
const q = mk("z");
console.log(q.a, q.g.next().value);
function arr<T>(v: T) {
  const out = [];
  out.push(T(1));
  const first = out[0];
  return [v, first.next().value];
}
console.log(arr(9).join(","), arr("y").join(","));
