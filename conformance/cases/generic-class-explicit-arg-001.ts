// A stated type argument that is not a primitive seeds the field it
// types as a field declared with it would be seeded; a type argument
// naming the enclosing body's own parameter is stated per instantiation.
class Box<T> { constructor(public v: T) {} }
const a = new Box<number[]>([3]);
console.log(a.v[0], a.v.length);
const s = new Box<string[]>(["x", "y"]);
console.log(s.v.join("-"));
const o = new Box<{ n: number }>({ n: 4 });
console.log(o.v.n);
const xs: number[] = [5, 6];
const r = new Box<number[]>(xs);
console.log(r.v === xs, r.v[1]);
class W<T> { v: T; constructor(v: T) { this.v = v; }
  wrap(): W<T[]> { return new W<T[]>([this.v]); } }
const w = new W<number>(7).wrap();
console.log(w.v[0], w.wrap().v[0][0]);
