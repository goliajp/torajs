const tag = String(process.argv.length);
let a = (x: any) => "a" + tag + x;
let b = (x: any) => "b" + tag + x;
const sel = process.argv.length < 99;
const f = sel ? a : b;
a = (x: any) => "z" + tag + x;
b = (x: any) => "y" + tag + x;
function rd() { return "[" + f(1) + "]"; }
console.log(rd(), a(2), b(2));
console.log(rd());
