// a returned literal with a split element member, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
function mkO(s: string) {
  const parts = s.split(",")
  return { k: parts[2] }
}
const o = mkO(line + ",zz")
const junk: string[] = []
for (let i = 0; i < 64; i++) junk.push("Z".repeat(argc * 31))
console.log(o.k, o.k.length, JSON.stringify(o), junk.length)
