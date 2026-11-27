function fnA(x: number): number { return x + 1; }
const fnB = (x: number) => x * 10;
const sel = process.argv.length < 99;
const f = sel ? fnA : fnB;
function use(): number { return f(2); }
console.log(use());
