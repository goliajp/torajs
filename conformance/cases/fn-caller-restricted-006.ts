// %Function.prototype% reached through another function's `__proto__`:
// the strict function's `caller` reads the chain as the program left
// it

function probe(label: string, f: () => any) {
  try {
    const v = f()
    console.log(label, typeof v, v === undefined ? "undefined" : String(v))
  } catch (e: any) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other")
  }
}

function h() {}
const hv: any = h
function strictFn() {}
function other() {}

probe("before", () => strictFn.caller)
probe("before index", () => strictFn["caller"])
console.log("delete", delete hv.__proto__.caller)
probe("deleted", () => strictFn.caller)
probe("deleted index", () => other["caller"])
Object.defineProperty(hv.__proto__, "arguments", {
  get() {
    return 5
  },
  configurable: true,
})
probe("redefined arguments", () => strictFn.arguments)
