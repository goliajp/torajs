// as 022, through a setter: a class whose setter takes another class's
// instance stands where a class whose same setter takes its own is
// expected, and is handed one of those, whose field it writes an any
// value into
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
class P { set c(a: A) {} }
class Q { set c(b: B) { b.x = v; } }
const p: P = new Q();
const a = new A();
p.c = a;
let t = 0;
for (let k = 0; k < 3; k++) t += a.x;
console.log(t, typeof a.x);
