function fnA(x: number): number { return x + 1; }
const sel = process.argv.length < 99;
const f = sel ? fnA : ["s"][0];
function use(): string { return typeof f === "function" ? String((f as any)(2)) : "v" + f; }
console.log(use());
