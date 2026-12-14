// Object.defineProperties with a property map that is a value, on receivers of every static type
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
show("lit C", () => { const o = { a: 1 }; Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("lit Cc", () => { const o = { a: 1 }; Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("lit V", () => { const o = { a: 1 }; const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("lit A", () => { const o = { a: 1 }; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("lit Ac", () => { const o = { a: 1 }; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("lit F", () => { const o = { a: 1 }; Object.defineProperties(o, mk()); return rep(o); });
show("lit ret", () => { const o = { a: 1 }; const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("lit bad", () => { const o = { a: 1 }; const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("lit getter", () => { const o = { a: 1 }; const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("lit frozen", () => { const o = { a: 1 }; Object.freeze(o); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("cls C", () => { const o = new K(); Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("cls Cc", () => { const o = new K(); Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("cls V", () => { const o = new K(); const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("cls A", () => { const o = new K(); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("cls Ac", () => { const o = new K(); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("cls F", () => { const o = new K(); Object.defineProperties(o, mk()); return rep(o); });
show("cls ret", () => { const o = new K(); const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("cls bad", () => { const o = new K(); const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("cls getter", () => { const o = new K(); const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("cls frozen", () => { const o = new K(); Object.freeze(o); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("arr C", () => { const o = [1, 2]; Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("arr Cc", () => { const o = [1, 2]; Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("arr V", () => { const o = [1, 2]; const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("arr A", () => { const o = [1, 2]; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("arr Ac", () => { const o = [1, 2]; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("arr F", () => { const o = [1, 2]; Object.defineProperties(o, mk()); return rep(o); });
show("arr ret", () => { const o = [1, 2]; const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("arr bad", () => { const o = [1, 2]; const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("arr getter", () => { const o = [1, 2]; const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("date C", () => { const o = new Date(0); Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("date Cc", () => { const o = new Date(0); Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("date V", () => { const o = new Date(0); const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("date A", () => { const o = new Date(0); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("date Ac", () => { const o = new Date(0); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("date F", () => { const o = new Date(0); Object.defineProperties(o, mk()); return rep(o); });
show("date ret", () => { const o = new Date(0); const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("date bad", () => { const o = new Date(0); const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("date getter", () => { const o = new Date(0); const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("map C", () => { const o = new Map<string, number>(); Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("map Cc", () => { const o = new Map<string, number>(); Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("map V", () => { const o = new Map<string, number>(); const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("map A", () => { const o = new Map<string, number>(); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("map Ac", () => { const o = new Map<string, number>(); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("map F", () => { const o = new Map<string, number>(); Object.defineProperties(o, mk()); return rep(o); });
show("map ret", () => { const o = new Map<string, number>(); const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("map bad", () => { const o = new Map<string, number>(); const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("map getter", () => { const o = new Map<string, number>(); const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("set C", () => { const o = new Set<number>(); Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("set Cc", () => { const o = new Set<number>(); Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("set V", () => { const o = new Set<number>(); const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("set A", () => { const o = new Set<number>(); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("set Ac", () => { const o = new Set<number>(); const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("set F", () => { const o = new Set<number>(); Object.defineProperties(o, mk()); return rep(o); });
show("set ret", () => { const o = new Set<number>(); const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("set bad", () => { const o = new Set<number>(); const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("set getter", () => { const o = new Set<number>(); const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("re C", () => { const o = /x/; Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("re Cc", () => { const o = /x/; Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("re V", () => { const o = /x/; const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("re A", () => { const o = /x/; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("re Ac", () => { const o = /x/; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("re F", () => { const o = /x/; Object.defineProperties(o, mk()); return rep(o); });
show("re ret", () => { const o = /x/; const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("re bad", () => { const o = /x/; const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("re getter", () => { const o = /x/; const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("fn C", () => { const o = function () { return 1; }; Object.defineProperties(o, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("fn Cc", () => { const o = function () { return 1; }; Object.defineProperties(o as any, { b: { value: 2, enumerable: true } } as any); return rep(o); });
show("fn V", () => { const o = function () { return 1; }; const p = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("fn A", () => { const o = function () { return 1; }; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("fn Ac", () => { const o = function () { return 1; }; const p: any = { b: { value: 2, enumerable: true } }; Object.defineProperties(o as any, p); return rep(o); });
show("fn F", () => { const o = function () { return 1; }; Object.defineProperties(o, mk()); return rep(o); });
show("fn ret", () => { const o = function () { return 1; }; const p: any = { b: { value: 2, enumerable: true } }; const r: any = Object.defineProperties(o, p); const x: any = o; return r === x; });
show("fn bad", () => { const o = function () { return 1; }; const p: any = { b: 5 }; Object.defineProperties(o, p); return rep(o); });
show("fn getter", () => { const o = function () { return 1; }; const p: any = { b: { get() { return 7; }, enumerable: true } }; Object.defineProperties(o, p); return rep(o); });
show("two", () => { const o = { a: 1 }; Object.defineProperties(o as any, { b: { value: 2, enumerable: true }, c: { value: 3, enumerable: true } } as any); return JSON.stringify(o); });
