class B { v = 1 }
class A { x = 0; b: B = new B() }
class C { b: B = new B(); x = 0; y = 2 }
function f(a: A) { a.b = new B(); a.b.v = 5; return a.b.v }
const c = new C()
console.log(f(c), c.b.v)
const a: A = c
const bb = a.b
console.log(bb.v, a.x, bb === c.b)
const o: A = { x: 3, b: new B() }
o.b = new B()
console.log(o.b.v, o.x)
