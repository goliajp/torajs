// a generator method called through any binds the arguments as passed
class C {
  *g(x: number) {
    yield x
    yield typeof x
  }
  static *s(x: number) {
    yield typeof x
  }
}
const v: any = new C()
for (const y of v.g()) console.log(y)
for (const y of v.g("s")) console.log(y)
for (const y of new C().g(3)) console.log(y)
const k: any = C
for (const y of k.s()) console.log(y)
for (const y of C.s(2)) console.log(y)
