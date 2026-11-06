// A method reading `this` reached through `any` with missing
// arguments: a typed literal's method called off an `any` alias, a
// function expression called through `call`, and one stored as a
// property. Each missing parameter is `undefined` (§10.2.1.4).

const lit = { base: 100, m(a: number, j: number) { return [typeof j, this.base + a + j] } }
const x: any = lit
console.log(x.m(1), x.m(1, 2), lit.m(1, 2))

const lit2 = { base: 5, k(a: boolean, j: { v: number }) { return [typeof a, typeof j, this.base] } }
const y: any = lit2
console.log(y.k(), y.k(true, { v: 1 }))

const f: any = function (this: any, a: number, j: number) { return [typeof j, this.base + a + j] }
console.log(f.call({ base: 7 }, 1), f.call({ base: 7 }, 1, 2))

const g: any = { base: 3, h: function (a: number, j: string) { return [typeof j, this.base + j] } }
console.log(g.h(1), g.h(1, "q"))
