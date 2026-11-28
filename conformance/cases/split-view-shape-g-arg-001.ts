// a literal with a view member passed as an argument, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
function show(o: { k: string }): string {
  return o.k + "/" + o.k.length
}
const parts = line.split(",")
console.log(show({ k: parts[1] }), show({ k: line.slice(0, 3) }))
