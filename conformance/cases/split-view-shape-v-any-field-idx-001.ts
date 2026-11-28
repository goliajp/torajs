// a split element into a class field declared any, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
function churn(): number { const j: string[] = []; for (let i = 0; i < 64; i++) j.push("Z".repeat(argc * 31)); return j.length }
class B { v: any = 0 }
function mk(s: string): B { const parts = s.split(","); const b = new B(); b.v = parts[2]; return b }
const b = mk(line + ",q")
churn()
console.log(String(b.v), typeof b.v)
