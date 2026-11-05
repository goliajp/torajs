// a program's own `class Promise<T>` shadows the built-in, so a
// closure parameter annotated `Promise<number>` names that class
class Promise<T> {
  v: T
  constructor(v: T) {
    this.v = v
  }
  get(): T {
    return this.v
  }
}

const read = (p: Promise<number>) => p.v + 1
console.log(read(new Promise(41)))

const show = (p: Promise<string>): string => p.get().toUpperCase()
console.log(show(new Promise("ok")))
