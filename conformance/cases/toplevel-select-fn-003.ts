function fnA(x: any): string { return "A" + x; }
function fnB(x: any): string { return "B" + x; }
const sel = process.argv.length < 99;
function sw() { f = fnB; g = fnA; }
function rdPre() { return "[" + f(1) + g(11) + "]"; }
function outerPre() { const k = () => "[" + f(2) + g(12) + "]"; return k(); }
let f = sel ? fnA : fnB;
let g = !sel ? fnA : fnB;
function rd() { return "[" + f(3) + g(13) + "]"; }
class K { m() { return "[" + f(4) + g(14) + "]"; } }
function outer() { function inner() { return "[" + f(5) + g(15) + "]"; } return inner(); }
function outer2() { const k = () => "[" + f(6) + g(16) + "]"; return k(); }
console.log(rdPre(), outerPre(), rd(), new K().m(), outer(), outer2());
console.log(f(7), g(7));
sw();
console.log(rdPre(), outerPre(), rd(), new K().m(), outer(), outer2());
console.log(f(8), g(8));
