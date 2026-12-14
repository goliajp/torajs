const d = new Date(0);
Object.assign(d as any, { tag: "t" });
console.log((d as any).tag);
function f(x: number) { return x; }
Object.assign(f as any, { tag: "f" });
console.log((f as any).tag);
const m = new Map<string, number>();
Object.assign(m as any, { tag: "m" });
console.log((m as any).tag);
