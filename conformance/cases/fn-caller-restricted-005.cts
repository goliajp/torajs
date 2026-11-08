// A sloppy script: a sloppy ordinary function may carry the legacy
// own `caller` / `arguments` and is left on its own-property lanes,
// while a generator still owns neither, spelled with brackets or `?.`
// too. Oracle: node (bun runs a `.cts` as strict code).

function sloppy() {}
function* gen() {}

function probe(label: string, f: () => any) {
  try {
    f()
    console.log(label, "no-throw")
  } catch (e: any) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other")
  }
}

probe("sloppy read caller", () => sloppy.caller)
probe("sloppy read arguments", () => sloppy.arguments)
probe("gen bracket caller", () => gen["caller"])
probe("gen optional arguments", () => gen?.arguments)
