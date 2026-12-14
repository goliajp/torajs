function f(x: number) { return x; }
const r = Object.assign(f, { tag: "t" });
console.log((f as any).tag, r === f, r(3));
