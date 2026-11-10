class P { static s(x: bigint): string { return typeof x } }
class Q { m(x: bigint): string { return typeof x } }
const e: bigint[] = []
console.log(P.s(...e))
console.log(new Q().m(...e))
class R { static s(x: Date): string { return typeof x } }
const holder = { k: R }
const hk: any = holder.k
console.log(hk.s())
