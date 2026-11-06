// §20.5.1.1 — what one Error construction leaves on the instance: an
// own non-enumerable `message` only when one was passed, `name` from
// the prototype, and the same for a subclass that sets its own message.

class MyErr extends Error {
  code: number
  constructor(m: string, code: number) {
    super("base: " + m)
    this.message = "custom: " + m
    this.code = code
  }
}

const m = new MyErr("x", 7)
console.log(m.message, m.code, m.name)
console.log(m instanceof MyErr, m instanceof Error)
console.log(String(m))

const none = new Error()
console.log(JSON.stringify(none.message), Object.prototype.hasOwnProperty.call(none, "message"))
console.log(String(none))

console.log(JSON.stringify(Object.keys(new Error("x"))))
console.log(JSON.stringify(Object.keys(new Error("x", { cause: 1 }))))
console.log(Object.prototype.hasOwnProperty.call(new Error("x"), "message"))

const num = new RangeError(42 as any)
console.log(num.message, typeof num.message, num.name)
const undef = new Error(undefined)
console.log(Object.prototype.hasOwnProperty.call(undef, "message"))
