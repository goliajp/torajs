// The own keys of an object reached through a class type it is no
// instance of are the object's own, in its own order: Object.keys,
// values and entries, for-in, spread, Object.assign and JSON.stringify
// walk the object itself, whether it holds the class's fields in
// another order, more fields after them, or is an object of no class.
class N {
  x = 1;
  y = 10;
}
class P {
  z = 5;
  y = 7;
  x = 2;
}
class Q {
  x = 3;
  y = 30;
  w = "q";
}

function show(n: N): string {
  const k: string[] = [];
  for (const q in n) k.push(q);
  return [
    JSON.stringify(Object.keys(n)),
    JSON.stringify(Object.values(n)),
    JSON.stringify(Object.entries(n)),
    k.join(","),
    JSON.stringify({ ...n }),
    JSON.stringify(Object.assign({}, n)),
    JSON.stringify(n),
  ].join(" ");
}

console.log(show(new N()));
console.log(show(new P()));
console.log(show(new Q()));
const o: { y: number; x: number; v: boolean } = { y: 4, x: 8, v: true };
console.log(show(o));
const ns: N[] = [new N(), new P(), new Q(), o];
let keys = 0;
for (const e of ns) keys += Object.keys(e).length;
console.log(keys, Object.keys(ns[1]).join(""), Object.values(ns[2]).join(""));
