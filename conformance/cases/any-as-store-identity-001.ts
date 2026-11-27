// An `any` value asserted to an array type and stored into an existing
// binding is the value the any side holds, not a copy of it; a thrown
// object stored the same way stays the same object.
const p = JSON.parse("[1, 2]");
let keep: number[] = [];
keep = p as number[];
keep.push(3);
console.log(p.length, keep.length, keep === p);

const q = JSON.parse('{"a":[1.5]}');
let r: { a: number[] } = { a: [] };
r = q as { a: number[] };
r.a.push(2);
console.log(q.a.length, r.a.length, r.a[0]);

const o = { v: 1 };
let ko: { v: number } = { v: 0 };
try { throw o; } catch (e) { ko = e as { v: number }; }
ko.v = 2;
console.log(o.v, ko === o);
