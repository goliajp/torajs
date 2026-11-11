// An `any` argument through an overridden method slot, with a class
// admitted into the receiver's class, a void body, a throwing override,
// a defaulted parameter, a call through `this` and an answer read as
// `any`.

class R {
  log: string[] = []
  m(x: number): void {
    this.log.push("R" + typeof x)
  }
  t(x: number): number {
    return x + 1
  }
  d(x: number, y: number = 9): string {
    return "R" + typeof x + y
  }
  self(v: any): string {
    return this.d(v)
  }
}
class S extends R {
  m(x: number): void {
    this.log.push("S" + typeof x)
  }
  t(x: number): number {
    if (typeof x !== "number") throw new Error("S:" + typeof x)
    return x + 2
  }
  d(x: number, y: number = 7): string {
    return "S" + typeof x + y
  }
}
class N {
  log: string[] = []
  m(x: number): void {
    this.log.push("N" + typeof x)
  }
  t(x: number): number {
    return x * 10
  }
  d(x: number, y: number = 5): string {
    return "N" + typeof x + y
  }
  self(v: any): string {
    return this.d(v)
  }
}
const a: any = "3"
const b: any = 4
const objs: R[] = [new R(), new S(), new N()]
for (const o of objs) {
  o.m(a)
  o.m(b)
  console.log(o.log.join(","))
  try {
    console.log(o.t(b), o.t(a))
  } catch (e) {
    console.log("caught", (e as Error).message)
  }
  console.log(o.d(a), o.d(b, a), o.self(a), o.self(b))
  const z: any = o.d(a)
  console.log(typeof z, z)
}
