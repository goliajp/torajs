// An empty array literal in an object literal's field of a declared
// number[] type is allocated in that field's own layout, at every
// position the object literal is written, with every binding at the
// top level of the module.
type H = { xs: number[] };
type P = { id: number; xs: number[] };
interface I {
  xs: number[];
}

const h1: H = { xs: [] };
h1.xs.push(1);
console.log(h1);

const h2: H = { xs: new Array<number>() };
h2.xs.push(1);
console.log(h2);

function take(h: H): H {
  h.xs.push(1);
  return h;
}
console.log(take({ xs: [] }));

function mk(): H {
  return { xs: [] };
}
const h3 = mk();
h3.xs.push(1);
console.log(h3);

const o1: { h: H } = { h: { xs: [] } };
o1.h.xs.push(1);
console.log(o1);

const hs: H[] = [{ xs: [] }];
hs[0].xs.push(1);
console.log(hs);

const h4: H = { ...{}, xs: [] };
h4.xs.push(1);
console.log(h4);

const base = { id: 1 };
const p1: P = { ...base, xs: [] };
p1.xs.push(1);
console.log(p1);

const tb: H = { xs: [9] };
const h5: H = { ...tb, xs: [] };
h5.xs.push(1);
console.log(h5, tb);

const h6: H = { ...{ xs: [9] }, xs: [] };
h6.xs.push(1);
console.log(h6);

const h7: H = { xs: [] } satisfies H;
h7.xs.push(1);
console.log(h7);

const h8: { xs?: number[] } = { xs: [] };
h8.xs!.push(1);
console.log(h8);

const h9: { xs: number[] | undefined } = { xs: [] };
h9.xs!.push(1);
console.log(h9);

const o2: { rows: number[][] } = { rows: [[]] };
o2.rows[0].push(1);
console.log(o2);

function gen<T>(v: T): { xs: T[] } {
  const o: { xs: T[] } = { xs: [] };
  o.xs.push(v);
  return o;
}
console.log(gen<number>(1));

const w: { h: H } = { h: { xs: [9] } };
w.h = { xs: [] };
w.h.xs.push(1);
console.log(w);

class K {
  h: H = { xs: [] };
}
const k = new K();
k.h.xs.push(1);
console.log(k);

const i1: I = { xs: [] };
i1.xs.push(1);
console.log(i1);

let h10: H = { xs: [9] };
h10 = { xs: [] };
h10.xs.push(1);
console.log(h10);

let x: P = { id: 1, xs: [] };
x = { id: 5, xs: [] };
x.xs.push(2);
console.log(x.id, x);
