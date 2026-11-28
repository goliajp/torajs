// an interface-typed literal with a slice member, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
interface R { k: string; n: number }
const r: R = { k: line.slice(2, 5), n: 1 }
console.log(r.k, r.k.length, JSON.stringify(r))
