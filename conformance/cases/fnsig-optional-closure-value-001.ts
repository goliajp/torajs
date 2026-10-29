type F = (x: number) => number
const dbl: F = (x) => x * 2
function pick(b: boolean): F | undefined { return b ? dbl : undefined }
function k(o?: F): number { return o ? o(5) : -1 }
let v: F | undefined = dbl
console.log(k(v), k(pick(true)), k(pick(false)), k())
