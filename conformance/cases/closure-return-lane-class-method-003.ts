// A class method called by name everywhere the program spells a member
// read, and also reached as a value no member read names: a computed
// key, Reflect.get and a property descriptor of the prototype. Every
// route answers the same closures.
type F = (x: number) => number
function inc(x: number): number {
  return x + 10
}
class K {
  mix(b: boolean): () => F {
    let m = 0.5
    if (b) return () => (x) => x + m
    return () => inc
  }
}
const k = new K()
console.log(k.mix(true)()(1), k.mix(false)()(1))
const s = process.argv.length > 100 ? 'x' : 'mix'
const f1: () => F = (k as any)[s](false)
const f2: () => F = (k as any)[s](true)
console.log(f1()(1), f2()(1))
const viaReflect = Reflect.get(k, 'mix')
const f3: () => F = viaReflect(false)
const f4: () => F = viaReflect(true)
console.log(f3()(2), f4()(2))
const viaDesc = Object.getOwnPropertyDescriptor(K.prototype, 'mix')!.value
const f5: () => F = viaDesc(false)
const f6: () => F = viaDesc(true)
console.log(f5()(-1), f6()(-1))
