// A typed parameter default that reads `arguments` reads the called
// function's own arguments object in a class method, a generator, an
// async function and a nested function, and next to later defaults a
// generic instance taking an `any` argument runs in its body.

class K {
  m(a: number, x: number = arguments.length): number {
    return x
  }
}
console.log(new K().m(1), new K().m(1, undefined), new K().m(1, 8))

function* gen(a: number, x: number = arguments.length) {
  yield x
}
console.log(gen(1).next().value, gen(1, 6).next().value)

function outer(): string {
  function inner(a: number, x: number = arguments.length): number {
    return x
  }
  return inner(1) + ":" + inner(1, 9) + ":" + inner(1, undefined)
}
console.log(outer())

function g<T>(t: T, x: number = 2, y: number = arguments.length): string {
  return [x, y, arguments.length].join()
}
const u: any = undefined
console.log(g(1, u), g(1), g(1, 4, u), g(1, u, undefined))

async function af(a: number, x: number = arguments.length): Promise<number> {
  return x
}
af(1).then((v) => console.log("async", v))
