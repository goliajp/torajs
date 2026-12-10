// An unannotated top-level binding initialized with an assertion of a
// freshly parsed value keeps every property of that value (§13.5): a
// function body that reads it sees the properties the type does not
// name, the same object, and hands it to a `Foo` parameter intact.

class Foo { v = 0 }

const text = process.argv.length > 100 ? "{}" : '{"v":40,"x":[1]}'

function one(x: Foo): number { return x.v * 10 }

const fresh = JSON.parse(text) as Foo
const keep = fresh
function go(): void {
  console.log(fresh.v, JSON.stringify(fresh), (fresh as any).x, one(fresh), keep === fresh)
}
go()
