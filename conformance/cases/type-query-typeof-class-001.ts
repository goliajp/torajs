class C { static k = 3; constructor(public x: number) {} m() { return this.x + 1 } }
const K: typeof C = C
console.log(new K(4).m(), K.k)
function make(ctor: typeof C, v: number): C { return new ctor(v) }
console.log(make(C, 9).x)
class D extends C { constructor(x: number) { super(x * 2) } }
console.log(make(D, 5).x, make(D, 5) instanceof D)
const cs: (typeof C)[] = [C, D]
for (const k of cs) console.log(new k(1).m(), k.name)
let v = 5
const w: typeof v = 6
console.log(w + v)
const o = { a: 1, b: "s" }
const p: typeof o = { a: 2, b: "t" }
console.log(p.a, p.b)
function f(x: number) { return x * 2 }
const g: typeof f = (y: number) => y + 1
console.log(g(3))
