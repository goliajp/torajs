// a typed array that is not extensible refuses a new index: a write
// past the end, into a hole, or a push raises in strict code
function t(name: string, f: () => void): void {
  try {
    f()
    console.log(name, "stored")
  } catch (e) {
    console.log(name, e instanceof TypeError)
  }
}

const sealed: number[] = [1, 2]
Object.seal(sealed)
t("seal past end", () => { sealed[5] = 5 })
t("seal at length", () => { sealed[2] = 3 })
t("seal in bounds", () => { sealed[0] = 7 })
t("seal push", () => { sealed.push(3) })

const kept: number[] = [1, 2]
Object.preventExtensions(kept)
t("prevent past end", () => { kept[2] = 5 })
t("prevent in bounds", () => { kept[1] = 8 })

const frozen: number[] = [1, 2]
Object.freeze(frozen)
t("freeze past end", () => { frozen[3] = 5 })
t("freeze in bounds", () => { frozen[0] = 5 })

const strs: string[] = ["x", "y"]
Object.seal(strs)
t("string past end", () => { strs[3] = "z" })
t("string in bounds", () => { strs[0] = "w" })

const flags: boolean[] = [true]
Object.preventExtensions(flags)
t("boolean past end", () => { flags[1] = false })

type P = { v: number }
const objs: P[] = [{ v: 1 }]
Object.freeze(objs)
t("object past end", () => { objs[1] = { v: 2 } })
t("object in bounds", () => { objs[0] = { v: 3 } })

const holed: number[] = [1, 2, 3]
delete holed[1]
Object.preventExtensions(holed)
t("hole", () => { holed[1] = 9 })
t("live index", () => { holed[2] = 6 })

const grown: number[] = [1, 2]
Object.seal(grown)
grown.length = 4
for (let i = 0; i < 4; i++) t("grown " + i, () => { grown[i] = i * 10 })

let refused = 0
for (let i = 0; i < 1000; i++) {
  try {
    objs[i + 1] = { v: i }
  } catch (e) {
    refused++
  }
}
console.log(refused)

const open: number[] = []
for (let i = 0; i < 5; i++) open[i] = i
console.log(open)

console.log(sealed, kept, frozen, strs, flags, objs, holed, grown)
console.log(sealed.length, kept.length, frozen.length, strs.length, flags.length, objs.length, grown.length)
