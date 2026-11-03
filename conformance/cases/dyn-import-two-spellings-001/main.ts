// one module named by several specifier spellings is one module record:
// the same namespace object, its body evaluated once
const p = import("./a.ts");
const q = import("./a");
const r = import("./sub/../a.ts");
const [x, y, z] = await Promise.all([p, q, r]);
console.log(x === y, y === z, x.v);
x.bump();
console.log(z.v);
const j1 = await import("./d.json", { with: { type: "json" } });
const j2 = await import("./sub/../d.json", { with: { type: "json" } });
console.log(j1 === j2, j2.default.k);
const e1 = await import("./t.ts").then(() => "ok", (e) => e);
const e2 = await import("./t").then(() => "ok", (e) => e);
console.log(e1 === e2, e1.message);
const b = await import("./sub/b.ts");
console.log(b.w);
