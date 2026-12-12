// Object.defineProperty with a descriptor that is a value, on receivers of every static type
function show(label: string, f: () => unknown): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "THROW", e && e.name);
  }
}
function rep(o: any): string {
  return String(o.b) + "," + Object.getOwnPropertyNames(o).filter((k: string) => k === "b").length;
}
function mk(): any {
  return { b: { value: 2, enumerable: true } };
}
function mkd(): any {
  return { value: 2, enumerable: true };
}
class K {
  a = 1;
}
show("date C", () => { const o = new Date(0); Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("date V", () => { const o = new Date(0); const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("date A", () => { const o = new Date(0); const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("date K", () => { const o = new Date(0); const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("date F", () => { const o = new Date(0); Object.defineProperty(o, "b", mkd()); return rep(o); });
show("date ret", () => { const o = new Date(0); const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("date bad", () => { const o = new Date(0); const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("date getter", () => { const o = new Date(0); const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("map C", () => { const o = new Map<string, number>(); Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("map V", () => { const o = new Map<string, number>(); const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("map A", () => { const o = new Map<string, number>(); const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("map K", () => { const o = new Map<string, number>(); const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("map F", () => { const o = new Map<string, number>(); Object.defineProperty(o, "b", mkd()); return rep(o); });
show("map ret", () => { const o = new Map<string, number>(); const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("map bad", () => { const o = new Map<string, number>(); const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("map getter", () => { const o = new Map<string, number>(); const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("set C", () => { const o = new Set<number>(); Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("set V", () => { const o = new Set<number>(); const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("set A", () => { const o = new Set<number>(); const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("set K", () => { const o = new Set<number>(); const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("set F", () => { const o = new Set<number>(); Object.defineProperty(o, "b", mkd()); return rep(o); });
show("set ret", () => { const o = new Set<number>(); const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("set bad", () => { const o = new Set<number>(); const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("set getter", () => { const o = new Set<number>(); const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("re C", () => { const o = /x/; Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("re V", () => { const o = /x/; const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("re A", () => { const o = /x/; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("re K", () => { const o = /x/; const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("re F", () => { const o = /x/; Object.defineProperty(o, "b", mkd()); return rep(o); });
show("re ret", () => { const o = /x/; const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("re bad", () => { const o = /x/; const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("re getter", () => { const o = /x/; const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("cls C", () => { const o = new K(); Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("cls V", () => { const o = new K(); const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("cls A", () => { const o = new K(); const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("cls K", () => { const o = new K(); const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("cls F", () => { const o = new K(); Object.defineProperty(o, "b", mkd()); return rep(o); });
show("cls ret", () => { const o = new K(); const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("cls bad", () => { const o = new K(); const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("cls getter", () => { const o = new K(); const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("arr C", () => { const o = [1, 2]; Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("arr V", () => { const o = [1, 2]; const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("arr A", () => { const o = [1, 2]; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("arr K", () => { const o = [1, 2]; const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("arr F", () => { const o = [1, 2]; Object.defineProperty(o, "b", mkd()); return rep(o); });
show("arr ret", () => { const o = [1, 2]; const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("arr bad", () => { const o = [1, 2]; const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("arr getter", () => { const o = [1, 2]; const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("fn C", () => { const o = function () { return 1; }; Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("fn V", () => { const o = function () { return 1; }; const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("fn A", () => { const o = function () { return 1; }; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("fn K", () => { const o = function () { return 1; }; const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("fn F", () => { const o = function () { return 1; }; Object.defineProperty(o, "b", mkd()); return rep(o); });
show("fn ret", () => { const o = function () { return 1; }; const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("fn bad", () => { const o = function () { return 1; }; const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("fn getter", () => { const o = function () { return 1; }; const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("lit C", () => { const o = { a: 1 }; Object.defineProperty(o, "b", { value: 2, enumerable: true } as any); return rep(o); });
show("lit V", () => { const o = { a: 1 }; const d = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("lit A", () => { const o = { a: 1 }; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
show("lit K", () => { const o = { a: 1 }; const k: any = "b"; const d: any = { value: 2, enumerable: true }; Object.defineProperty(o, k, d); return rep(o); });
show("lit F", () => { const o = { a: 1 }; Object.defineProperty(o, "b", mkd()); return rep(o); });
show("lit ret", () => { const o = { a: 1 }; const d: any = { value: 2, enumerable: true }; const r: any = Object.defineProperty(o, "b", d); const x: any = o; return r === x; });
show("lit bad", () => { const o = { a: 1 }; const d: any = 5; Object.defineProperty(o, "b", d); return rep(o); });
show("lit getter", () => { const o = { a: 1 }; const d: any = { get() { return 7; }, enumerable: true }; Object.defineProperty(o, "b", d); return rep(o); });
