// for...in lists each object of the prototype chain integer keys first,
// then string keys, skipping a key a nearer object already listed. An
// integer-named field deleted and set again keeps its place among the
// integer keys on every surface.
class P {
  9 = "p9";
  k = "pk";
}
const proto: any = new P();
const o: any = Object.create(proto);
o.a = 1;
o[2] = 2;
o[20] = 20;
o.k = "own-k";
const keys: string[] = [];
for (const key in o) keys.push(key);
console.log(keys.join("|"));

const lit = { 3: "x", b: "y", 1: "z" };
const o2: any = Object.create(lit);
o2.c = 1;
o2[2] = 2;
const k2: string[] = [];
for (const key in o2) k2.push(key);
console.log(k2.join("|"));

class D {
  b = 1;
  10 = "ten";
  20 = "twenty";
}
const d: any = new D();
d[15] = "fifteen";
delete d[10];
console.log(Object.keys(d).join("|"));
console.log(Object.values(d).join("|"));
d[10] = "again";
console.log(Object.keys(d).join("|"));
console.log(Object.values(d).join("|"));
console.log(Object.entries(d).map(([k, v]) => k + "=" + v).join("|"));
console.log(JSON.stringify(d));
console.log(d);
