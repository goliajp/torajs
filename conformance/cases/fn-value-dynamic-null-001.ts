// a plain function slot that may hold null or undefined crosses into
// a slot of fn objects through a join or an argument: null and
// undefined cross as themselves, a function as its object
type F = (x: number) => number
type G = (c: boolean) => F | null
type U = (c: boolean) => F | undefined
function inc(x: number): number { return x + 1 }
function pick(c: boolean): F | null { return c ? inc : null }
function pickU(c: boolean): F | undefined { return c ? inc : undefined }
function join(o: F | undefined, g: G, c: boolean): string {
  const h = o ?? g(c)
  return h === null ? "null" : h === undefined ? "undef" : String(h(10))
}
function joinU(o: F | null, g: U, c: boolean): string {
  const h = o || g(c)
  return h === undefined ? "undef" : h === null ? "null" : String(h(10))
}
function keep(f: F | null): string { return f === null ? "null" : String(f(5)) }
function hold(g: G, c: boolean): string { return keep(g(c)) }
console.log(join(undefined, pick, true), join(undefined, pick, false), join((x) => x * 3, pick, false))
console.log(joinU(null, pickU, true), joinU(null, pickU, false), joinU((x) => x * 3, pickU, false))
console.log(hold(pick, true), hold(pick, false), keep((x) => x))
let n = 0
for (let i = 0; i < 100000; i++) if (join(undefined, pick, (i & 1) === 0) === "null") n++
console.log(n)
