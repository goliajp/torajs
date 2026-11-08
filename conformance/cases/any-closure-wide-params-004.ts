// A typed nine-parameter closure called through `any` with a string
// where its ninth (number) parameter is: the argument binds as it is.

function mk() {
  return (a: number, b: string, c: boolean, d: number, e: string, g: number, h: boolean, i: string, j: number) =>
    `${a + 1} ${b} ${c} ${d} ${e} ${g} ${h} ${i} ${j + 1}`
}
const f: any = mk()
console.log(f(1, "b", true, 4, "e", 6, false, "i", 9))
console.log(f(1, "b", true, 4, "e", 6, false, "i", "x"))
console.log(f(1, "b", true, 4, "e", 6, false, "i"))
console.log(f("1", "b", true, 4, "e", 6, false, "i", 9))
