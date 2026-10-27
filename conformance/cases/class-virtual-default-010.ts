// A generator method's own default runs when the generator is called,
// before its first `next()` (§10.2.11 runs before §27.5.3.1 suspends),
// through the base and on the override alike.
function log(s: string): number {
  console.log(s);
  return 1;
}
class A {
  *g(x: number = log("a")): Generator<number> {
    yield x;
  }
}
class B extends A {
  *g(x: number = log("d")): Generator<number> {
    yield x + 1;
  }
}
const b: A = new B();
const it = b.g();
log("after");
console.log(it.next().value);
const it2 = new A().g();
log("after2");
console.log(it2.next().value);
const it3 = b.g(5);
log("after3");
console.log(it3.next().value);
