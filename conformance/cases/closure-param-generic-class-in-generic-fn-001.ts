// a closure inside a generic function annotates its parameter with
// the enclosing function's type parameter inside a generic class
class Box<T> {
  v: T
  constructor(v: T) {
    this.v = v
  }
}

function through<T>(b: Box<T>, f: (x: T) => T): T {
  const read = (bb: Box<T>) => f(bb.v)
  return read(b)
}
console.log(through(new Box(20), x => x * 2 + 2))
console.log(through(new Box("a"), x => x + "b"))
