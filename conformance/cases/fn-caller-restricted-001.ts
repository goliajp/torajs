// §10.2.4 AddRestrictedFunctionProperties puts `caller` / `arguments`
// on %Function.prototype% only: a strict function, a generator and an
// async function own neither, so a read or a write reaches the
// %ThrowTypeError% accessors there

function strictFn(a: number): number {
  return a + 1
}
function* gen(): Generator<number> {
  yield 1
}
async function af(): Promise<number> {
  return 1
}

function probe(label: string, f: () => any) {
  try {
    const v = f()
    console.log(label, "no-throw", typeof v)
  } catch (e: any) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other")
  }
}

probe("fn read caller", () => strictFn.caller)
probe("fn read arguments", () => strictFn.arguments)
probe("fn typeof caller", () => typeof strictFn.caller)
probe("fn write caller", () => {
  ;(strictFn as any).caller = {}
})
probe("fn write arguments", () => {
  strictFn.arguments = {} as any
})
probe("gen read caller", () => gen.caller)
probe("gen read arguments", () => gen.arguments)
probe("gen write caller", () => {
  gen.caller = {} as any
})
probe("async read caller", () => af.caller)
probe("async write arguments", () => {
  af.arguments = {} as any
})

// a read in statement position still runs the getter
try {
  strictFn.caller
  console.log("stmt no-throw")
} catch (e: any) {
  console.log("stmt", e instanceof TypeError)
}

// the right-hand side runs before the store throws
let seen = 0
try {
  strictFn.caller = (seen = 1, {}) as any
} catch (e: any) {
  console.log("rhs ran", seen, e instanceof TypeError)
}

// a read from inside the function itself
function self(): any {
  return self.caller
}
probe("self read", () => self())

console.log(strictFn.hasOwnProperty("caller"), gen.hasOwnProperty("arguments"), strictFn(1))
