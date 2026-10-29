// sloppy code: the step of a locked number element is dropped
// silently, and the expression still answers the stepped value
const frozen: number[] = [1, 2]
Object.freeze(frozen)
console.log(frozen[1]++, ++frozen[0], frozen[5]++, frozen[0]--)

const ro: number[] = [1, 2, 3]
Object.defineProperty(ro, 2, { writable: false })
console.log(ro[0]++, ro[2]++, --ro[2])

const sealed: number[] = [1, 2]
Object.seal(sealed)
console.log(sealed[0]++, sealed[2]++, ++sealed[3])

const open: number[] = [1, 2]
console.log(open[3]++, open)

console.log(frozen, ro, sealed, sealed.length)
