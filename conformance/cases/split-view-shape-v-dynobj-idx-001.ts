// a split element as a member of a literal typed any, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
function churn(): number { const j: string[] = []; for (let i = 0; i < 64; i++) j.push("Z".repeat(argc * 31)); return j.length }
function mk(s: string): any { const parts = s.split(","); const o: any = { k: parts[2] }; return o }
const o = mk(line + ",q")
churn()
console.log(JSON.stringify(o))
