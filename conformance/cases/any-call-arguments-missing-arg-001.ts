// A function expression reading `arguments`, reached through `any`
// with fewer arguments than it declares: a missing `number` parameter
// is `undefined` (§10.2.1.4) in `typeof` and arithmetic, and the
// arguments object counts only what was passed.

const h: any = function (a: number, j: number) { return [typeof j, a + j, arguments.length] }
console.log(h(1), h(1, 2), h.call(null, 1))

const g: any = function (this: any, a: number, j: number) { return [typeof j, this.base + a + j, arguments.length] }
console.log(g.call({ base: 7 }, 1), g.apply({ base: 7 }, [1]), g.call({ base: 7 }, 1, 2))
const o: any = { base: 4, g }
console.log(o.g(1), o.g(1, 2))

const idx: any = function (a: number, j: number) { return [typeof arguments[1], typeof j, arguments.length] }
console.log(idx(1), idx(1, 2))
