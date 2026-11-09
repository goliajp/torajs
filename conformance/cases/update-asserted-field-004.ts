// `(o.s as any)++` on a `string` or `boolean` property of an object
// literal, read back by every reader of the object: a destructuring, a
// spread, `Object.values` and `JSON.stringify` see the number the update
// stored (§13.4.2.1 - §13.4.5.1). A string written back is typed again,
// a `boolean` stepped to a number tests by its truthiness, and a loop
// steps the same property each time.
const o = { s: "5", k: 1 };
(o.s as any)++;
const { s } = o;
const c = { ...o };
console.log(s, typeof s, c.s, typeof c.s, Object.values(o), JSON.stringify(c));

o.s = "zz";
console.log(o.s.length, o.s.toUpperCase());
o.s += "x";
console.log(o.s);

const q = { b: false };
(q.b as any)++;
console.log(q.b ? 1 : 0, !q.b);
const r = { b: true };
(r.b as any)--;
if (r.b) {
  console.log("taken");
} else {
  console.log("not taken", r.b);
}

const l = { s: "5" };
for (let i = 0; i < 3; i++) {
  (l.s as any)++;
}
console.log(l.s, typeof l.s);
