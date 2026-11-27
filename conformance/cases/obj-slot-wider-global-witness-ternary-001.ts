// a top-level binding annotated with an interface with a method takes a ternary over two class instances
interface M { v: number; m(): number }
class A { w = 2; v = 1; m(): number { return this.v + 10; } }
class B { v = 3; m(): number { return this.v + 20; } }
let a = new A();
let b = new B();
const sel = process.argv.length < 99;
const s: M = sel ? a : b;
a = new A(); a.v = 9;
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s.m() + s.v; }
console.log(use(), junk.length);
