function fnA(x: number): number { return x + 1; }
function fnB(x: number): number { return x * 10; }
const sel = process.argv.length < 99;
const f = sel ? fnA : { g: fnB }.g;
function use(): number { return f(2); }
console.log(use());
