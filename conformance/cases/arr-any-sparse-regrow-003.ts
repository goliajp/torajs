// every entry that writes length, on a shortened sparse tail
function born(): any[] { const x: any[] = [7, 8]; x.length = 4294967295; x.length = 50; return x }
function show(tag: string, x: any[]) { console.log(tag, x.length, 1 in x, 2 in x, 30 in x, 49 in x, 50 in x, x[30], Object.keys(x).join()) }
const p = born(); p.length = 80; show("assign", p);
const q = born(); Object.defineProperty(q, "length", { value: 80 }); show("define", q);
const r = born(); Reflect.set(r, "length", 80); show("reflect", r);
const s = born(); (s as any).length = 80; show("any-recv", s);
const t = born(); t.length++; show("incr", t);
const u = born(); u.length += 30; show("compound", u);
const v = born(); v[70] = "w"; show("gap-write", v);
const w = born(); w.length = 2; w.length = 80; show("shrink-inside", w);
const y = born(); y.length = 60; y.length = 4294967295; y.length = 55; y.length = 90; show("twice", y);
