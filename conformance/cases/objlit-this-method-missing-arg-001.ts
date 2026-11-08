// An object literal's method reading `this`, held as `any` and called
// with fewer arguments than it declares: each missing parameter is
// `undefined` (§10.2.1.4), whatever its annotation says.

const o: any = {
  base: 100,
  m(a: number, b: number, j: number) { return this.base + a + b + j * 1000 },
  n(a: number, j: number) { return [typeof j, String(j), this.base + a + j] },
  s(a: number, j: string) { return [typeof j, String(j), this.base + j] },
  b(a: number, j: boolean) { return [typeof j, String(j), this.base + (j ? 1 : 0)] },
  o(a: number, j: { x: number }) { return [typeof j, String(j), this.base + a] },
  i(a: number, j: number) {
    let k = 0
    for (let q = 0; q < 3; q++) k += j | 0
    return [typeof j, this.base + k, j + 1]
  },
}
console.log(o.m(1, 2))
console.log(o.m(1, 2, 3))
console.log(o.n(1), o.n(1, 2))
console.log(o.s(1), o.s(1, "z"))
console.log(o.b(1), o.b(1, true))
console.log(o.o(1), o.o(1, { x: 2 }))
console.log(o.i(1), o.i(1, 2))
console.log(o.m.call({ base: 5 }, 1, 2))
console.log(o.m.apply({ base: 5 }, [1, 2, 3]))
