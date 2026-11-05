// a generic class instantiated at a generic function type's parameter
class Box<T> {
  v: T
  constructor(v: T) {
    this.v = v
  }
}

function open(cb: <T>(b: Box<T>) => T, b: Box<number>): number {
  return cb(b) + 1
}
console.log(open(b => b.v, new Box(41)))

const unbox: <T>(b: Box<T>) => T = b => b.v
console.log(unbox(new Box("s")), unbox(new Box(7)))

const rebox: <T>(b: Box<T>) => Box<T> = b => new Box(b.v)
console.log(rebox(new Box(3)).v)

// a generic object type and a generic array alias at one
type Cell<T> = { v: T }
type List<T> = T[]
const get: <T>(c: Cell<T>) => T = c => c.v
console.log(get({ v: 5 }), get({ v: "five" }))
const first: <T>(l: List<T>) => T = l => l[0]
console.log(first([8, 9]), first(["x"]))
