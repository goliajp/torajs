// Array.prototype.push borrowed and run on an array of `undefined`
// alone, through `apply` (§20.2.3.1), a literal's own method with
// `call` / `apply` (§20.2.3.3), and the same for unshift / splice:
// push appends each argument as is (§23.1.3.23), so the elements read
// back as the function, number, string and object handed over.

const fn = () => 7
const obj = { k: 5 }

const a = [undefined]
Array.prototype.push.apply(a, [fn])
console.log(a.length, typeof a[1], a[1]())

const b = [undefined]
;[].push.call(b, 42)
console.log(b.length, typeof b[1], b[1] + 1)

const c = [undefined]
;[].push.apply(c, ["s", obj])
console.log(c.length, typeof c[1], c[1] + "!", typeof c[2], c[2].k)

const d = [undefined, undefined]
Array.prototype.unshift.apply(d, [fn])
console.log(d.length, typeof d[0], d[0]())

const e = [undefined]
Array.prototype.splice.apply(e, [0, 0, obj])
console.log(e.length, typeof e[0], e[0].k)

// an argument list not written out hands each of its elements
const xs = [3, 4]
const g = [undefined]
;[].push.apply(g, xs)
console.log(g.length, g[1] + g[2])

// an absent or nullish argument list hands nothing (§20.2.3.1 step 3)
const h = [undefined]
;[].push.apply(h, null)
Array.prototype.push.apply(h)
console.log(h.length, typeof h[0])
