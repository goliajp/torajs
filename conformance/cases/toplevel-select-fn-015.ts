function fnA(x: any): string { return "A" + x; }
function fnB(x: any): string { return "B" + x; }
const sel = process.argv.length < 99;
function ra(...xs: number[]): number { return xs.length; }
function rb(...xs: number[]): number { return xs.length * 10; }
function rdPre() { return "[" + (f(1, 2, 3) + g(1)) + "]"; }
function outerPre() { const k = () => "[" + (f(2, 2, 3) + g(2)) + "]"; return k(); }
const f = sel ? ra : rb;
const g = !sel ? ra : rb;
function rd() { return "[" + (f(3, 2, 3) + g(3)) + "]"; }
class K { m() { return "[" + (f(4, 2, 3) + g(4)) + "]"; } }
function outer() { function inner() { return "[" + (f(5, 2, 3) + g(5)) + "]"; } return inner(); }
function outer2() { const k = () => "[" + (f(6, 2, 3) + g(6)) + "]"; return k(); }
console.log(rdPre(), outerPre(), rd(), new K().m(), outer(), outer2());
console.log(f(1, 2), g(1, 2, 3, 4));
