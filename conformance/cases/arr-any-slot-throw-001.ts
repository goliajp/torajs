// An `any` value that is not an array, met by an array-annotated binding,
// assignment or return inside a function, raises the TypeError of the
// annotated slot at that call, inside the caller's `try`, every call.
//
// The function's own body has nothing else that raises, so the caller
// checks for the throw only because the slot is one an `any` value is
// cast into. Before, the raise was left pending: the caller's `try`
// finished, a later check in the loop picked it up, and the calls
// alternated between returning and throwing.
//
// bun strips the annotations and never raises, so every "c" below reads
// "o" there; the two "kept" lines are the same.

function viaLet(r: any): number {
  const s: string[] = r
  return 1
}

function viaAssign(r: any): number {
  let s: string[] = []
  s = r
  return 2
}

function viaParam(s: string[], r: any): number {
  s = r
  return 3
}

function viaReturn(r: any): string[] {
  return r
}

function viaReturnAs(r: any): string[] {
  return r as string[]
}

function viaNumber(r: any): number {
  const s: number[] = r
  return 6
}

function viaAnyArray(r: any): number {
  const s: any[] = r
  return 7
}

function run(name: string, f: (r: any) => unknown): void {
  let out = ""
  for (let i = 0; i < 4; i++) {
    try {
      f({ s: "x" })
      out += "o"
    } catch (e) {
      out += e instanceof TypeError ? "c" : "?"
    }
  }
  console.log(name, out)
}

function direct(): void {
  let out = ""
  for (let i = 0; i < 4; i++) {
    try {
      viaLet({ s: "x" })
      out += "o"
    } catch (e) {
      out += "c"
    }
    try {
      viaReturn({ s: "x" })
      out += "o"
    } catch (e) {
      out += "c"
    }
  }
  console.log("direct", out)
}

run("let", viaLet)
run("assign", viaAssign)
run("param", (r) => viaParam([], r))
run("return", viaReturn)
run("returnAs", viaReturnAs)
run("number", viaNumber)
run("anyArray", viaAnyArray)
direct()

// an array still shares: the returned binding is the argument
const q: any = "a&b"
const r = q.split("&")
const kept = viaReturn(r)
kept[0] = "z"
console.log("kept", kept === r, r[0], kept.length)
const n: any = [1, 2]
console.log("kept number", viaNumber(n), viaAnyArray(n))
