// identity and descriptor of an installed cause; short and heap string causes
const o: any = { k: 1 }
const e = new Error("m", { cause: o })
console.log(e.cause === o)
const d: any = Object.getOwnPropertyDescriptor(e, "cause")
console.log(d.enumerable, d.writable, d.configurable, d.value === o)
console.log(Object.keys(e).length, Object.prototype.hasOwnProperty.call(e, "cause"))
o.k = 2
const viaE: any = e.cause
console.log(viaE.k)
const es = new Error("m", { cause: "ab" })
const sc: any = es.cause
console.log(sc, typeof sc, sc.length)
const big: string = "h".repeat(50) + "!"
const eh = new Error("m", { cause: big })
const hc: any = eh.cause
console.log(hc === big, hc.length, hc.slice(48))
const ae = new AggregateError([1, 2], "agg", { cause: o })
console.log(ae.cause === o, ae.errors.length, Object.getOwnPropertyDescriptor(ae, "cause")!.enumerable)
const te = new TypeError("t", { cause: big })
console.log(te.cause === big, te instanceof TypeError)
