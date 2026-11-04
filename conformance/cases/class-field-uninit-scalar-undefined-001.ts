// A `number` or `string` field declared with no initializer holds
// undefined until something stores into it (§7.3.33 DefineField), with
// or without the definite-assignment `!`. The factory used to seed the
// type's zero, so the reads answered 0 and "".
class F {
  a!: number
  b!: string
  c: number
  d!: number
  constructor() {
    this.c = 4
  }
  init() {
    this.d = 7
  }
}
const f = new F()
console.log(f.a, f.b, typeof f.a, typeof f.b, f.c + 1)
console.log(f.a === undefined, f.b === undefined, f.d === undefined)
console.log("" + f.a + "/" + f.b)
console.log(JSON.stringify(f), Object.keys(f).join(","))
f.init()
console.log(f.d + 1, typeof f.d)
f.a = 2
f.b = "s"
console.log(f.a * 3, f.b + "!", typeof f.a, JSON.stringify(f))

// a subclass: the base constructor writes one field first, the
// subclass constructor another, a third nobody writes
class B {
  x: number
  y!: number
  constructor(x: number) {
    this.x = x
  }
}
class S extends B {
  z: number
  w!: string
  constructor() {
    super(5)
    this.z = 6
  }
}
const s = new S()
console.log(s.x, s.y, s.z, s.w, s.x + s.z)

// a base constructor that hands `this` to a method before the derived
// constructor writes its field
class PA {
  constructor() {
    this.show()
  }
  show() {}
}
class PB extends PA {
  v: number
  constructor() {
    super()
    this.v = 3
  }
  show() {
    console.log("seen", this.v)
  }
}
console.log(new PB().v)

// read from a method before and after a write
class M {
  n!: number
  get(): number {
    return this.n
  }
}
const m = new M()
console.log(m.get(), typeof m.get())
m.n = 10
console.log(m.get() + 1)
