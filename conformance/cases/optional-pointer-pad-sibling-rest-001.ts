// A method name declared by unrelated classes stays a member call
// until SSA, where the sibling-class lane packs a rest tail itself.
// Optional string and array parameters ahead of the tail, left out
// by the call, bind undefined there too.
class A {
  f(x?: string, ...r) {
    return "A" + (x === undefined ? "u" : x.length) + (x ?? "d") + r.length
  }
}
class D {
  f(p, q) {
    return "D" + p * q
  }
}
console.log(new A().f(), new A().f("xy", 2), new D().f(4, 2))

// the vtable branch of the same lane
class E {
  m(x?: number[], ...r) {
    return "E" + (x?.length ?? "u") + r.length
  }
}
class F extends E {
  m(x?: number[], ...r) {
    return "F" + (x === undefined) + r.length
  }
}
class Unrelated {
  m(p, q) {
    return "U"
  }
}
const es: E[] = [new E(), new F()]
for (const e of es) console.log(e.m(), e.m([1], 2))
