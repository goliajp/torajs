// Array.prototype.push and fill borrowed through a binding or through
// Reflect.apply (§28.1.1) and run on an integer `number[]`: push
// appends each argument as is (§23.1.3.23) and fill stores its first
// one (§23.1.3.7), so a fraction stays a fraction and a string a
// string; the annotation types no run-time check.

const push = Array.prototype.push
const fill = Array.prototype.fill

const n: number[] = [1, 2]
Reflect.apply(push, n, [1.5])
console.log(n.length, n[2], n[0] + n[2])

const p: number[] = [1, 2]
push.apply(p, [2.25, "x"])
console.log(p.length, p[2], typeof p[3], p[3])

const q: number[] = [1, 2, 3]
fill.call(q, 0.5, 1)
console.log(q[0], q[1], q[2])

// a binding of fill alone stores only its first argument
const r = [undefined, undefined, undefined]
fill.call(r, 3, 1, 2)
console.log(r.length, r[0], r[1], r[2])

// a binding of the same name in another scope is another function:
// calling it stores nothing
function shadow() {
  const push = function (this: unknown, v: string) {
    return v + "?"
  }
  const g = [undefined]
  const k: number[] = [1, 2]
  console.log(push.call(g, "s"), g.length, typeof g[0])
  console.log(push.call(k, "t"), k.length, k[0] + k[1])
}
shadow()
