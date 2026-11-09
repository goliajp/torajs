// an operand converted to a primitive runs its class's own conversion method
class T { toString(r: number): string { return "T:" + typeof r } }
const t = new T()
console.log(t.toString(2))
const o: any = 10
console.log(o.toString(2))
console.log("" + t)
console.log(`${t}`)
console.log(t == ("T:undefined" as any))
class V { valueOf(r: number): number { return typeof r === "number" ? 1 : 2 } }
const v = new V()
console.log(v.valueOf(3))
const ov: any = 7
console.log(ov.valueOf(1))
console.log(+v, (v as any) + 1, (v as any) < 2 ? "lt" : "ge", -v)
class P {
  [Symbol.toPrimitive](hint: string): string { return "P:" + hint }
}
const pp = new P()
console.log(pp[Symbol.toPrimitive]("x"))
const op: any = pp
console.log(op[Symbol.toPrimitive]())
console.log("" + pp)
class B { toString(r: bigint): string { return "B:" + typeof r } }
const bb = new B()
console.log(bb.toString(1n))
const ob: any = 255
console.log(ob.toString(16))
console.log("" + bb, `${bb}`)
class Q { valueOf(d: Date): number { return typeof d === "object" ? 1 : 2 } }
const qq = new Q()
console.log(qq.valueOf(new Date(0)))
const oq: any = new Date(0)
console.log(oq.valueOf(), +qq, (qq as any) * 3)
