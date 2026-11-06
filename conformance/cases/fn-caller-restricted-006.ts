// %Function.prototype% reached through another function's `__proto__`
// or through `new.target`: the strict function's `caller` reads the
// chain as the program left it

function probe(label: string, f: () => any) {
  try {
    const v = f()
    console.log(label, typeof v, v === undefined ? "undefined" : String(v))
  } catch (e: any) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other")
  }
}

function h() {}
function strictFn() {}
function other() {}

probe("before", () => strictFn.caller)
probe("before index", () => strictFn["caller"])
console.log("delete", delete (h as any).__proto__.caller)
probe("deleted", () => strictFn.caller)
probe("deleted index", () => other["caller"])
Object.defineProperty((h as any).__proto__, "arguments", {
  get() {
    return 5
  },
  configurable: true,
})
probe("redefined arguments", () => strictFn.arguments)
