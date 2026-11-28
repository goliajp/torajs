// a split element as a member declared any, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
function churn(): number { const j: string[] = []; for (let i = 0; i < 64; i++) j.push("Z".repeat(argc * 31)); return j.length }
function mk(s: string): { v: any } { const parts = s.split(","); return { v: parts[2] } }
const o = mk(line + ",q")
churn()
console.log(JSON.stringify(o))
