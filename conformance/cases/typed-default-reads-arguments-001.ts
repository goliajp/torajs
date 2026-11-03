// A typed parameter default that reads `arguments` reads the called
// function's own arguments object, for a plain and a generic function,
// whether the argument is omitted, `undefined`, or an `any` value.

function plain(t: number, x: number = arguments.length): string {
  return t + ":" + x
}
console.log(plain(1))
console.log(plain(1, undefined))
console.log(plain(1, 9))

function gen<T>(t: T, x: number = arguments.length): string {
  return t + ":" + x
}
const u: any = undefined
console.log(gen(1))
console.log(gen(1, u))
console.log(gen(true, 5))
