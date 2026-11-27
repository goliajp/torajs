function fnA(x: any): string { return "A" + x; }
function fnB(x: any): string { return "B" + x; }
const sel = process.argv.length < 99;
const a = (x: any) => "a" + x;
const b = (x: any) => "b" + x;
const da = fnA;
const db = fnB;
function rdPre() { return "[" + f(1) + g(11) + "]"; }
function outerPre() { const k = () => "[" + f(2) + g(12) + "]"; return k(); }
const f = sel ? a : b;
const g = !sel ? da : db;
function rd() { return "[" + f(3) + g(13) + "]"; }
class K { m() { return "[" + f(4) + g(14) + "]"; } }
function outer() { function inner() { return "[" + f(5) + g(15) + "]"; } return inner(); }
function outer2() { const k = () => "[" + f(6) + g(16) + "]"; return k(); }
console.log(rdPre(), outerPre(), rd(), new K().m(), outer(), outer2());
console.log(f(7), g(7), a(8), b(8), da(8), db(8));
const tag = String(sel);
let ra = (x: any) => "r" + tag + x;
let rb = (x: any) => "s" + tag + x;
const h2 = sel ? ra : rb;
ra = (x: any) => "z" + tag + x;
rb = (x: any) => "y" + tag + x;
function rr() { return h2(3); }
console.log(rr(), ra(4), rb(4), rr());
