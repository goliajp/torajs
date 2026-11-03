// An `any` argument into a `number` parameter of a function called with
// `new` binds the value as passed (§10.2.1.3).

function F(this: any, x: number) {
  this.x = x
}
F.prototype.twice = function (this: any): any {
  return new (F as any)(this.x * 2)
}
const s: any = "5"
const nul: any = null
console.log(typeof new (F as any)(s).x, new (F as any)(s).x, new (F as any)(nul).x)
console.log(new (F as any)(4).twice().x, typeof new (F as any)(s).twice().x)
