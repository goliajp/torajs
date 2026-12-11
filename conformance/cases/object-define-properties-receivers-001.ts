function show(label: string, f: () => unknown): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "THROW", e && e.name);
  }
}
function DEF(o: any, k: any, d: any): any { const p: any = {}; p[k] = d; return Object.defineProperties(o, p); }
class K { a = 1; }
show("typed-add", () => { const o = { a: 1 }; DEF(o, "b", { value: 2, enumerable: true }); return JSON.stringify(o); });
show("typed-hidden", () => { const o = { a: 1 }; DEF(o, "b", { value: 2 }); return (o as any).b + " [" + Object.keys(o).join(",") + "]"; });
show("typed-accessor", () => { const o = { a: 1 }; DEF(o, "g", { get() { return "got"; } }); return (o as any).g; });
show("typed-returns-target", () => { const o = { a: 1 }; return DEF(o, "b", { value: 2 }) === o; });
show("typed-frozen", () => { const o = Object.freeze({ a: 1 }); return DEF(o, "b", { value: 2 }); });
show("class-instance", () => { const o = new K(); DEF(o, "b", { value: 2, enumerable: true }); return JSON.stringify(o); });
show("array-named", () => { const a = [1, 2]; DEF(a, "x", { value: 9 }); return (a as any).x + " " + a.length; });
show("array-index", () => { const a = [1, 2]; DEF(a, "0", { value: 9, enumerable: true, writable: true, configurable: true }); return a.join(","); });
show("function", () => { const f = function () {}; DEF(f, "t", { value: "t" }); return (f as any).t; });
show("date", () => { const d = new Date(0); DEF(d, "x", { value: 4 }); return (d as any).x; });
show("map", () => { const m = new Map(); DEF(m, "x", { value: 4 }); return (m as any).x; });
show("dynamic", () => { const o: any = {}; o.z = 1; DEF(o, "b", { value: 2, enumerable: true }); return JSON.stringify(o); });
show("non-object", () => DEF(1, "b", { value: 2 }));
