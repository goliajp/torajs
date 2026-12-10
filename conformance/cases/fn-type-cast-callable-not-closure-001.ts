// An assertion of an `any` callable that is no closure (a builtin
// method, a bound function, a class, a Proxy over a function) to a
// function type converts nothing (§13.5): calling the binding calls the
// value itself, whether the binding is a top-level one read in a
// function body, one read at the top level, or a function's local.

class K { n: number; constructor(n: number) { this.n = n; } }

const builtin: any = Math.abs
const bound: any = Math.max.bind(null, 7)
const klass: any = K
const proxy: any = new Proxy(function (x: number) { return x + 1 }, {
  apply(t: any, th: any, a: any[]) { return a[0] * 2 },
})

const tb = builtin as (n: number) => number
const tbd = bound as (n: number) => number
const tk = klass as (n: number) => number
const tp = proxy as (n: number) => number

function readTop(): void {
  try { console.log("top builtin", tb(-3), tb(9)) } catch (e) { console.log("top builtin threw", e instanceof TypeError) }
  try { console.log("top bound", tbd(-3), tbd(9)) } catch (e) { console.log("top bound threw", e instanceof TypeError) }
  try { console.log("top class", tk(-3), tk(9)) } catch (e) { console.log("top class threw", e instanceof TypeError) }
  try { console.log("top proxy", tp(-3), tp(9)) } catch (e) { console.log("top proxy threw", e instanceof TypeError) }
}

function readLocal(): void {
  const lb = builtin as (n: number) => number
  const lbd = bound as (n: number) => number
  const lk = klass as (n: number) => number
  const lp = proxy as (n: number) => number
  try { console.log("local builtin", lb(-3), lb(9)) } catch (e) { console.log("local builtin threw", e instanceof TypeError) }
  try { console.log("local bound", lbd(-3), lbd(9)) } catch (e) { console.log("local bound threw", e instanceof TypeError) }
  try { console.log("local class", lk(-3), lk(9)) } catch (e) { console.log("local class threw", e instanceof TypeError) }
  try { console.log("local proxy", lp(-3), lp(9)) } catch (e) { console.log("local proxy threw", e instanceof TypeError) }
}

readTop()
try { console.log("main builtin", tb(-3), tb(9)) } catch (e) { console.log("main builtin threw", e instanceof TypeError) }
try { console.log("main bound", tbd(-3), tbd(9)) } catch (e) { console.log("main bound threw", e instanceof TypeError) }
try { console.log("main class", tk(-3), tk(9)) } catch (e) { console.log("main class threw", e instanceof TypeError) }
try { console.log("main proxy", tp(-3), tp(9)) } catch (e) { console.log("main proxy threw", e instanceof TypeError) }
readLocal()
