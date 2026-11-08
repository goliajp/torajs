// The %ThrowTypeError% accessors on %Function.prototype% are
// configurable: once the program deletes or redefines one, a strict
// function's `caller` / `arguments` read whatever the chain holds now

function probe(label: string, f: () => any) {
  try {
    const v = f()
    console.log(label, typeof v, v === undefined ? "undefined" : String(v))
  } catch (e: any) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other")
  }
}

function strictFn() {}
function* gen() {}

probe("before caller", () => strictFn.caller)
probe("before arguments", () => gen.arguments)
console.log("delete", delete (Function.prototype as any).caller)
probe("deleted caller", () => strictFn.caller)
probe("deleted caller gen", () => gen.caller)
Object.defineProperty(Function.prototype, "arguments", {
  get() {
    return 11
  },
  configurable: true,
})
probe("redefined arguments", () => strictFn.arguments)
probe("redefined arguments gen", () => gen.arguments)
