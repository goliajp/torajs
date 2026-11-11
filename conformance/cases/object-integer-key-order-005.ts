// A dict object and a class with integer-named fields enumerate their
// integer-index keys first on every surface, for...in and inspect
// included; an object without integer keys keeps creation order.
const d: any = { b: 1 };
d[3] = 1;
d.a = 2;
d["1"] = 3;
d["01"] = 4;
d["4294967295"] = 5;
d["4294967294"] = 6;
const fk: string[] = [];
for (const k in d) fk.push(k);
console.log(fk.join("|"));
console.log(Object.getOwnPropertyNames(d).join("|"));
console.log(Reflect.ownKeys(d).join("|"));
console.log(Object.values(d).join("|"));
console.log(Object.entries(d).map(([k, v]) => k + "=" + v).join("|"));
console.log(d);
const cp = { ...d };
console.log(Object.keys(cp).join("|"));

class K {
  x = 1;
  5 = "five";
  "2" = "two";
}
const k = new K();
console.log(k);
const kk: string[] = [];
for (const key in k) kk.push(key);
console.log(kk.join("|"), JSON.stringify(k), Object.keys(k).join("|"));
console.log(Object.getOwnPropertyNames(k).join("|"), Reflect.ownKeys(k).join("|"));
console.log(Object.keys({ ...k }).join("|"));
console.log(Object.keys(Object.assign({}, k)).join("|"));

const plain = { a: 1, b: 2 };
console.log(Object.keys(plain).join("|"), JSON.stringify(plain));
console.log(plain);
