function show(label: string, f: () => unknown): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "THROW", e && e.name);
  }
}
const s = Symbol("x");
function mk(): any { const o: any = {}; o[s] = 1; return o; }
show("deleteProperty", () => { const o = mk(); const f = Reflect.deleteProperty; return String(f(o, s)) + "," + Object.getOwnPropertySymbols(o).length; });
show("has", () => { const o = mk(); const f = Reflect.has; return f(o, s); });
show("get", () => { const o = mk(); const f = Reflect.get; return f(o, s); });
show("set", () => { const o: any = {}; const f = Reflect.set; const r = f(o, s, 3); return String(r) + "," + o[s]; });
show("reflect gopd", () => { const o = mk(); const f = Reflect.getOwnPropertyDescriptor; return JSON.stringify(f(o, s)); });
show("object gopd", () => { const o = mk(); const f = Object.getOwnPropertyDescriptor; return JSON.stringify(f(o, s)); });
show("hasOwn", () => { const o = mk(); const f = Object.hasOwn; return f(o, s); });
show("defineProperty", () => { const o: any = {}; const f = Reflect.defineProperty; const r = f(o, s, { value: 5 }); return String(r) + "," + o[s]; });
let log: string[] = [];
const key: any = { toString() { log.push("key"); return "k"; } };
show("deleteProperty hook", () => { log = []; const o: any = { k: 1 }; const f = Reflect.deleteProperty; const r = f(o, key); return String(r) + "," + log.join("/") + "," + Object.keys(o).length; });
show("deleteProperty bad-target", () => { log = []; const f = Reflect.deleteProperty; try { f(1 as any, key); } catch (e: any) { return e.name + "," + log.join("/"); } return "no-throw"; });
