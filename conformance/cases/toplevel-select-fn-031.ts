function fnA(x: number): number { return x + 1; }
const sel = process.argv.length > 99;
const f = sel ? fnA : { x: 7 }.x;
function use(): string { return typeof f === "function" ? String((f as any)(2)) : "v" + String(f); }
console.log(use());
