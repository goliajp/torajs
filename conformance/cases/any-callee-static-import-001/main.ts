// a class object imported under another name, read as a value
import Other, { S as T2, N as N2 } from "./a.ts"
const t: any = T2
console.log(t.s())
const d: any = Other
console.log(d.s("w"))
const n: any = N2
console.log(n.s())
console.log(T2.s(1n), Other.s(2n), N2.s(3))
