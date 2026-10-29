// sloppy code drops a store a locked typed array refuses: no throw, no
// new index, and the assignment still answers its value; push still
// raises (Array.prototype.push sets with Throw true)
const sealed: number[] = [1, 2]
Object.seal(sealed)
sealed[5] = 5
sealed[2] = 3
sealed[0] = 7
console.log(sealed, sealed.length)

const frozen: number[] = [1, 2]
Object.freeze(frozen)
frozen[3] = 5
frozen[0] = 9
console.log(frozen, frozen.length)

const strs: string[] = ["x", "y"]
Object.freeze(strs)
strs[0] = "w"
strs[4] = "z"
console.log(strs, strs.length)

const objs: { v: number }[] = [{ v: 1 }]
Object.freeze(objs)
objs[0] = { v: 3 }
objs[1] = { v: 2 }
const answered = (objs[0] = { v: 4 })
const past = (objs[2] = { v: 5 })
console.log(objs, answered.v, past.v)

const holed: number[] = [1, 2, 3]
delete holed[1]
Object.preventExtensions(holed)
holed[1] = 9
holed[2] = 6
console.log(holed)

try {
  sealed.push(3)
  console.log("pushed")
} catch (e) {
  console.log("push", e instanceof TypeError)
}

let n = 0
for (let i = 0; i < 100000; i++) {
  objs[i % 3] = { v: i }
  frozen[i] = i
  n++
}
console.log(n, objs[0].v, frozen.length)
