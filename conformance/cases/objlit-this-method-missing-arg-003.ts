// A `this`-reading function reached through `any` with missing
// arguments: a function expression that also reads `arguments`, and a
// function declaration stored as a property. Each missing parameter is
// `undefined` (§10.2.1.4), whatever its annotation says.

const g: any = {
  base: 3,
  h: function (a: number, j: number) { return [typeof j, this.base + a + j, arguments.length] },
  b: function (a: number, j: boolean) { return [typeof j, String(j), arguments.length, this.base] },
}
console.log(g.h(1), g.h(1, 2))
console.log(g.b(1), g.b(1, true))

const f: any = function (this: any, a: number, j: string) { return [typeof j, this.base + j, arguments.length] }
console.log(f.call({ base: 7 }, 1), f.call({ base: 7 }, 1, "z"))

function m(this: any, a: number, j: number) { return [typeof j, this.k + j] }
function n(this: any, a: number, j: { v: number }) { return [typeof j, String(j), this.k] }
const o: any = { k: 1, m, n }
console.log(o.m(1), o.m(1, 2))
console.log(o.n(1), o.n(1, { v: 2 }))
