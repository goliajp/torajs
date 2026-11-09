// a prototype method run through Reflect.apply with no arguments
class X { m(x: bigint): string { return typeof x } }
console.log(Reflect.apply(X.prototype.m, null, []))
console.log(new X().m(1n))
