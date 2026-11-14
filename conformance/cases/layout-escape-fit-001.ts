// An object whose fields all have the layout the slot types, stored
// at each slot a value hiding `any` is refused at: a declared return,
// array elements (literal, push, unshift, index write), a field of a
// fresh literal, a field write, a class field and a constructor store.
// A literal member that is `any` itself is stored into the slot.
type P = { b: { k: number } };
const g = { b: { k: 7 } };
const gr = { b: { k: 6 } };
function f(): P {
  return gr;
}
const g8 = { b: { k: 8 } };
const g9 = { b: { k: 9 } };
const ga = { b: { k: 5 } };
const xs: P[] = [ga];
xs.push(g8);
xs.unshift(ga, ga);
xs[1] = g9;
const w: { p: P } = { p: g };
w.p = { b: { k: 10 } };
class C {
  p: P = g;
}
class D {
  p: P;
  constructor(o: P) {
    this.p = o;
  }
}
const m: any = { k: 11 };
const ys: P[] = [{ b: m }];
const v: { p: P } = { p: { b: m } };
console.log(f().b.k, xs.map((x) => x.b.k).join(","), w.p.b.k);
console.log(new C().p.b.k, new D(g).p.b.k, ys[0].b.k, v.p.b.k);
