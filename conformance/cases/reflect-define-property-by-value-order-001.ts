function show(label: string, f: () => unknown): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "THROW", e && e.name);
  }
}
let log: string[] = [];
const key: any = { toString() { log.push("key"); return "k"; } };
const bad: any = { toString() { log.push("badkey"); throw new RangeError("k"); } };
const rd = Reflect.defineProperty;
const dp = Object.defineProperty;
function run(label: string, f: () => unknown): void {
  log = [];
  let r = "";
  try { r = String(f()); } catch (e: any) { r = "THROW " + (e && e.name); }
  console.log(label, r, "[" + log.join(",") + "]");
}
run("reflect value bad-desc", () => rd({}, key, 5 as any));
run("reflect direct bad-desc", () => Reflect.defineProperty({}, key, 5 as any));
run("object value bad-desc", () => dp({}, key, 5 as any));
run("object direct bad-desc", () => Object.defineProperty({}, key, 5 as any));
run("reflect value bad-target", () => rd(1 as any, key, 5 as any));
run("object value bad-target", () => dp(1 as any, key, 5 as any));
run("reflect value throwing-key", () => rd({}, bad, { value: 1 }));
run("reflect value throwing-key bad-desc", () => rd({}, bad, 5 as any));
run("object value throwing-key bad-desc", () => dp({}, bad, 5 as any));
run("reflect value ok", () => { const o: any = {}; const r = rd(o, key, { value: 4 }); return String(r) + "," + o.k; });
show("reflect value symbol", () => { const s = Symbol("x"); const o: any = {}; const r = rd(o, s, { value: 1 }); return String(r) + "," + String(o[s]) + "," + Object.getOwnPropertyNames(o).length + "," + Object.getOwnPropertySymbols(o).length; });
show("reflect direct symbol", () => { const s = Symbol("x"); const o: any = {}; const r = Reflect.defineProperty(o, s, { value: 1 }); return String(r) + "," + String(o[s]) + "," + Object.getOwnPropertyNames(o).length + "," + Object.getOwnPropertySymbols(o).length; });
show("object value symbol", () => { const s = Symbol("x"); const o: any = {}; dp(o, s, { value: 1 }); return String(o[s]) + "," + Object.getOwnPropertyNames(o).length + "," + Object.getOwnPropertySymbols(o).length; });
show("reflect value number-key", () => { const o: any = {}; rd(o, 1.5, { value: 1, enumerable: true }); return JSON.stringify(o); });
show("reflect value frozen", () => { const o: any = Object.freeze({}); return rd(o, "k", { value: 1 }); });
show("reflect value typed-target", () => { const o = { a: 1 }; const r = rd(o, "b", { value: 2, enumerable: true }); return String(r) + "," + (o as any).b; });
