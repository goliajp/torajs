// Computed-key fields are defined, not assigned, and a class whose only
// fields have computed keys still forwards its constructor arguments.
const k: string = process.argv.length > 99 ? "x" : "size";
class M extends Map<number, number> {
  [k] = 5;
}
try {
  const m = new M();
  console.log("ok", m.size, Object.keys(m).join(","));
} catch (e) {
  console.log("throw", (e as any).constructor.name);
}

const t: string = process.argv.length > 99 ? "x" : "tag";
class N extends Map<number, number> {
  [t] = 5;
}
const n = new N([[1, 2]]);
console.log(n.size, n.get(1), Object.keys(n).join(","), (n as any).tag);

const sym = Symbol("s");
class O extends Set<number> {
  a = 1;
  [sym] = "symval";
  ["b" + "c"] = 3;
  d: number;
}
const o = new O([4]);
console.log(o.size, Object.keys(o).join(","), (o as any)[sym], (o as any).bc);
