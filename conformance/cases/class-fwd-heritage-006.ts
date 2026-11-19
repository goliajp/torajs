// In an async function body, a class whose parent is declared later in
// the same list rejects the call's promise with a ReferenceError, with
// or without an `await` between the two classes, and in a loop body
// (§15.7.14, §9.1.1.1.6).
async function adjacent() {
  class B extends A {}
  class A {}
  return new B();
}
async function between() {
  console.log("in");
  class B extends A {}
  await 0;
  class A {}
  return new B();
}
async function loop() {
  for (let i = 0; i < 1; i++) {
    class B extends A {}
    await 0;
    class A {}
  }
}
async function main() {
  for (const f of [adjacent, between, loop]) {
    try {
      await f();
      console.log("no throw");
    } catch (e) {
      console.log(f.name, (e as Error).name);
    }
  }
}
main();
console.log("sync");
