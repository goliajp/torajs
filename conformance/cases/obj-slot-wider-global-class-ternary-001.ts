// a top-level binding annotated with an interface takes a ternary over instances of two classes
interface I { v: number }
class A { v = 1; w = 2 }
class B { v = 3 }
let a = new A();
let b = new B();
const sel = process.argv.length < 99;
const s: I = sel ? a : b;
a = new A(); a.v = 9;
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s.v; }
console.log(use(), junk.length);
