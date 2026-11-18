// named reads of a declared function's own properties: hit, absent key,
// no property bag at all, a stored undefined, a deleted key, rewrites
// and a write through an any alias

function f(): number { return 1 }
f.x = 5
f.d = 2.5
f.s = "ab"
f.o = { a: 1 }
console.log(f.x, f.d, f.s, f.o.a)
console.log(typeof f.x, typeof f.d, typeof f.s, typeof f.o)

// absent key on a function that has a property bag
console.log(f.y, typeof f.y)

// a function that never had a property written
function g(): number { return 2 }
console.log(g.z, typeof g.z)

// an own property whose value is undefined is a hit
const u: any = undefined
f.u = u
console.log(f.u, typeof f.u)

// read-modify-write in a loop, then a change of the stored type
function h(): number { return 3 }
h.n = 1
for (let i = 0; i < 4; i = i + 1) { h.n = h.n + i }
console.log(h.n)
h.n = "text"
console.log(h.n, typeof h.n)

// a write through an any alias is seen by the function's named read
function k(): number { return 4 }
k.p = 1
const alias: any = k
alias.p = 9
alias.q = "qq"
console.log(k.p, k.q)

// a key deleted through an any reference reads as absent, then again
// as a hit once written back
function m(): number { return 5 }
function drop(o: any): void { delete o.x }
m.x = 5
m.y = 6
drop(m)
console.log(m.x, typeof m.x, m.y)
m.x = 7
console.log(m.x)

// one function read from inside another
function reader(): number {
  return f.x + f.d
}
console.log(reader())
