function fnA(x: any): string { return "A" + x; }
function fnB(x: any): string { return "B" + x; }
const sel = process.argv.length < 99;
function h(x: number): number { return x / 2; }
function d(x: number): number { return x * 1.5; }
function rdPre() { return "[" + (f(1) + f(1.5) + g(11)) + "]"; }
function outerPre() { const k = () => "[" + (f(2) + f(2.5) + g(12)) + "]"; return k(); }
const f = sel ? h : d;
const g = !sel ? h : d;
function rd() { return "[" + (f(3) + f(3.5) + g(13)) + "]"; }
class K { m() { return "[" + (f(4) + f(4.5) + g(14)) + "]"; } }
function outer() { function inner() { return "[" + (f(5) + f(5.5) + g(15)) + "]"; } return inner(); }
function outer2() { const k = () => "[" + (f(6) + f(6.5) + g(16)) + "]"; return k(); }
console.log(rdPre(), outerPre(), rd(), new K().m(), outer(), outer2());
console.log(f(7), f(0.5), g(7), g(0.25));
