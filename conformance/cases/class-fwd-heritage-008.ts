// The clauses of a `switch` share one statement list (§14.12): a class
// in an earlier clause whose parent is declared in a later one throws a
// ReferenceError where it is written. A call that never reaches the
// class runs normally.
function f(x: number) {
  switch (x) {
    case 1:
      class B extends A {
        m() {
          return 1;
        }
      }
      console.log("made", new B().m());
      break;
    case 2:
      class A {}
      console.log("two", typeof A);
  }
}
try {
  f(1);
  console.log("no throw");
} catch (e) {
  console.log("one", (e as Error).name);
}
f(2);
