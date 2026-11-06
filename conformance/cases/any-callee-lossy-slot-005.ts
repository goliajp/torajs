// a method called off an any parameter hands it a missing argument
class D { m(x: number): string { return typeof x + ":" + String(x) } }
function viaAny(o: any) { return o.m() }
console.log(viaAny(new D()))
console.log(new D().m(3))
