// An empty array literal in an object literal's field of a declared
// string[], object-array, closure-array or any[] type is allocated in
// that field's own layout, with every binding at the top level.
type S = { n: number; ss: string[] };
type Q = { id: number };
type R = { ps: Q[] };
type C = { cbs: (() => number)[] };
type A = { vs: any[] };

const s1: S = { n: 1, ss: [] };
s1.ss.push("a");
s1.ss.push("b");
console.log(s1.ss.join(","), s1.ss.length, s1);

const r1: R = { ps: [] };
r1.ps.push({ id: 3 });
console.log(r1.ps[0].id, r1.ps.length, r1);

const c1: C = { cbs: [] };
c1.cbs.push(() => 4);
console.log(c1.cbs[0](), c1.cbs.length);

const a1: A = { vs: [] };
a1.vs.push("a");
a1.vs.push(2);
console.log(a1);

let s2: S = { n: 1, ss: ["z"] };
s2 = { n: 2, ss: [] };
s2.ss.push("y");
console.log(s2);

const o1: { a: A } = { a: { vs: [] } };
o1.a.vs.push(true);
console.log(o1);
