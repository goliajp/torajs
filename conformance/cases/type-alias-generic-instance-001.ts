// a bare type alias may name an instantiated generic object type
type Box<T> = { v: T; w: string };
type Pair<K, V = K[]> = { k: K; v: V };
type R = Box<number>;
type P = Pair<string>;
type Q = Box<R>;
type RS = R[];
const r: R = { v: 1, w: "a" };
const p: P = { k: "x", v: ["y", "z"] };
const q: Q = { v: { v: 2, w: "b" }, w: "c" };
const rs: RS = [r, { v: 3, w: "d" }];
console.log(r.v + 1, r.w, p.k, p.v.length, q.v.v * 3, rs[1].v, rs.length);
function f(x: R): number { return x.v * 10; }
console.log(f(r));
type O = { r: R };
const o: O = { r: { v: 7, w: "e" } };
console.log(o.r.v);

// an omitted argument takes its default, also in a nested scope
type Dflt<T = number> = { v: T; w: string };
type DR = Dflt;
const dr: DR = { v: 4, w: "s" };
console.log(dr.v + 1, dr.w);
type Outer = { k: string };
function g(): void {
  type Inner<T = Outer> = { v: T; w: string };
  type IR = Inner;
  const ir: IR = { v: { k: "kk" }, w: "s" };
  console.log(ir.v.k, ir.w);
}
g();
