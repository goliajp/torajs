// a class field initialized from a literal with a view member, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
class C {
  o: { k: string }
  constructor(s: string) {
    this.o = { k: s.split(",")[1] }
  }
}
console.log(JSON.stringify(new C(line).o))
