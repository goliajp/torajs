// Copies and accessors keep §10.1.11.1 order: a spread, Object.assign
// and Object.fromEntries build an object whose integer keys enumerate
// first, and a getter named by an integer sorts under that name.
const src = { a: 1, 1: "one" };
const sp = { ...src };
console.log(Object.keys(sp).join("|"), JSON.stringify(sp));
const as = Object.assign({}, src);
console.log(Object.keys(as).join("|"), JSON.stringify(as));
const sp2 = { z: 0, ...src, 0: "zero" };
console.log(JSON.stringify(sp2));

const got = { x: 1, get 2() { return "g"; }, y: 2 };
console.log(Object.keys(got).join("|"), JSON.stringify(got));
console.log(Object.entries(got).map(([k, v]) => k + "=" + v).join("|"));

const ent = Object.fromEntries([["b", 1], ["1", 2]]);
console.log(Object.keys(ent).join("|"), JSON.stringify(ent));

const tgt = { y: 0, 4: 0 };
Object.assign(tgt, { 4: 1, y: 2 });
console.log(JSON.stringify(tgt));

const d: any = { b: 1 };
d[3] = 1;
d.a = 2;
d["1"] = 3;
console.log(Object.keys(d).join("|"), JSON.stringify(d));
