// An object literal's method that never reads `this`, reached through
// `any` with missing arguments: called off an `any` value, and read as
// a value then called through `call`. Each missing parameter is
// `undefined` (§10.2.1.4), whatever its annotation says. A method
// declaring no typed slot needs no help, and must still answer.

const x: any = { m(a: number, j: number) { return [typeof j, a + j] } }
console.log(x.m(1), x.m(1, 2))

const lit = { s(a: number, j: string) { return [typeof j, String(j)] }, b(j: boolean) { return [typeof j, j ? 1 : 0] } }
const y: any = lit
console.log(y.s(1), y.s(1, "q"), y.b(), y.b(true))

const k = { f(a: number, j: { v: number }) { return [typeof j, String(j)] } }
const kf = k.f
console.log(kf.call(null, 1), kf.call(null, 1, { v: 3 }))

const it: any = { i: 0, next() { return this.i++ }, toString() { return "T" + this.i }, z(q: any) { return typeof q } }
console.log(it.next(), it.next(), String(it), it.toString(), it.z())
