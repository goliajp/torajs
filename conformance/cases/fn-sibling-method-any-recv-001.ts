// a method that unrelated classes both declare, called on receivers
// typed any, and a builtin method of the same name as a class method
type F = (x: number) => number
function inc(x: number): number { return x + 1 }
class P { each(cb: F): number { return cb(1) } }
class Q { each(cb: F): number { return cb(2) + 10 } }
const a: any = new Q()
console.log(a.each(inc))
function viaParam(o: any): number { return o.each(inc) }
console.log(viaParam(new P()), viaParam(new Q()))
function mk(): any { return new Q() }
console.log(mk().each(inc))
let sum = 0
function add(x: number): void { sum += x }
class L { forEach(cb: (x: number) => void): void { cb(100) } }
function getArr(): number[] { return [1, 2, 3] }
getArr().forEach(add)
new L().forEach(add)
console.log(sum)
