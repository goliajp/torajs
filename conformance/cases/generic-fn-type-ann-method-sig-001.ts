// a generic method signature written in an object type annotation
const o: { pick<T>(a: T, b: T): T } = {
  pick(a, b) {
    return a
  },
}
console.log(o.pick(1, 2), o.pick("x", "y"))

function run(h: { tag<T>(x: T, label: string): string }) {
  return h.tag(1, "n") + " " + h.tag("s", "t")
}
console.log(run({ tag: (x, label) => label + ":" + String(x) }))
