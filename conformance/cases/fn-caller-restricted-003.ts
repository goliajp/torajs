// A strict function's `caller` / `arguments` throw only while nothing
// in the program changed the chain §10.1.8.1 walks: an own property
// defined on the function, a replaced [[Prototype]], or a function
// value handed to code that could do either all answer through it

function probe(label: string, f: () => any) {
  try {
    const v = f()
    console.log(label, typeof v, v === undefined ? "undefined" : String(v))
  } catch (e: any) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other")
  }
}

// own data properties defined through the reflection statics
function d1() {}
Object.defineProperty(d1, "caller", { value: 1, writable: true, configurable: true })
probe("defineProperty read", () => d1.caller)
probe("defineProperty write", () => {
  d1.caller = (() => 2) as any
  return typeof d1.caller
})
function d2() {}
Reflect.defineProperty(d2, "arguments", { value: 3 })
probe("Reflect.defineProperty read", () => d2.arguments)
probe("non-writable write", () => {
  d2.arguments = (() => 4) as any
})
function d3() {}
Object.defineProperties(d3, { caller: { value: 5 }, arguments: { value: 6 } })
probe("defineProperties caller", () => d3.caller)
probe("defineProperties arguments", () => d3.arguments)

// a replaced [[Prototype]]
function s1() {}
Object.setPrototypeOf(s1, null)
probe("null proto caller", () => s1.caller)
probe("null proto write", () => {
  s1.caller = (() => 7) as any
  return typeof s1.caller
})
function s2() {}
Object.setPrototypeOf(s2, { caller: 8 })
probe("plain proto caller", () => s2.caller)
probe("plain proto arguments", () => s2.arguments)

// a function nothing touches: every spelling of the read throws
function p1() {}
probe("bracket read", () => p1["caller"])
probe("optional read", () => p1?.caller)
probe("optional arguments", () => p1?.arguments)
probe("typeof read", () => typeof p1.arguments)
probe("bracket write", () => {
  p1["arguments"] = (() => 9) as any
})

// a parameter of the same name shadows the declaration
function useParam(p1: any) {
  return p1.caller
}
probe("shadowed by param", () => useParam({ caller: 10 }))
probe("call still works", () => p1())
