// `xs[i]++` / `--xs[i]` on a number[] reads and writes the element
// the way `xs[i] = xs[i] + 1` does: past the end it reads undefined and
// grows, an index that is not an integer names a property, and a
// frozen, sealed or non-writable index refuses the write
function t(name: string, f: () => unknown): void {
  try {
    console.log(name, f())
  } catch (e) {
    console.log(name, e instanceof TypeError ? "TypeError" : e)
  }
}

const frozen: number[] = [1, 2]
Object.freeze(frozen)
t("frozen post", () => frozen[1]++)
t("frozen pre", () => ++frozen[0])
t("frozen past end", () => frozen[5]++)
t("frozen dec", () => frozen[0]--)

const ro: number[] = [1.5, -0, 3]
Object.defineProperty(ro, 2, { writable: false })
t("writable", () => ro[0]++)
t("minus zero post", () => Object.is(ro[1]++, -0))
t("minus zero pre", () => --ro[1])
t("read-only", () => ro[2]++)

const open: number[] = [1, 2]
t("past end post", () => open[4]++)
t("past end pre", () => ++open[6])
const k = Number(process.argv[2] ?? "1.5")
t("fraction", () => open[k]++)
t("fraction again", () => open[k]++)

const holed: number[] = [1, 2, 3]
delete holed[1]
t("hole", () => holed[1]++)

const sealed: number[] = [1, 2]
Object.seal(sealed)
t("sealed in", () => sealed[0]++)
t("sealed past end", () => sealed[2]++)

const counts: number[] = [0, 0, 0, 0]
for (let i = 0; i < 100000; i++) counts[i & 3]++
for (let i = 0; i < 4; i++) --counts[i]

console.log(frozen, ro, sealed, counts)
console.log(open.slice(0, 7), open.length, open[k])
console.log(holed)

// the postfix answer of a read past the end is NaN, not the undefined a
// typed hole is spelled with, once it is stored into another array
const ys: number[] = [0, 1]
ys[0] = open[9]++
const zs: number[] = [5]
zs[0] = holed[1]++
console.log(ys[0], ys, Number.isNaN(ys[0]), zs, ys[0] === undefined)
