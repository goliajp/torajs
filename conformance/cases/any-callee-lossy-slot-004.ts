// a method called off an element of an any[] hands it a missing argument
class W { m(x: bigint): string { return typeof x } }
const xs: any[] = [new W()]
console.log(xs[0].m())
console.log(new W().m(2n))
