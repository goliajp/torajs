// The sloppy-script side of §10.2.4: a function whose own prologue
// says "use strict", a generator and an async function own no
// `caller` / `arguments` even in a sloppy script, so the reads and
// writes reach the %ThrowTypeError% accessors on %Function.prototype%.
// A sloppy ordinary function may carry the legacy own properties, so
// it is left out. Oracle: node (bun runs a `.cts` as strict code).

function strictByDirective() {
  "use strict"
}
function* gen() {}
async function af() {}

function probe(label: string, f: () => any) {
  try {
    f()
    console.log(label, "no-throw")
  } catch (e: any) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other")
  }
}

probe("directive read caller", () => strictByDirective.caller)
probe("directive read arguments", () => strictByDirective.arguments)
probe("directive write caller", () => {
  ;(strictByDirective as any).caller = 1
})
probe("gen read caller", () => gen.caller)
probe("gen write arguments", () => {
  ;(gen as any).arguments = 1
})
probe("async read arguments", () => af.arguments)
probe("async write caller", () => {
  ;(af as any).caller = 1
})
