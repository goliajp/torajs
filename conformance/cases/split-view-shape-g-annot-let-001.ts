// an annotated binding of a literal with a split element member, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
const parts = line.split(",")
const o: { k: string } = { k: parts[1] }
console.log(o.k, o.k.length, JSON.stringify(o))
