const m = new Map<string, number>();
const r = Object.assign(m, { tag: "t" });
console.log((m as any).tag, r === m, r.size);
const s = new Set<number>();
Object.assign(s, { tag: "s" }, { n: 1 });
console.log((s as any).tag, (s as any).n);
