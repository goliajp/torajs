// A hole read through a prototype digit key keeps the prototype's value
// in the array; copies of that array (concat, slice, the array splice
// removes) leave the index absent and keep the value alive exactly as
// long as someone still refers to it.
const a: any[] = new Array(4);
a[0] = { n: 0 };
a[3] = { n: 3 };
(Array.prototype as any)[1] = { n: 1, tag: "proto" };
console.log(a[1].tag, 1 in a);
const c = a.concat([{ n: 4 }]);
const s = a.slice(0, 4);
console.log(c.length, 1 in c, c[1] && c[1].tag, s.length, 1 in s, s[1] && s[1].tag);
const r = a.splice(0, 4);
console.log(r.length, 1 in r, 2 in r, r[1] && r[1].tag, a.length);
const held = (Array.prototype as any)[1];
delete (Array.prototype as any)[1];
const churn: any[] = [];
for (let i = 0; i < 64; i++) churn.push({ n: i, tag: "churn" });
console.log(held.tag, held.n, c[1], s[1], r[1], 1 in c, 1 in r);
console.log(JSON.stringify(c), JSON.stringify(s), JSON.stringify(r));
const b: any[] = [];
b.length = 3;
b[2] = { n: 2 };
(Array.prototype as any)[0] = { n: 10 };
console.log(b[0].n, b.concat([]).length, 0 in b.concat([]), 0 in b.slice(), b.splice(0, 2).length);
delete (Array.prototype as any)[0];
for (let i = 0; i < 64; i++) churn.push({ n: i, tag: "again" });
console.log(b.length, JSON.stringify(b), churn.length);
