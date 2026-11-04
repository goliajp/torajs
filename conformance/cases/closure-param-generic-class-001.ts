// a closure parameter annotated with a generic class instantiation
// resolves the way a function declaration's does
class Box<T> {
  v: T
  constructor(v: T) {
    this.v = v
  }
}

const num = (b: Box<number>) => b.v + 1
console.log(num(new Box(41)))

const str = (b: Box<string>): string => b.v.toUpperCase()
console.log(str(new Box("ok")))

const both = [new Box(1), new Box(2)].map((b: Box<number>) => b.v * 10)
console.log(both.join(","))
