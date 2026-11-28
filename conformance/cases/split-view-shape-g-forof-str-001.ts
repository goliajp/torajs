// for-of characters into literal members, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
const keep: { k: string }[] = []
for (const c of "xyz") keep.push({ k: c })
console.log(JSON.stringify(keep), keep[0].k)
