// a returned annotated literal with a split element member, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
function mkO(s: string): { k: string } {
  const parts = s.split(",")
  return { k: parts[2] }
}
const o = mkO(line)
console.log(o.k, o.k.length, JSON.stringify(o))
