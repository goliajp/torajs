// ++ / -- on a sloppy-mode global (a property of the global object):
// ToNumeric, not ToNumber, so a BigInt steps as a BigInt; valueOf may
// store into the same global
x = { v: 1, valueOf() { x = 5; return this.v } }
console.log("global post", x++, x)
x = { v: 2, valueOf() { x = 6; return this.v } }
console.log("global pre", ++x, x)
x = { v: 3, valueOf() { x = "s"; return this.v } }
console.log("global dec", x--, x)
x = 1n
x++
console.log("global bigint", x, typeof x)
console.log("global bigint pre", ++x, x--, x)
x = "7"
console.log("global str", x++, x)

// a name only the global object carries
globalThis.q = 1n
q++
console.log("object bigint", q, typeof q)
console.log("object bigint pre", ++q, q--, q)
globalThis.r = "7"
r++
console.log("object str", r, typeof r)
globalThis.s = { v: 1, valueOf() { return this.v } }
s++
console.log("object valueOf", s)
globalThis.t = { valueOf() { return 10n } }
t--
console.log("object valueOf bigint", t)
