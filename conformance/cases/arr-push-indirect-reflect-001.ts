// Array.prototype.push run on an array through Reflect.apply (§28.1.1)
// and through a binding that holds the borrowed method, called with
// `call` / `apply` (§20.2.3.1, §20.2.3.3): push appends each argument
// as is (§23.1.3.23), into an array of `undefined` alone and into an
// annotated `number[]` alike (the annotation types no run-time check).

const fn = () => 7
const obj = { k: 5 }
const push = Array.prototype.push

const a = [undefined]
Reflect.apply(Array.prototype.push, a, [fn])
console.log(a.length, typeof a[1], a[1]())

const b = [undefined]
push.call(b, "s")
console.log(b.length, typeof b[1], b[1] + "!")

const c = [undefined]
push.apply(c, [obj, 42])
console.log(c.length, typeof c[1], c[1].k, typeof c[2], c[2] + 1)

const d = [undefined]
Reflect.apply(push, d, [fn])
console.log(d.length, typeof d[1], d[1]())

const n: number[] = []
push.call(n, "s")
Reflect.apply(Array.prototype.push, n, ["t"])
console.log(n.length, typeof n[0], n[0] + n[1])

// a binding that is handed another method later stores every argument
let m = Array.prototype.fill
m = Array.prototype.push
const f = [undefined]
m.call(f, 1, "two")
console.log(f.length, typeof f[1], typeof f[2], f[2] + "!")
