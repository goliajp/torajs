// In a generator body, a class whose parent is declared later in the
// same list throws a ReferenceError from the `next()` that reaches it,
// with or without a `yield` between the two classes (§15.7.14,
// §9.1.1.1.6).
function* adjacent() {
  class B extends A {}
  class A {}
  yield new B();
}
function* between() {
  yield 0;
  class B extends A {}
  yield 1;
  class A {}
  yield new B();
}
try {
  adjacent().next();
  console.log("no throw");
} catch (e) {
  console.log("adjacent", (e as Error).name);
}
const it = between();
console.log("first", it.next().value);
try {
  it.next();
  console.log("no throw");
} catch (e) {
  console.log("between", (e as Error).name);
}
