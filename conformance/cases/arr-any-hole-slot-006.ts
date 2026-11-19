// The same moves over an `any[]` whose holes came from a length grow,
// and the holes a splice / concat / slice product carries out of it.
const q3: any[] = [1];
q3.length = 5;
q3[2] = 3;
q3[3] = 4;
Object.defineProperty(q3, 4, { value: "X", writable: true, enumerable: true, configurable: false });
q3.copyWithin(1, 0, 3);
console.log(q3.join(), 1 in q3, 2 in q3, 3 in q3);

const t2: any[] = [1, 2];
t2.length = 3;
t2[3] = 4;
Object.defineProperty(t2, 3, { value: 4, enumerable: false, writable: true, configurable: true });
t2.splice(0, 1);
console.log(t2.length, 0 in t2, t2[0], 1 in t2, 2 in t2, t2[2]);

const r2: any[] = [];
r2.length = 4;
r2[0] = "a";
r2[3] = "d";
Object.defineProperty(r2, 0, { value: "a", enumerable: false, writable: true, configurable: true });
r2.reverse();
console.log(0 in r2, 1 in r2, 2 in r2, 3 in r2, r2[0], r2[3]);

const u: any[] = [1];
u.length = 3;
u[2] = { k: 1 };
const ur = u.splice(0, 3);
console.log(ur.length, 1 in ur, JSON.stringify(ur), Object.keys(ur).join());
const v: any[] = ["v"];
v[2] = "w";
const vc = ([0] as any[]).concat(v);
console.log(vc.length, 2 in vc, 3 in vc, JSON.stringify(vc));
const vs = v.slice(0, 3);
console.log(vs.length, 1 in vs, Object.keys(vs).join());
