// a prototype method read as a value and called with another argument
class X { m(x: bigint): string { return typeof x } }
console.log(X.prototype.m.call(null, "q"))
console.log(new X().m(1n))
